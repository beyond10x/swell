//! A host of the emulated kind (`docs/design/host-interface.md`, "Adapters";
//! `story:core-builds-without-std`): the engine core has no access to the system, and an adapter
//! is whatever implements `Host`. This one is a test host inside the integration-test binary of
//! `swell`, which links `std` and its system allocator; it calls no system API. It answers the
//! clock from a fixed value, gives the agent fixed seeds and keeps the jobs it is handed in
//! memory. Its source names no `std` path and no output macro of the `std` prelude, which
//! `the_module_names_no_system_api` reads with the scanners of HOST-2. Its hooks are given as
//! values to the scripted host of `support/scripted.rs`, so that the test binary compiles the
//! engine for no host type of its own (`host_types.rs`).
//!
//! Its third part is module loading from memory
//! (`story:module-determinism-and-emulated-loading`): the host keeps a map from specifier to
//! source text, and its load hook parses the source on the hook's context and finishes the
//! request inside the hook, one module per specifier within a load; a specifier the map does
//! not hold is finished with a `TypeError` the host makes.
#![cfg(test)]

extern crate alloc;

use alloc::rc::Rc;

use crate::source_scan::scan::{ambient_authority, code_of, has_word, std_paths};
use crate::support::scripted::{Hooks, Scripted};
use swell::{
    Abrupt, Agent, Completion, Cx, ErrorKind, HookCx, HostCall, HostError, Job, Limits,
    LoadRequest, Module, ModuleRef, ModuleStatus, ObjectRef, Outcome, Parsed, PromiseState,
    PropertyKey, Realm, RealmRef, Root, Seeds, Source, Value,
};

/// The clock's one answer, nanoseconds since the epoch: 2026-11-18T11:06:40.123456789Z.
const FIXED_NS: i128 = 1_795_000_000_123_456_789;

/// What `Date.now()` answers over [`FIXED_NS`]: the nanoseconds divided by 10^6, rounded toward
/// negative infinity (HOST-125).
const FIXED_MS: f64 = 1_795_000_000_123.0;

/// A host whose clock stands still at [`FIXED_NS`], with its jobs kept in memory.
#[derive(Default)]
struct EmulatedHost {
    /// The jobs the engine handed over, in order; this host runs none.
    jobs: Vec<Job>,
    /// How often the engine read the clock.
    clock_reads: u32,
    /// The modules this host loads, by specifier.
    modules: ModuleMap,
    /// The realm the load hook parses in.
    realm: Option<RealmRef>,
    /// The modules the agent parsed for the host, by specifier: the roots of its loads
    /// ([`load_root`]), each held by a root of the host's data for the run.
    roots: Vec<(&'static str, Rc<Module>)>,
    /// The modules the load hook parsed, by specifier, for the life of the host: with
    /// [`EmulatedHost::roots`], one module per specifier across loads. A hook cannot make a
    /// root of a module (`Module` is made by the agent's calls only), so the list holds
    /// handles. A handle kept past its entry keeps nothing alive, and a read of it says
    /// whether its record is still there (`docs/design/host-interface.md`, HOST-196). A kept
    /// module is alive in this host because a finish records it in its referrer, and every
    /// root of a load is a root of the host's data for the run. An entry goes stale one way:
    /// a module parsed in the hook whose finish answered an error, so that no referrer holds
    /// it. So the hook reads a handle before it answers with it ([`load_answer_of`]).
    parsed: Vec<(String, ModuleRef)>,
    /// How many modules the load hook parsed.
    parses: usize,
    /// The specifier of each request the load hook was handed, in order.
    loads: Vec<String>,
    /// The Numbers the host function `report` was given, in order.
    reports: Vec<f64>,
    /// What the load hook could not do that is no throw, each with its specifier: [`load`]
    /// answers it as its error.
    failures: Vec<String>,
}

/// A map from a module specifier to its source text, held in memory: a list of pairs the
/// host searches.
#[derive(Default)]
struct ModuleMap {
    entries: Vec<(&'static str, &'static str)>,
}

impl ModuleMap {
    /// The source the map holds for `specifier`.
    fn source(&self, specifier: &str) -> Option<&'static str> {
        self.entries
            .iter()
            .find(|(name, _)| *name == specifier)
            .map(|&(_, source)| source)
    }
}

fn host_enqueue_generic_job(cx: &mut HookCx<'_, Scripted>, job: Job) {
    cx.host_mut().state_mut::<EmulatedHost>().jobs.push(job);
}

fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Scripted>, job: Job, _milliseconds: f64) {
    cx.host_mut().state_mut::<EmulatedHost>().jobs.push(job);
}

fn host_enqueue_finalization_registry_cleanup_job(cx: &mut HookCx<'_, Scripted>, job: Job) {
    cx.host_mut().state_mut::<EmulatedHost>().jobs.push(job);
}

/// What the load hook finishes the request for `specifier` with: the root the host keeps for
/// the specifier, or the module the hook parsed for it earlier, once a read of its handle
/// (`HookCx::module_status`) shows its record is there (a stale one is dropped and parsed
/// anew); else the source the map holds, parsed on the hook's context
/// (`HookCx::parse_module`) and kept, or its first `SyntaxError`; else a `TypeError` this host
/// makes (`HookCx::new_error`). `Err` with the specifier named when the engine answers no
/// module and no value to throw.
fn load_answer_of(
    cx: &mut HookCx<'_, Scripted>,
    specifier: &str,
) -> Result<Result<ModuleRef, Value>, String> {
    let host = cx.host().state::<EmulatedHost>();
    let root = host
        .roots
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, module)| Rc::clone(module));
    if let Some(root) = root {
        return cx
            .module_ref(&root)
            .map(Ok)
            .map_err(|error| format!("{specifier}: module_ref answered {error:?}"));
    }
    let kept = host.parsed.iter().position(|(name, _)| name == specifier);
    if let Some(at) = kept {
        let module = host.parsed[at].1;
        match cx.module_status(module) {
            Ok(_) => return Ok(Ok(module)),
            Err(HostError::StaleHandle) => {
                cx.host_mut().state_mut::<EmulatedHost>().parsed.remove(at);
            }
            Err(error) => return Err(format!("{specifier}: module_status answered {error:?}")),
        }
    }
    let host = cx.host().state::<EmulatedHost>();
    let source = host.modules.source(specifier);
    let realm = host
        .realm
        .ok_or_else(|| format!("{specifier}: the host has no realm to parse in"))?;
    let Some(source) = source else {
        let message = format!("the emulated host has no module {specifier}");
        return match cx.new_error(realm, ErrorKind::TypeError, &message) {
            Ok(Ok(error)) => Ok(Err(Value::Object(error))),
            Ok(Err(abrupt)) => Ok(Err(thrown(specifier, abrupt)?)),
            Err(error) => Err(format!("{specifier}: new_error answered {error:?}")),
        };
    };
    match cx.parse_module(realm, Source::Utf8(source), None) {
        Ok(Parsed::Parsed(module)) => {
            let host = cx.host_mut().state_mut::<EmulatedHost>();
            host.parsed.push((specifier.to_string(), module));
            host.parses += 1;
            Ok(Ok(module))
        }
        Ok(Parsed::Errors(errors)) => match errors.first() {
            Some(error) => cx
                .get(error)
                .map(Err)
                .map_err(|error| format!("{specifier}: get answered {error:?}")),
            None => Err(format!("{specifier}: parse_module answered no error")),
        },
        Ok(Parsed::Terminated(termination)) => Err(format!(
            "{specifier}: parse_module answered {termination:?}"
        )),
        Err(error) => Err(format!("{specifier}: parse_module answered {error:?}")),
    }
}

/// The value `abrupt` throws, or `Err` naming `specifier` and the termination.
fn thrown(specifier: &str, abrupt: Abrupt) -> Result<Value, String> {
    match abrupt {
        Abrupt::Throw(value) => Ok(value),
        Abrupt::Terminated(termination) => Err(format!("{specifier}: {termination:?}")),
    }
}

/// HostLoadImportedModule from memory: the request finished inside the hook
/// (`HookCx::finish_loading_imported_module`) with the answer of [`load_answer_of`]; a
/// `TypeError` or `SyntaxError` rejects the graph's promise. What is no module and no throw
/// (an answer of the engine that is not one, a finish it refuses or that ends in a
/// termination) goes to [`EmulatedHost::failures`], and the request stays unfinished.
fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16_lossy(request.specifier());
    let host = cx.host_mut().state_mut::<EmulatedHost>();
    host.loads.push(specifier.clone());
    let failure = match load_answer_of(cx, &specifier) {
        Ok(answer) => match cx.finish_loading_imported_module(request, answer) {
            Ok(Ok(())) | Ok(Err(Abrupt::Throw(_))) => None,
            Ok(Err(Abrupt::Terminated(termination))) => {
                Some(format!("{specifier}: the finish answered {termination:?}"))
            }
            Err(error) => Some(format!(
                "{specifier}: the finish answered {:?}",
                error.error
            )),
        },
        Err(failure) => Some(failure),
    };
    if let Some(failure) = failure {
        cx.host_mut()
            .state_mut::<EmulatedHost>()
            .failures
            .push(failure);
    }
}

fn host_system_utc_epoch_nanoseconds(cx: &mut HookCx<'_, Scripted>, _global: ObjectRef) -> i128 {
    let host = cx.host_mut().state_mut::<EmulatedHost>();
    host.clock_reads += 1;
    FIXED_NS
}

/// The hooks of the tests of this module, given to the scripted host with the state
/// [`EmulatedHost`] (`support/scripted.rs`).
const HOOKS: Hooks = Hooks {
    host_enqueue_generic_job,
    host_enqueue_timeout_job,
    host_enqueue_finalization_registry_cleanup_job,
    host_load_imported_module,
    host_system_utc_epoch_nanoseconds,
    ..Hooks::PROVIDED
};

/// Fixed seeds: every agent of this host hashes and draws the same.
fn seeds() -> Seeds {
    Seeds {
        hash_key: [3; 16],
        random_seed: [5; 32],
    }
}

/// Limits no script of this module comes near.
fn limits() -> Limits {
    Limits {
        steps_per_entry: 100_000,
        memory_bytes: 16 * 1024 * 1024,
        frame_depth: 1_000,
        reentry_depth: 64,
        parser_nesting: 256,
        string_length: 1 << 20,
        bigint_bits: 1 << 16,
    }
}

/// An agent of the emulated host with `seeds` and `limits`, and a realm of it.
fn agent_and_realm_with(seeds: Seeds, limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent =
        Agent::new(Scripted::new(EmulatedHost::default(), HOOKS), limits, seeds).unwrap();
    let realm = match agent.create_realm(None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    (agent, realm)
}

/// An agent of the emulated host with `seeds`, and a realm of it.
fn agent_and_realm(seeds: Seeds) -> (Agent<Scripted>, Realm) {
    agent_and_realm_with(seeds, limits())
}

/// The Number a script completes with.
fn number(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> f64 {
    let script = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} did not parse: {other:?}"),
    };
    let root = match agent.evaluate_script(&script).unwrap() {
        Outcome::Normal(root) => root,
        other => panic!("{source:?} answered {other:?}"),
    };
    match agent.with_cx(realm, |cx| cx.get(&root)).unwrap().unwrap() {
        Value::Number(n) => n,
        other => panic!("{source:?} completed with {other:?}"),
    }
}

/// What of the system a Rust source names, read with the scanners of HOST-2
/// (`source_scan.rs`): the clock, the environment, files, the network, processes and the
/// random state of `std` (also through a grouped import), any other `std` path, and the macros
/// of the `std` prelude that write to the process's standard streams.
fn system_api(source: &str) -> Vec<String> {
    let code = code_of(source);
    let mut named = ambient_authority(&code);
    named.extend(std_paths(&code));
    for name in ["print!", "println!", "eprint!", "eprintln!", "dbg!"] {
        if has_word(&code, name) {
            named.push(name.to_string());
        }
    }
    named
}

/// A script that reads `Date.now()` twice gets the fixed time both times, and two agents of the
/// host answer the same: the clock is the host's, and this host's does not move.
#[test]
fn date_now_reads_the_fixed_clock_twice_with_the_same_answer() {
    let source = "var first = Date.now(); var second = Date.now(); first === second ? first : -1;";
    let (mut agent, realm) = agent_and_realm(seeds());
    assert_eq!(number(&mut agent, &realm, source), FIXED_MS);
    assert_eq!(agent.host().state::<EmulatedHost>().clock_reads, 2);
    assert!(agent.host().state::<EmulatedHost>().jobs.is_empty());

    let (mut again, realm) = agent_and_realm(seeds());
    assert_eq!(number(&mut again, &realm, source), FIXED_MS);
    assert_eq!(again.host().state::<EmulatedHost>().clock_reads, 2);
}

/// The seeds are the host's too: two agents of the host with its fixed seeds draw the same
/// three values of `Math.random`, bit for bit, and an agent whose random seed differs in one
/// bit draws others. No call reads the clock.
#[test]
fn math_random_draws_the_same_from_the_fixed_seeds() {
    let draws = |seeds: Seeds| -> [u64; 3] {
        let (mut agent, realm) = agent_and_realm(seeds);
        let values = [0, 1, 2].map(|_| number(&mut agent, &realm, "Math.random();"));
        assert_eq!(agent.host().state::<EmulatedHost>().clock_reads, 0);
        values.map(f64::to_bits)
    };
    let first = draws(seeds());
    assert!(
        first
            .iter()
            .all(|&bits| (0.0..1.0).contains(&f64::from_bits(bits))),
        "{first:?}"
    );
    assert_eq!(draws(seeds()), first);
    let mut other = seeds();
    other.random_seed[0] ^= 1;
    assert_ne!(draws(other), first);
}

/// The host function `report`: keeps its first argument, a Number.
fn report(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let value = match call.args.first() {
        Some(&Value::Number(n)) => n,
        _ => f64::NAN,
    };
    cx.host_mut()
        .state_mut::<EmulatedHost>()
        .reports
        .push(value);
    Ok(Value::Undefined)
}

/// An agent of the host with `limits` whose map holds `modules`, the host function `report`
/// its global, and a realm of it, which the load hook parses in.
fn module_agent_with_limits(
    limits: Limits,
    modules: &[(&'static str, &'static str)],
) -> (Agent<Scripted>, Realm) {
    let (mut agent, realm) = agent_and_realm_with(seeds(), limits);
    let global = agent.global_object(&realm).unwrap();
    let realm_ref = agent
        .with_cx(&realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global");
            };
            let home = cx.realm_ref(&realm).unwrap();
            let function = cx
                .new_host_function(home, "report", 1, report, false, None)
                .unwrap()
                .unwrap();
            let key = PropertyKey::String(cx.new_string("report").unwrap());
            cx.set(global, key, Value::Object(function), true)
                .unwrap()
                .unwrap();
            home
        })
        .unwrap();
    let host = agent.host_mut().state_mut::<EmulatedHost>();
    host.realm = Some(realm_ref);
    host.modules = ModuleMap {
        entries: modules.to_vec(),
    };
    (agent, realm)
}

/// An agent of the host whose map holds `modules`, under the limits of this module.
fn module_agent(modules: &[(&'static str, &'static str)]) -> (Agent<Scripted>, Realm) {
    module_agent_with_limits(limits(), modules)
}

/// LoadRequestedModules of `module` through this host: the promise of its graph, or what went
/// wrong, each with its specifier: an answer of the load hook that is no throw
/// ([`EmulatedHost::failures`], emptied first), or an outcome of the load that is not
/// `Normal`. The modules the hook parsed in an earlier load stay the host's
/// ([`EmulatedHost::parsed`]).
fn load(agent: &mut Agent<Scripted>, module: &Module) -> Result<Root, String> {
    let host = agent.host_mut().state_mut::<EmulatedHost>();
    host.failures.clear();
    let outcome = agent
        .load_requested_modules(module, None)
        .map_err(|error| format!("load_requested_modules answered {error:?}"))?;
    let host = agent.host().state::<EmulatedHost>();
    if !host.failures.is_empty() {
        return Err(host.failures.join("; "));
    }
    match outcome {
        Outcome::Normal(promise) => Ok(promise),
        Outcome::Throw(_) => Err("load_requested_modules threw".to_string()),
        Outcome::Terminated(termination) => Err(format!(
            "load_requested_modules answered {termination:?} after {} hook calls",
            host.loads.len()
        )),
    }
}

/// The module of the map's `specifier`, parsed by the agent and kept by the host as a root
/// ([`EmulatedHost::roots`]), and the promise of its graph's load through [`load`], which must
/// answer one.
fn load_root(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    specifier: &'static str,
) -> (Rc<Module>, Root) {
    let source = agent
        .host()
        .state::<EmulatedHost>()
        .modules
        .source(specifier)
        .unwrap();
    let module = match agent
        .parse_module(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(module) => Rc::new(module),
        other => panic!("{specifier} did not parse: {other:?}"),
    };
    agent
        .host_mut()
        .state_mut::<EmulatedHost>()
        .roots
        .push((specifier, Rc::clone(&module)));
    let promise = load(agent, &module).unwrap_or_else(|error| panic!("{specifier}: {error}"));
    (module, promise)
}

/// Link and evaluate `module`, whose graph loaded, and answer the state of the evaluation's
/// promise.
fn link_and_evaluate(agent: &mut Agent<Scripted>, module: &Module) -> PromiseState {
    let linked = agent.link(module).unwrap();
    assert!(
        matches!(linked, Outcome::Normal(())),
        "link answered {linked:?}"
    );
    let evaluated = match agent.evaluate_module(module).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("evaluate_module answered {other:?}"),
    };
    agent.promise_state(&evaluated).unwrap()
}

/// The graph of [`the_emulated_host_loads_a_graph_from_memory`]: a module that gives the value
/// it imports to the host function `report`, and the module it imports.
const GRAPH: [(&str, &str); 2] = [
    (
        "./main.mjs",
        "import { answer } from \"./lib.mjs\";\nreport(answer);\n",
    ),
    ("./lib.mjs", "export const answer = 42;\n"),
];

/// The host loads a graph of two modules from its map: the root's request reaches the hook,
/// which parses the imported module on its context and finishes the request inside the hook;
/// the graph loads, links and evaluates, and the host function reads the value of the import.
#[test]
fn the_emulated_host_loads_a_graph_from_memory() {
    let (mut agent, realm) = module_agent(&GRAPH);
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().loads, ["./lib.mjs"]);
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [42.0]);
    assert_eq!(
        agent.module_status(&module).unwrap(),
        ModuleStatus::Evaluated
    );
}

/// A specifier the map does not hold: the hook finishes the request with a `TypeError` the host
/// makes (`HookCx::new_error`), and the graph's promise rejects with it; the root stays `New`
/// and no code runs.
#[test]
fn a_missing_module_of_the_emulated_host_rejects_the_graph() {
    let (mut agent, realm) = module_agent(&[(
        "./main.mjs",
        "import { gone } from \"./absent.mjs\";\nreport(gone);\n",
    )]);
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let error = match agent.promise_state(&loaded).unwrap() {
        PromiseState::Rejected(error) => error,
        other => panic!("the graph's promise is {other:?}"),
    };
    let summary = agent.error_summary(&error).unwrap().unwrap();
    assert_eq!(summary.kind, ErrorKind::TypeError);
    let message: Vec<u16> = "the emulated host has no module ./absent.mjs"
        .encode_utf16()
        .collect();
    assert_eq!(summary.message, Some(message));
    assert_eq!(agent.host().state::<EmulatedHost>().loads, ["./absent.mjs"]);
    assert_eq!(agent.module_status(&module).unwrap(), ModuleStatus::New);
    assert!(agent.host().state::<EmulatedHost>().reports.is_empty());
}

/// The limits of the tests whose graph would not end without one module per specifier: a
/// memory budget of 2 MiB, which such a load meets soon in both collection modes.
fn small_limits() -> Limits {
    Limits {
        memory_bytes: 2 * 1024 * 1024,
        ..limits()
    }
}

/// A cycle in the map (`a` imports `b`, `b` imports `a`): the second request for `./a.mjs` is
/// answered with the module the first one made, so the graph loads, links and evaluates, and
/// each module's body runs once.
#[test]
fn a_cycle_in_the_map_loads_links_and_evaluates() {
    let (mut agent, realm) = module_agent_with_limits(
        small_limits(),
        &[
            ("./main.mjs", "import { a } from \"./a.mjs\";\nreport(a);\n"),
            (
                "./a.mjs",
                "import { b } from \"./b.mjs\";\nexport const a = 1;\nexport function readB() { return b; }\n",
            ),
            (
                "./b.mjs",
                "import { a } from \"./a.mjs\";\nexport const b = 2;\nexport function readA() { return a; }\n",
            ),
        ],
    );
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(
        agent.host().state::<EmulatedHost>().loads,
        ["./a.mjs", "./b.mjs", "./a.mjs"]
    );
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [1.0]);
}

/// A module that imports itself by its own specifier, the root of the map: the request for its
/// specifier gets the root the host keeps, so the graph is one module, whose body runs once.
#[test]
fn a_module_that_imports_itself_loads() {
    let (mut agent, realm) = module_agent_with_limits(
        small_limits(),
        &[(
            "./main.mjs",
            "import { own as again } from \"./main.mjs\";\nexport const own = 3;\nreport(again);\n",
        )],
    );
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [3.0]);
}

/// Two importers name one specifier (`left` and `right` both import `./lib.mjs`): both get one
/// module record, whose body runs once.
#[test]
fn a_module_two_importers_name_is_evaluated_once() {
    let (mut agent, realm) = module_agent(&[
        (
            "./main.mjs",
            "import \"./left.mjs\";\nimport \"./right.mjs\";\n",
        ),
        ("./left.mjs", "import \"./lib.mjs\";\n"),
        ("./right.mjs", "import \"./lib.mjs\";\n"),
        ("./lib.mjs", "report(7);\n"),
    ]);
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [7.0]);
}

/// A module of the map whose source does not parse: the hook finishes the request with its
/// first `SyntaxError`, the graph's promise rejects with it, the root stays `New` and no code
/// runs.
#[test]
fn a_module_whose_source_does_not_parse_rejects_the_graph_with_its_syntax_error() {
    let (mut agent, realm) = module_agent(&[
        (
            "./main.mjs",
            "import { x } from \"./bad.mjs\";\nreport(x);\n",
        ),
        ("./bad.mjs", "export const = 1;\n"),
    ]);
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let error = match agent.promise_state(&loaded).unwrap() {
        PromiseState::Rejected(error) => error,
        other => panic!("the graph's promise is {other:?}"),
    };
    let summary = agent.error_summary(&error).unwrap().unwrap();
    assert_eq!(summary.kind, ErrorKind::SyntaxError);
    assert_eq!(agent.host().state::<EmulatedHost>().loads, ["./bad.mjs"]);
    assert_eq!(agent.module_status(&module).unwrap(), ModuleStatus::New);
    assert!(agent.host().state::<EmulatedHost>().reports.is_empty());
}

/// A missing module deep in the graph, after a sibling that loads: the graph rejects with the
/// host's `TypeError`; once the map holds the module, a second load of the same root asks the
/// hook only for the request that failed (the root holds the sibling, `mid` the module it
/// asked for nothing yet), and the graph runs.
#[test]
fn a_missing_module_deep_in_the_graph_rejects_after_its_sibling_loaded() {
    let (mut agent, realm) = module_agent(&[
        (
            "./main.mjs",
            "import \"./ok.mjs\";\nimport \"./mid.mjs\";\n",
        ),
        ("./ok.mjs", "report(1);\n"),
        ("./mid.mjs", "import \"./absent.mjs\";\n"),
    ]);
    let (module, loaded) = load_root(&mut agent, &realm, "./main.mjs");
    let error = match agent.promise_state(&loaded).unwrap() {
        PromiseState::Rejected(error) => error,
        other => panic!("the graph's promise is {other:?}"),
    };
    let summary = agent.error_summary(&error).unwrap().unwrap();
    assert_eq!(summary.kind, ErrorKind::TypeError);
    let message: Vec<u16> = "the emulated host has no module ./absent.mjs"
        .encode_utf16()
        .collect();
    assert_eq!(summary.message, Some(message));
    assert_eq!(
        agent.host().state::<EmulatedHost>().loads,
        ["./ok.mjs", "./mid.mjs", "./absent.mjs"]
    );
    assert_eq!(agent.module_status(&module).unwrap(), ModuleStatus::New);
    agent
        .host_mut()
        .state_mut::<EmulatedHost>()
        .modules
        .entries
        .push(("./absent.mjs", "report(3);\n"));
    let again = load(&mut agent, &module).unwrap_or_else(|error| panic!("{error}"));
    let state = agent.promise_state(&again).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(
        agent.host().state::<EmulatedHost>().loads,
        ["./ok.mjs", "./mid.mjs", "./absent.mjs", "./absent.mjs"]
    );
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [1.0, 3.0]);
}

/// The module reaches nothing of the system: its source names no `std` path, and none of the
/// items of HOST-2's scan.
#[test]
fn the_module_names_no_system_api() {
    let named = system_api(include_str!("emulated_host.rs"));
    assert!(named.is_empty(), "{named:?}");
}

/// The type that implements `Host` for this host is the scripted type of `support/scripted.rs`
/// ("an adapter is whatever implements `Host`"); its source passes the same check.
#[test]
fn the_type_that_implements_host_for_this_host_names_no_system_api() {
    let named = system_api(include_str!("support/scripted.rs"));
    assert!(named.is_empty(), "{named:?}");
}

/// The check of `the_module_names_no_system_api` sees a grouped import of `std::env` and of
/// `std::time::SystemTime` (a search for the text `std::time` did not), and passes text that
/// names `core` and `alloc` only.
#[test]
fn the_filter_sees_a_grouped_std_import() {
    let planted =
        "use std::{env, time::SystemTime};\nfn now() -> SystemTime { SystemTime::now() }\n";
    assert_eq!(
        system_api(planted),
        ["SystemTime", "std::{env}", "line 1: std"]
    );
    assert!(system_api("use core::cell::Cell;\nuse alloc::vec::Vec;\n// std::fs\n").is_empty());
}

/// The module is part of a `std` test binary, whose prelude brings `eprintln!` and `print!`
/// (writes to the process's standard streams) without a `std` path; the check names both.
#[test]
fn the_filter_sees_an_output_macro_of_the_std_prelude() {
    let planted = "fn host_enqueue_generic_job() { eprintln!(\"job\"); print!(\"x\"); }\n";
    assert_eq!(system_api(planted), ["print!", "eprintln!"], "{planted}");
}

/// The check sees a file read written through a `use` of a `std` path, through `std` renamed
/// and through a path from the crate root.
#[test]
fn the_filter_sees_a_file_read_through_a_use() {
    for planted in [
        "use std::fs::read_to_string as load;\nfn f() { let _ = load(\"x\"); }\n",
        "use std as host;\nfn f() { let _ = host::fs::read_to_string(\"x\"); }\n",
        "fn f() { let _ = ::std::fs::read_to_string(\"x\"); }\n",
    ] {
        assert!(!system_api(planted).is_empty(), "{planted}");
    }
}

/// A load rejected halfway (the root imports two modules the map holds and a third it does
/// not), a collection, then a second root that imports the same two: the hook answers the
/// second load with the two modules the first one parsed, kept alive by the first root that
/// holds them, so it parses neither again and each body runs once over both loads.
#[test]
fn a_load_rejected_halfway_leaves_its_modules_to_the_next_root() {
    let (mut agent, realm) = module_agent(&[
        (
            "./first.mjs",
            "import \"./one.mjs\";\nimport \"./two.mjs\";\nimport \"./absent.mjs\";\n",
        ),
        (
            "./second.mjs",
            "import \"./one.mjs\";\nimport \"./two.mjs\";\nreport(3);\n",
        ),
        ("./one.mjs", "report(1);\n"),
        ("./two.mjs", "report(2);\n"),
    ]);
    let (_first, loaded) = load_root(&mut agent, &realm, "./first.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Rejected(_)), "{state:?}");
    assert_eq!(
        agent.host().state::<EmulatedHost>().loads,
        ["./one.mjs", "./two.mjs", "./absent.mjs"]
    );
    assert_eq!(agent.host().state::<EmulatedHost>().parses, 2);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    let (second, loaded) = load_root(&mut agent, &realm, "./second.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let host = agent.host().state::<EmulatedHost>();
    assert_eq!(host.loads[3..], ["./one.mjs", "./two.mjs"]);
    assert_eq!(
        host.parses, 2,
        "the second load parses neither module again"
    );
    let state = link_and_evaluate(&mut agent, &second);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(
        agent.host().state::<EmulatedHost>().reports,
        [1.0, 2.0, 3.0]
    );
}

/// A second root, loaded after a first load ended and a collection, imports a specifier the
/// first load parsed in the hook: the host answers it with the module it made, whose body
/// has run, so the body runs once.
#[test]
fn a_second_root_gets_the_module_an_earlier_load_parsed() {
    let (mut agent, realm) = module_agent(&[
        ("./first.mjs", "import \"./lib.mjs\";\n"),
        ("./second.mjs", "import \"./lib.mjs\";\n"),
        ("./lib.mjs", "report(7);\n"),
    ]);
    let (first, loaded) = load_root(&mut agent, &realm, "./first.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let state = link_and_evaluate(&mut agent, &first);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [7.0]);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    let (second, loaded) = load_root(&mut agent, &realm, "./second.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let state = link_and_evaluate(&mut agent, &second);
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    assert_eq!(agent.host().state::<EmulatedHost>().reports, [7.0]);
}

/// Four modules wait on `tla.mjs`, gathered by GatherAvailableAncestors in the order `a`,
/// `c`, `b`, `root` (`c` is a parent of `a`, which the walk visits before `b`), while
/// [[AsyncEvaluationOrder]] is `a`, `b`, `c`, `root`: the sort of
/// AsyncModuleExecutionFulfilled (step 11) orders them, so the bodies report 1, 2, 3, 4 after
/// `tla.mjs` reports 0.
#[test]
fn the_waiting_modules_run_in_async_evaluation_order_not_in_gathered_order() {
    let (mut agent, realm) = module_agent(&[
        (
            "./root.mjs",
            "import \"./a.mjs\";\nimport \"./b.mjs\";\nimport \"./c.mjs\";\nreport(4);\n",
        ),
        ("./tla.mjs", "await 0;\nreport(0);\n"),
        ("./a.mjs", "import \"./tla.mjs\";\nreport(1);\n"),
        ("./b.mjs", "import \"./tla.mjs\";\nreport(2);\n"),
        ("./c.mjs", "import \"./a.mjs\";\nreport(3);\n"),
    ]);
    let (module, loaded) = load_root(&mut agent, &realm, "./root.mjs");
    let state = agent.promise_state(&loaded).unwrap();
    assert!(matches!(state, PromiseState::Fulfilled(_)), "{state:?}");
    let state = link_and_evaluate(&mut agent, &module);
    assert!(matches!(state, PromiseState::Pending), "{state:?}");
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        agent.host().state::<EmulatedHost>().reports,
        [0.0, 1.0, 2.0, 3.0, 4.0]
    );
}

/// The hook's parse of a module over the memory budget answers `Terminated(MemoryBudget)`,
/// which is no module and no throw: the load answers it as its error, with the specifier
/// named.
#[test]
fn a_parse_over_the_memory_budget_ends_the_load_with_the_specifier_named() {
    let big: &'static str =
        Box::leak(format!("export const s = \"{}\";\n", "x".repeat(1 << 16)).into_boxed_str());
    let modules = [
        (
            "./main.mjs",
            "import { s } from \"./big.mjs\";\nreport(s.length);\n",
        ),
        ("./big.mjs", big),
    ];
    let base = {
        let (probe, _realm) = module_agent(&modules);
        probe.heap_bytes().unwrap()
    };
    let small = Limits {
        memory_bytes: base + 16 * 1024,
        ..limits()
    };
    let (mut agent, realm) = module_agent_with_limits(small, &modules);
    let module = match agent
        .parse_module(&realm, Source::Utf8(modules[0].1), None)
        .unwrap()
    {
        Parsed::Parsed(module) => Rc::new(module),
        other => panic!("./main.mjs did not parse: {other:?}"),
    };
    agent
        .host_mut()
        .state_mut::<EmulatedHost>()
        .roots
        .push(("./main.mjs", Rc::clone(&module)));
    let error = match load(&mut agent, &module) {
        Ok(_) => panic!("the load answered a promise"),
        Err(error) => error,
    };
    assert_eq!(error, "./big.mjs: parse_module answered MemoryBudget");
}
