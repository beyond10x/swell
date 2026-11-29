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
//! request inside the hook; a specifier the map does not hold is finished with a `TypeError`
//! the host makes.
#![cfg(test)]

use crate::source_scan::scan::{ambient_authority, code_of, has_word, std_paths};
use crate::support::scripted::{Hooks, Scripted};
use swell::{
    Agent, Completion, Cx, ErrorKind, HookCx, HostCall, Job, Limits, LoadRequest, Module,
    ModuleStatus, ObjectRef, Outcome, Parsed, PromiseState, PropertyKey, Realm, RealmRef, Root,
    Seeds, Source, Value,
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
    /// The specifier of each request the load hook was handed, in order.
    loads: Vec<String>,
    /// The Numbers the host function `report` was given, in order.
    reports: Vec<f64>,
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

/// HostLoadImportedModule from memory: the source the map holds for the specifier, parsed on
/// the hook's context (`HookCx::parse_module`) and finished inside the hook
/// (`HookCx::finish_loading_imported_module`); a specifier the map does not hold is finished
/// with a `TypeError` this host makes (`HookCx::new_error`), which rejects the graph's promise,
/// and a source that does not parse with its first `SyntaxError`.
fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16_lossy(request.specifier());
    let host = cx.host_mut().state_mut::<EmulatedHost>();
    host.loads.push(specifier.clone());
    let source = host.modules.source(&specifier);
    let realm = host.realm.expect("the load hook has a realm to parse in");
    let result = match source {
        Some(source) => match cx.parse_module(realm, Source::Utf8(source), None).unwrap() {
            Parsed::Parsed(module) => Ok(module),
            Parsed::Errors(errors) => Err(cx.get(&errors[0]).unwrap()),
            Parsed::Terminated(termination) => panic!("{specifier}: {termination:?}"),
        },
        None => {
            let message = format!("the emulated host has no module {specifier}");
            let error = cx
                .new_error(realm, ErrorKind::TypeError, &message)
                .unwrap()
                .unwrap();
            Err(Value::Object(error))
        }
    };
    let finished = cx.finish_loading_imported_module(request, result);
    assert!(matches!(finished, Ok(Ok(()))), "{finished:?}");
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

/// An agent of the emulated host with `seeds`, and a realm of it.
fn agent_and_realm(seeds: Seeds) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(
        Scripted::new(EmulatedHost::default(), HOOKS),
        limits(),
        seeds,
    )
    .unwrap();
    let realm = match agent.create_realm(None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    (agent, realm)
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

/// An agent of the host whose map holds `modules`, the host function `report` its global, and
/// a realm of it, which the load hook parses in.
fn module_agent(modules: &[(&'static str, &'static str)]) -> (Agent<Scripted>, Realm) {
    let (mut agent, realm) = agent_and_realm(seeds());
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

/// The module of the map's `specifier`, parsed by the agent, and the promise of its graph's
/// load.
fn load_root(agent: &mut Agent<Scripted>, realm: &Realm, specifier: &str) -> (Module, Root) {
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
        Parsed::Parsed(module) => module,
        other => panic!("{specifier} did not parse: {other:?}"),
    };
    let promise = match agent.load_requested_modules(&module, None).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("load_requested_modules answered {other:?}"),
    };
    (module, promise)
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
    assert!(matches!(agent.link(&module).unwrap(), Outcome::Normal(())));
    let evaluated = match agent.evaluate_module(&module).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("evaluate_module answered {other:?}"),
    };
    let state = agent.promise_state(&evaluated).unwrap();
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
/// `std::time::SystemTime` (adversary pass 1 on unit gate: a search for the text `std::time`
/// did not), and passes text that names `core` and `alloc` only.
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
/// (writes to the process's standard streams) without a `std` path; the check names both
/// (adversary pass 2 on unit gate).
#[test]
fn the_filter_sees_an_output_macro_of_the_std_prelude() {
    let planted = "fn host_enqueue_generic_job() { eprintln!(\"job\"); print!(\"x\"); }\n";
    assert_eq!(system_api(planted), ["print!", "eprintln!"], "{planted}");
}
