//! Module records and the load hand-over (`docs/design/host-interface.md`, section 9;
//! ECMA-262 16.2.1.6.1.1, `#sec-LoadRequestedModules`): `parse_module`,
//! `load_requested_modules`, `finish_loading_imported_module` and the reads, with HOST-39,
//! HOST-56 to HOST-61, HOST-63, HOST-67, HOST-76 and HOST-138, and the charged walk of a graph
//! (`docs/design/engine.md`, decision 3, "Modules", items 1, 2 and 6). Written by
//! `story:module-records-loading-and-module-runs`.
//!
//! The host of these tests records the specifier of every load request it is handed. It keeps
//! the request for the test to finish later, or, with `inside` set, finishes it inside the hook
//! with a module it parses from its table of sources (one module per specifier, the first module
//! of the graph under its own specifier). Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, ErrorKind, FinishError, FinishErrorKind, HookCx, HostData, HostDefined, HostError,
    ImportAttribute, Limits, LoadRequest, Module, ModuleRef, ModuleStatus, Outcome, Parsed,
    PromiseState, Realm, RealmRef, Referrer, Root, Source, Termination, Tracer, Value,
};

/// The state of the host of these tests.
#[derive(Default)]
struct Loader {
    /// The specifier of each request the hook was handed, in order.
    calls: Vec<String>,
    /// The requests kept for the test to finish.
    loads: Vec<LoadRequest>,
    /// Finish each request inside the hook.
    inside: bool,
    /// The source of each specifier the hook finishes inside.
    sources: Vec<(String, String)>,
    /// The realm the hook parses in.
    realm: Option<RealmRef>,
    /// The first module of the graph, as a handle the test took, and the specifier that
    /// names it.
    root: Option<(String, ModuleRef)>,
    /// The modules the hook parsed in the running entry, by specifier.
    parsed: Vec<(String, ModuleRef)>,
    /// What the hook did, in order: `load <specifier>` when it starts, `done <specifier>` when
    /// its finish returned.
    events: Vec<String>,
}

/// The module the hook finishes `specifier` with: the first module, one parsed before in this
/// entry, or a new one from the table of sources; `None` when the parse did not make one.
fn module_for(cx: &mut HookCx<'_, Scripted>, specifier: &str) -> Option<ModuleRef> {
    let state = cx.host_mut().state_mut::<Loader>();
    let source = state
        .sources
        .iter()
        .find(|(name, _)| name == specifier)
        .map(|(_, source)| source.clone());
    let parsed = state
        .parsed
        .iter()
        .find(|(name, _)| name == specifier)
        .map(|(_, module)| *module);
    let root = state
        .root
        .as_ref()
        .filter(|(name, _)| name == specifier)
        .map(|(_, module)| *module);
    let realm = state.realm;
    if let Some(module) = parsed.or(root) {
        return Some(module);
    }
    let source = source.unwrap_or_else(|| panic!("no source for {specifier}"));
    match cx
        .parse_module(realm.unwrap(), Source::Utf8(&source), None)
        .unwrap()
    {
        Parsed::Parsed(module) => {
            cx.host_mut()
                .state_mut::<Loader>()
                .parsed
                .push((specifier.to_string(), module));
            Some(module)
        }
        _ => None,
    }
}

fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Loader>();
    state.calls.push(specifier.clone());
    if !state.inside {
        state.loads.push(request);
        return;
    }
    state.events.push(format!("load {specifier}"));
    let Some(module) = module_for(cx, &specifier) else {
        return;
    };
    let finished = cx.finish_loading_imported_module(request, Ok(module));
    assert!(finished.is_ok(), "{finished:?}");
    cx.host_mut()
        .state_mut::<Loader>()
        .events
        .push(format!("done {specifier}"));
}

const HOOKS: Hooks = Hooks {
    host_load_imported_module,
    ..Hooks::PROVIDED
};

/// The [[HostDefined]] of these tests: a name.
struct Name(&'static str);

impl HostData for Name {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// An agent of the host of these tests with `limits`, and a realm.
fn agent_with(limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Loader::default(), HOOKS), limits, seeds()).unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let realm_ref = agent.with_cx(&realm, |cx| cx.realm_ref(&realm)).unwrap();
    agent.host_mut().state_mut::<Loader>().realm = Some(realm_ref.unwrap());
    (agent, realm)
}

fn agent() -> (Agent<Scripted>, Realm) {
    agent_with(limits())
}

fn loader(agent: &mut Agent<Scripted>) -> &mut Loader {
    agent.host_mut().state_mut::<Loader>()
}

/// `parse_module` of `source`, which must parse.
fn module(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> Module {
    match agent
        .parse_module(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// `load_requested_modules` of `module`, which must answer `Normal` with the promise.
fn load(agent: &mut Agent<Scripted>, module: &Module, host_defined: Option<HostDefined>) -> Root {
    match agent.load_requested_modules(module, host_defined).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("load_requested_modules answered {other:?}"),
    }
}

/// Finish `request` with `module`, which must answer `Normal(())`.
fn finish(agent: &mut Agent<Scripted>, request: LoadRequest, module: &Module) {
    let finished = agent.finish_loading_imported_module(request, Ok(module));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
}

/// The requests the host keeps, taken from it.
fn loads(agent: &mut Agent<Scripted>) -> Vec<LoadRequest> {
    std::mem::take(&mut loader(agent).loads)
}

/// The specifiers the hook was handed, taken from the host.
fn calls(agent: &mut Agent<Scripted>) -> Vec<String> {
    std::mem::take(&mut loader(agent).calls)
}

/// What `root` holds: the kind of an error object, or the value.
fn shown(agent: &mut Agent<Scripted>, realm: &Realm, root: &Root) -> String {
    agent
        .with_cx(realm, |cx| {
            let value = cx.get(root).unwrap();
            match cx.error_summary(value).unwrap() {
                Some(summary) => format!("{:?}", summary.kind),
                None => format!("{value:?}"),
            }
        })
        .unwrap()
}

/// The state of the promise `promise` holds, with what it settled with.
fn promise(agent: &mut Agent<Scripted>, realm: &Realm, promise: &Root) -> String {
    match agent.promise_state(promise).unwrap() {
        PromiseState::Pending => "Pending".to_string(),
        PromiseState::Fulfilled(result) => format!("Fulfilled({})", shown(agent, realm, &result)),
        PromiseState::Rejected(result) => format!("Rejected({})", shown(agent, realm, &result)),
    }
}

fn status(agent: &Agent<Scripted>, module: &Module) -> ModuleStatus {
    agent.module_status(module).unwrap()
}

/// A root of the Number `n`.
fn number(agent: &mut Agent<Scripted>, realm: &Realm, n: f64) -> Root {
    agent
        .with_cx(realm, |cx| cx.root(Value::Number(n)).unwrap())
        .unwrap()
}

/// HOST-39: a load finished with a thrown value rejects the promise `load_requested_modules`
/// answered with that value; neither the call nor the finish answers `Throw`.
#[test]
fn host_39_load_requested_modules_never_throws() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js';");
    let graph = load(&mut agent, &root, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let thrown = number(&mut agent, &realm, 1.0);
    let finished = agent.finish_loading_imported_module(request, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(promise(&mut agent, &realm, &graph), "Rejected(Number(1.0))");
    assert_eq!(status(&agent, &root), ModuleStatus::New);
}

/// HOST-56: one hook call per request of each `New` module that has no loaded module yet, in
/// the order of [[RequestedModules]] (each request once, by ModuleRequestsEqual); a loaded
/// module's requests are asked for when it is visited; a graph whose modules are all loaded
/// and `Unlinked` calls no hook.
#[test]
fn host_56_one_hook_call_per_request_in_order() {
    let (mut agent, realm) = agent();
    let root = module(
        &mut agent,
        &realm,
        "import './a.js'; import { x } from './b.js'; import './a.js'; export * from './c.js';",
    );
    let graph = load(&mut agent, &root, None);
    assert_eq!(calls(&mut agent), ["./a.js", "./b.js", "./c.js"]);
    let [a, b, c] = <[LoadRequest; 3]>::try_from(loads(&mut agent)).unwrap();
    let module_a = module(&mut agent, &realm, "import './d.js';");
    let module_b = module(&mut agent, &realm, "export let x = 1;");
    let module_c = module(&mut agent, &realm, "");
    finish(&mut agent, a, &module_a);
    assert_eq!(calls(&mut agent), ["./d.js"]);
    finish(&mut agent, b, &module_b);
    finish(&mut agent, c, &module_c);
    assert!(calls(&mut agent).is_empty());
    let [d] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let module_d = module(&mut agent, &realm, "");
    finish(&mut agent, d, &module_d);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    let again = load(&mut agent, &root, None);
    assert!(calls(&mut agent).is_empty(), "every request is loaded");
    assert_eq!(promise(&mut agent, &realm, &again), "Fulfilled(Undefined)");
}

/// HOST-57: the request carries the specifier as the source's String value, no attributes
/// (the host supports none, so a request with one makes no call), the referring module and
/// the `host_defined` given to `load_requested_modules`, the same `Rc`; `requested_modules`
/// reads the attributes as written.
#[test]
fn host_57_the_request_carries_specifier_attributes_referrer_and_host_defined() {
    let (mut agent, realm) = agent();
    let given: HostDefined = Rc::new(Name("graph"));
    let module_defined: HostDefined = Rc::new(Name("module"));
    let root = match agent
        .parse_module(
            &realm,
            Source::Utf8("import './\\u0061.js'; import './j.json' with { type: 'json' };"),
            Some(Rc::clone(&module_defined)),
        )
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let requested = agent.requested_modules(&root).unwrap();
    let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    assert_eq!(
        requested,
        [
            (units("./a.js"), Vec::new()),
            (
                units("./j.json"),
                vec![ImportAttribute {
                    key: units("type"),
                    value: units("json"),
                }]
            ),
        ]
    );
    let _graph = load(&mut agent, &root, Some(Rc::clone(&given)));
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    assert_eq!(request.specifier(), units("./a.js").as_slice());
    assert!(request.attributes().is_empty());
    assert!(!request.is_dynamic());
    assert!(Rc::ptr_eq(request.host_defined().unwrap(), &given));
    let read: HostDefined = Rc::clone(request.host_defined().unwrap());
    let read: Rc<dyn std::any::Any> = read;
    assert_eq!(
        read.downcast_ref::<Name>().map(|name| name.0),
        Some("graph")
    );
    let Referrer::Module(referrer) = request.referrer() else {
        panic!("the referrer is {:?}", request.referrer());
    };
    let same = agent
        .with_cx(&realm, |cx| {
            let held = cx.module_host_defined(referrer).unwrap().unwrap();
            (
                Rc::ptr_eq(&held, &module_defined),
                cx.module_ref(&root).unwrap() == referrer,
                cx.module_status(referrer),
            )
        })
        .unwrap();
    assert_eq!(same, (true, true, Ok(ModuleStatus::New)));
    assert!(Rc::ptr_eq(
        &agent.module_host_defined(&root).unwrap().unwrap(),
        &module_defined
    ));
}

/// HOST-58: a request with an attribute key the host does not support calls no hook, and the
/// promise is rejected with a `SyntaxError`; the requests before it were asked for.
#[test]
fn host_58_an_unsupported_attribute_rejects_with_a_syntax_error_and_calls_no_hook() {
    let (mut agent, realm) = agent();
    let only = module(
        &mut agent,
        &realm,
        "import './j.json' with { type: 'json' };",
    );
    let graph = load(&mut agent, &only, None);
    assert!(calls(&mut agent).is_empty());
    assert_eq!(promise(&mut agent, &realm, &graph), "Rejected(SyntaxError)");
    assert_eq!(status(&agent, &only), ModuleStatus::New);

    let mixed = module(
        &mut agent,
        &realm,
        "import './a.js'; import './j.json' with { type: 'json' }; import './b.js';",
    );
    let graph = load(&mut agent, &mixed, None);
    assert_eq!(calls(&mut agent), ["./a.js"]);
    assert_eq!(promise(&mut agent, &realm, &graph), "Rejected(SyntaxError)");
    // The load asked for before the rejection, finished later, changes nothing.
    let [a] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let module_a = module(&mut agent, &realm, "import './c.js';");
    finish(&mut agent, a, &module_a);
    assert!(calls(&mut agent).is_empty());
    assert_eq!(status(&agent, &module_a), ModuleStatus::New);
}

/// The graph of HOST-59: `./a.js` imports `./b.js`, which imports nothing.
const SOURCES_59: [(&str, &str); 2] = [("./a.js", "import './b.js';"), ("./b.js", "")];

/// HOST-59: a load finished inside the hook continues the graph before the hook returns: the
/// hook of `./b.js` runs and the graph's promise is fulfilled inside the hook of `./a.js`;
/// the graph ends as when each load is finished after `load_requested_modules` returned.
#[test]
fn host_59_a_load_finished_inside_the_hook_continues_before_it_returns() {
    let (mut agent, realm) = agent();
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = SOURCES_59
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    let root = module(&mut agent, &realm, "import './a.js';");
    let inside = load(&mut agent, &root, None);
    assert_eq!(
        loader(&mut agent).events,
        ["load ./a.js", "load ./b.js", "done ./b.js", "done ./a.js"]
    );
    let inside_state = promise(&mut agent, &realm, &inside);

    let (mut later, later_realm) = agent_with(limits());
    let later_root = module(&mut later, &later_realm, "import './a.js';");
    let after = load(&mut later, &later_root, None);
    let [a] = <[LoadRequest; 1]>::try_from(loads(&mut later)).unwrap();
    let module_a = module(&mut later, &later_realm, SOURCES_59[0].1);
    finish(&mut later, a, &module_a);
    let [b] = <[LoadRequest; 1]>::try_from(loads(&mut later)).unwrap();
    let module_b = module(&mut later, &later_realm, SOURCES_59[1].1);
    finish(&mut later, b, &module_b);
    assert_eq!(calls(&mut later), ["./a.js", "./b.js"]);
    assert_eq!(calls(&mut agent), ["./a.js", "./b.js"]);
    assert_eq!(inside_state, "Fulfilled(Undefined)");
    assert_eq!(promise(&mut later, &later_realm, &after), inside_state);
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    assert_eq!(status(&later, &later_root), ModuleStatus::Unlinked);
    assert_eq!(status(&later, &module_b), ModuleStatus::Unlinked);
}

/// HOST-60: until the last pending load is finished the graph's modules read `New` and the
/// promise `Pending`; the last finish makes every module the graph visited `Unlinked` and
/// fulfils the promise with undefined.
#[test]
fn host_60_the_last_load_makes_the_graph_unlinked_and_fulfils() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
    let graph = load(&mut agent, &root, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    let module_a = module(&mut agent, &realm, "");
    let module_b = module(&mut agent, &realm, "");
    finish(&mut agent, b, &module_b);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
    for module in [&root, &module_b] {
        assert_eq!(status(&agent, module), ModuleStatus::New);
    }
    finish(&mut agent, a, &module_a);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    for module in [&root, &module_a, &module_b] {
        assert_eq!(status(&agent, module), ModuleStatus::Unlinked);
    }
}

/// HOST-61: a load finished with a thrown value rejects the graph's promise with it; a later
/// finish of another load of the graph answers `Normal(())`, asks for nothing and changes no
/// module's status.
#[test]
fn host_61_a_thrown_finish_rejects_and_later_finishes_change_nothing() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
    let graph = load(&mut agent, &root, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    calls(&mut agent);
    let thrown = number(&mut agent, &realm, 61.0);
    let finished = agent.finish_loading_imported_module(a, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(
        promise(&mut agent, &realm, &graph),
        "Rejected(Number(61.0))"
    );
    let module_b = module(&mut agent, &realm, "import './c.js';");
    finish(&mut agent, b, &module_b);
    assert!(calls(&mut agent).is_empty());
    assert_eq!(status(&agent, &root), ModuleStatus::New);
    assert_eq!(status(&agent, &module_b), ModuleStatus::New);
    assert_eq!(
        promise(&mut agent, &realm, &graph),
        "Rejected(Number(61.0))"
    );
}

/// HOST-63: two graphs ask for the same (referrer, request) pair; finished with one module,
/// the second request finished with another module answers `ModuleMismatch` with the token
/// handed back, and the referrer keeps its first module: the token finished with that one
/// answers `Normal(())`.
#[test]
fn host_63_a_second_module_for_one_request_answers_module_mismatch() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js';");
    let first = load(&mut agent, &root, None);
    let second = load(&mut agent, &root, None);
    let [one, two] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    let module_a = module(&mut agent, &realm, "");
    let other = module(&mut agent, &realm, "");
    finish(&mut agent, one, &module_a);
    let request = match agent.finish_loading_imported_module(two, Ok(&other)) {
        Err(FinishError {
            error: FinishErrorKind::ModuleMismatch,
            request,
        }) => request,
        answer => panic!("the second module answered {answer:?}"),
    };
    assert_eq!(status(&agent, &other), ModuleStatus::New);
    finish(&mut agent, request, &module_a);
    for graph in [&first, &second] {
        assert_eq!(promise(&mut agent, &realm, graph), "Fulfilled(Undefined)");
    }
    assert_eq!(status(&agent, &other), ModuleStatus::New);
}

/// HOST-67: a request dropped unfinished leaves the graph's promise `Pending`, and once the
/// host holds nothing else of the graph, the collections after the drop free what only the
/// token kept alive: the referring module.
#[test]
fn host_67_a_dropped_request_leaves_the_promise_pending_and_is_collected() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js';");
    let graph = load(&mut agent, &root, None);
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let Referrer::Module(referrer) = request.referrer() else {
        panic!("the referrer is a module");
    };
    drop(root);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let held = agent
        .with_cx(&realm, |cx| cx.module_status(referrer))
        .unwrap();
    assert_eq!(held, Ok(ModuleStatus::New), "the token keeps its referrer");
    let before = agent.live_bytes().unwrap();
    drop(request);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let freed = agent
        .with_cx(&realm, |cx| cx.module_status(referrer))
        .unwrap();
    assert_eq!(freed, Err(HostError::StaleHandle));
    assert!(agent.live_bytes().unwrap() < before);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
}

/// The source of a module whose one request has a specifier of `units` code units.
fn long_import(units: usize) -> String {
    format!("import './{}';", "x".repeat(units))
}

/// Charge host bytes until `room` bytes of the budget are left, after a collection.
fn leave_room(agent: &mut Agent<Scripted>, realm: &Realm, room: u64) -> swell::HostBytes {
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let used = agent.heap_bytes().unwrap();
    let budget = limits().memory_bytes;
    agent
        .with_cx(realm, |cx| {
            cx.charge_host_bytes(budget - used - room).unwrap()
        })
        .unwrap()
}

/// HOST-76: a walk the memory budget ends, in `load_requested_modules` or in a finish, leaves
/// the graph's promise `Pending` and its modules `New`; a later finish of one of its loads
/// answers `Normal(())` and changes nothing. The walk is ended by the charge of a request whose
/// specifier is 600,000 code units (1.2 MB) with 256 KiB of the budget left.
#[test]
fn host_76_a_memory_budget_ends_loading_and_leaves_the_graph_new() {
    let (mut agent, realm) = agent();
    let long = module(&mut agent, &realm, &long_import(600_000));
    let eaten = leave_room(&mut agent, &realm, 256 * 1024);
    let ended = agent.load_requested_modules(&long, None).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
        "{ended:?}"
    );
    assert!(calls(&mut agent).is_empty());
    assert_eq!(status(&agent, &long), ModuleStatus::New);
    drop(eaten);

    let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
    let graph = load(&mut agent, &root, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    calls(&mut agent);
    let module_a = module(&mut agent, &realm, &long_import(600_000));
    let module_b = module(&mut agent, &realm, "import './c.js';");
    let eaten = leave_room(&mut agent, &realm, 256 * 1024);
    let ended = agent.finish_loading_imported_module(a, Ok(&module_a));
    assert!(
        matches!(ended, Ok(Outcome::Terminated(Termination::MemoryBudget))),
        "{ended:?}"
    );
    drop(eaten);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
    for module in [&root, &module_a] {
        assert_eq!(status(&agent, module), ModuleStatus::New);
    }
    finish(&mut agent, b, &module_b);
    assert!(
        calls(&mut agent).is_empty(),
        "the ended graph asks for nothing"
    );
    assert_eq!(status(&agent, &module_b), ModuleStatus::New);
    assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
}

/// HOST-138: with `parser_nesting` 1,000, `parse_module` of `export default 0` with the `0`
/// inside 2,000 nested parentheses answers `Parsed::Errors` with one `SyntaxError` whose
/// `message` contains `parser_nesting`.
#[test]
fn host_138_parse_module_reaches_parser_nesting() {
    let (mut agent, realm) = agent_with(Limits {
        parser_nesting: 1_000,
        ..limits()
    });
    let source = format!(
        "export default {}0{};",
        "(".repeat(2_000),
        ")".repeat(2_000)
    );
    let errors = match agent
        .parse_module(&realm, Source::Utf8(&source), None)
        .unwrap()
    {
        Parsed::Errors(errors) => errors,
        other => panic!("the nested module answered {other:?}"),
    };
    assert_eq!(errors.len(), 1);
    let summary = agent
        .with_cx(&realm, |cx| {
            let error = cx.get(&errors[0]).unwrap();
            cx.error_summary(error).unwrap().unwrap()
        })
        .unwrap();
    assert_eq!(summary.kind, ErrorKind::SyntaxError);
    let message = String::from_utf16(&summary.message.unwrap()).unwrap();
    assert!(message.contains("parser_nesting"), "{message}");
}

/// The table of sources of a chain of `count` modules after the first: `./m<i>.js` imports
/// `./m<i + 1>.js`, the last imports nothing.
fn chain(count: usize) -> Vec<(String, String)> {
    (1..=count)
        .map(|i| {
            let source = if i == count {
                String::new()
            } else {
                format!("import './m{}.js';", i + 1)
            };
            (format!("./m{i}.js"), source)
        })
        .collect()
}

/// Load a chain of 200 modules (`./m1.js` first) with every load finished inside the hook,
/// with `limits`: the answer of `load_requested_modules`, the state of its promise and the
/// specifiers of the hook calls.
fn load_chain(limits: Limits) -> (String, Vec<String>) {
    let (mut agent, realm) = agent_with(limits);
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = chain(199);
    let root = module(&mut agent, &realm, "import './m1.js';");
    let answer = match agent.load_requested_modules(&root, None).unwrap() {
        Outcome::Normal(graph) => promise(&mut agent, &realm, &graph),
        other => format!("{other:?}"),
    };
    (answer, calls(&mut agent))
}

/// `engine.md`, decision 3, "Modules", items 1 and 2: the walk of a chain of 200 modules, each
/// load finished inside the hook, spends a step per module visited and per request read and
/// the steps that make the modules `Unlinked`: with 300 steps per entry it ends in
/// `Terminated(StepBudget)`, with 100,000 the graph is fulfilled. With `reentry_depth` 8 the
/// finishes past the eighth nested walk leave their visits to the walk below, and the hook
/// calls come in the same order.
#[test]
fn a_graph_of_many_modules_ends_in_step_budget() {
    let (ended, _) = load_chain(Limits {
        steps_per_entry: 300,
        ..limits()
    });
    assert_eq!(ended, "Terminated(StepBudget)");
    let (fulfilled, calls) = load_chain(Limits {
        steps_per_entry: 100_000,
        ..limits()
    });
    assert_eq!(fulfilled, "Fulfilled(Undefined)");
    let expected: Vec<String> = (1..=199).map(|i| format!("./m{i}.js")).collect();
    assert_eq!(calls, expected);
    let (shallow, shallow_calls) = load_chain(Limits {
        steps_per_entry: 100_000,
        reentry_depth: 8,
        ..limits()
    });
    assert_eq!(shallow, "Fulfilled(Undefined)");
    assert_eq!(shallow_calls, expected);
}

/// A cycle (`./a.js`, the first module, imports `./b.js`, which imports `./a.js`), every load
/// finished inside the hook from a table with one module per specifier: each request is asked
/// for once, the second file is parsed once, the walk stops at the module it visited, and both
/// modules end `Unlinked` with the promise fulfilled.
#[test]
fn a_cycle_of_modules_loads_each_once() {
    let (mut agent, realm) = agent();
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = vec![("./b.js".to_string(), "import './a.js';".to_string())];
    let root = module(&mut agent, &realm, "import './b.js';");
    let root_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&root))
        .unwrap()
        .unwrap();
    loader(&mut agent).root = Some(("./a.js".to_string(), root_ref));
    let graph = load(&mut agent, &root, None);
    assert_eq!(calls(&mut agent), ["./b.js", "./a.js"]);
    assert_eq!(
        loader(&mut agent).events,
        ["load ./b.js", "load ./a.js", "done ./a.js", "done ./b.js"]
    );
    let parsed: Vec<ModuleRef> = loader(&mut agent)
        .parsed
        .iter()
        .map(|(_, module)| *module)
        .collect();
    assert_eq!(parsed.len(), 1, "the second file is parsed once");
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    // The module of `./b.js` is held by the first module's [[LoadedModules]].
    let second = agent
        .with_cx(&realm, |cx| cx.module_status(parsed[0]))
        .unwrap();
    assert_eq!(second, Ok(ModuleStatus::Unlinked));
}
