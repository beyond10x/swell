//! Module records and the load hand-over (`docs/design/host-interface.md`, section 9;
//! ECMA-262 16.2.1.6.1.1, `#sec-LoadRequestedModules`): `parse_module`,
//! `load_requested_modules`, `finish_loading_imported_module` and the reads, with HOST-39,
//! HOST-56 to HOST-61, HOST-63, HOST-67, HOST-76 and HOST-138, and the charged walk of a graph
//! (`docs/design/engine.md`, decision 3, "Modules", items 1, 2 and 6). Written by
//! `story:module-records-loading-and-module-runs`.
//!
//! The host of these tests records the specifier of every load request it is handed. It keeps
//! the request for the test to finish later, or, with `inside` set, finishes it inside the hook
//! (but for the specifiers of `keep`) with a module it parses from its table of sources (one
//! module per specifier, the first module of the graph under its own specifier). Some tests use
//! hooks of their own. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds, stack_thread, stack_with_room};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, AgentState, Completion, Cx, ErrorKind, FinishError, FinishErrorKind, HookCx, HostCall,
    HostData, HostDefined, HostError, ImportAttribute, Limits, LoadRequest, Module, ModuleRef,
    ModuleStatus, Outcome, Parsed, PromiseState, PropertyKey, Realm, RealmRef, Referrer, Root,
    Source, Termination, Tracer, Value,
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
    /// The specifiers the hook keeps for the test even with `inside` set.
    keep: Vec<&'static str>,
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
    /// What the host function `note` and the host microtasks of the tests recorded.
    notes: Vec<String>,
    /// A function a host microtask of the tests calls.
    churn: Option<Root>,
    /// A module a host microtask of the tests parsed.
    job_module: Option<ModuleRef>,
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
    if !state.inside || state.keep.contains(&specifier.as_str()) {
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
    agent_with_hooks(HOOKS, limits)
}

/// An agent of the host of these tests with the hooks `hooks` and `limits`, and a realm.
fn agent_with_hooks(hooks: Hooks, limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Loader::default(), hooks), limits, seeds()).unwrap();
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

/// `module/loading.rs`, "Termination", and HOST-76: a walk a budget ends leaves the
/// graph's promise pending and every module that was `New` still `New`. Every step budget from
/// 1 to 40 is tried, for a load of a module with no request and for the finish of the one
/// load of a module with one: an entry that ends in `Terminated` leaves the modules `New` and
/// the promise `Pending`; one that ends `Normal` fulfils and makes them `Unlinked`.
#[test]
fn a_step_budget_that_ends_loading_leaves_every_module_new() {
    let (mut ended_loads, mut ended_finishes) = (0, 0);
    for steps in 1..=40_u64 {
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: steps,
            ..limits()
        });
        let lone = module(&mut agent, &realm, "");
        match agent.load_requested_modules(&lone, None).unwrap() {
            Outcome::Normal(graph) => {
                assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
                assert_eq!(
                    status(&agent, &lone),
                    ModuleStatus::Unlinked,
                    "{steps} steps"
                );
            }
            Outcome::Terminated(_) => {
                ended_loads += 1;
                assert_eq!(
                    status(&agent, &lone),
                    ModuleStatus::New,
                    "load, {steps} steps"
                );
            }
            other => panic!("{other:?}"),
        }
        let root = module(&mut agent, &realm, "import './a.js';");
        let graph = match agent.load_requested_modules(&root, None).unwrap() {
            Outcome::Normal(graph) => graph,
            Outcome::Terminated(_) => continue,
            other => panic!("{other:?}"),
        };
        let [a] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
        let module_a = module(&mut agent, &realm, "");
        match agent
            .finish_loading_imported_module(a, Ok(&module_a))
            .unwrap()
        {
            Outcome::Normal(()) => {
                assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
                assert_eq!(
                    status(&agent, &root),
                    ModuleStatus::Unlinked,
                    "{steps} steps"
                );
            }
            Outcome::Terminated(termination) => {
                ended_finishes += 1;
                assert_eq!(termination, Termination::StepBudget);
                assert_eq!(
                    (status(&agent, &root), status(&agent, &module_a)),
                    (ModuleStatus::New, ModuleStatus::New),
                    "finish, {steps} steps"
                );
                assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(ended_loads > 0 && ended_finishes > 0);
}

/// A host function that finishes a load through `cx.finish_loading_imported_module`
/// after `nested` calls of itself through `cx.call`.
fn finish_in_a_host_function(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let nested = match call.args.first() {
        Some(Value::Number(n)) => *n,
        _ => 0.0,
    };
    if nested > 0.0 {
        return cx
            .call(
                Value::Object(call.callee),
                Value::Undefined,
                &[Value::Number(nested - 1.0)],
            )
            .unwrap();
    }
    let state = cx.host_mut().state_mut::<Loader>();
    let request = state.loads.pop().unwrap();
    let realm = state.realm.unwrap();
    let module = match cx.parse_module(realm, Source::Utf8(""), None).unwrap() {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let answer = match cx.finish_loading_imported_module(request, Ok(module)) {
        Ok(Ok(())) => "Normal".to_string(),
        Ok(Err(abrupt)) => format!("{abrupt:?}"),
        Err(error) => format!("{:?}", error.error),
    };
    cx.host_mut().state_mut::<Loader>().events.push(answer);
    Ok(Value::Undefined)
}

/// HOST-39 and decision 10. A host function may finish a load (`Cx` has the call,
/// by decision 5's rule); a finish made in the innermost host function `reentry_depth` allows
/// completes the graph like any other: the agent stays `Alive`, the finish answers `Normal`,
/// the promise is fulfilled. The promise is settled by no call (`module/loading.rs`, "The
/// promise"), so nothing of the graph's end counts against the bound.
#[test]
fn a_finish_in_a_host_function_at_the_reentry_bound_does_not_fault() {
    for reentry_depth in [1_u32, 3] {
        let (mut agent, realm) = agent_with(Limits {
            reentry_depth,
            ..limits()
        });
        let root = module(&mut agent, &realm, "import './a.js';");
        let graph = load(&mut agent, &root, None);
        let called = agent
            .with_cx(&realm, |cx| {
                let realm = cx.realm_ref(&realm).unwrap();
                let f = cx
                    .new_host_function(realm, "finish", 1, finish_in_a_host_function, false, None)
                    .unwrap()
                    .unwrap();
                let nested = Value::Number(f64::from(reentry_depth));
                format!(
                    "{:?}",
                    cx.call(Value::Object(f), Value::Undefined, &[nested])
                )
            })
            .unwrap();
        let events = loader(&mut agent).events.clone();
        assert_eq!(
            agent.state(),
            AgentState::Alive,
            "reentry_depth {reentry_depth}: call {called}, finish {events:?}"
        );
        assert_eq!(events, ["Normal"]);
        assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
        assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    }
}

/// HOST-39 with `reentry_depth` 0, a value the limits allow (HOST-15 runs it):
/// `load_requested_modules` never answers `Throw`, for a module with one request and for one
/// with none.
#[test]
fn load_requested_modules_with_reentry_depth_0_never_throws() {
    let (mut agent, realm) = agent_with(Limits {
        reentry_depth: 0,
        ..limits()
    });
    for source in ["import './a.js';", ""] {
        let root = module(&mut agent, &realm, source);
        let answer = agent.load_requested_modules(&root, None).unwrap();
        assert!(
            !matches!(answer, Outcome::Throw(_)),
            "{source:?} answered {answer:?}"
        );
    }
}

/// A hook that keeps every request and, handed `./b.js`, finishes every request it
/// keeps, in the order it was handed them, with the module of the table of sources.
fn finish_kept_at_b(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Loader>();
    state.calls.push(specifier.clone());
    state.loads.push(request);
    if specifier != "./b.js" {
        return;
    }
    let kept = std::mem::take(&mut cx.host_mut().state_mut::<Loader>().loads);
    for request in kept {
        let name = String::from_utf16(request.specifier()).unwrap();
        let module = module_for(cx, &name).unwrap();
        let finished = cx.finish_loading_imported_module(request, Ok(module));
        assert!(finished.is_ok(), "{finished:?}");
    }
}

const FINISH_KEPT_AT_B: Hooks = Hooks {
    host_load_imported_module: finish_kept_at_b,
    ..Hooks::PROVIDED
};

/// `module/loading.rs`, "Nesting": at the bound of the nested walks the hook calls come in
/// the order of the draft's recursion. The first module imports `./a.js` and `./b.js`; the hook of `./b.js` finishes `./a.js`
/// (which imports `./x.js`) and then `./b.js` (which imports `./y.js`). In the draft's recursion
/// the first finish asks for `./x.js` before the second asks for `./y.js`; the order of the
/// hook calls is the same with `reentry_depth` 256 and with 1, where both finishes are at the
/// bound.
#[test]
fn finishes_at_the_nesting_bound_keep_the_order_of_the_hook_calls() {
    let mut orders = Vec::new();
    for reentry_depth in [256_u32, 1] {
        let (mut agent, realm) = agent_with_hooks(
            FINISH_KEPT_AT_B,
            Limits {
                reentry_depth,
                ..limits()
            },
        );
        loader(&mut agent).sources = vec![
            ("./a.js".to_string(), "import './x.js';".to_string()),
            ("./b.js".to_string(), "import './y.js';".to_string()),
        ];
        let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
        let graph = load(&mut agent, &root, None);
        assert_eq!(promise(&mut agent, &realm, &graph), "Pending");
        orders.push(calls(&mut agent));
    }
    assert_eq!(orders[0], ["./a.js", "./b.js", "./x.js", "./y.js"]);
    assert_eq!(orders[1], orders[0], "reentry_depth 1 against 256");
}

/// Point 1 of the brief. A second `load_requested_modules` of a module whose first
/// graph was rejected asks the host again only for the request that has no loaded module, and
/// loads; the first graph stays rejected.
#[test]
fn a_second_load_after_a_rejected_one_asks_again_and_loads() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
    let first = load(&mut agent, &root, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    calls(&mut agent);
    let module_a = module(&mut agent, &realm, "");
    finish(&mut agent, a, &module_a);
    let thrown = number(&mut agent, &realm, 2.0);
    let finished = agent.finish_loading_imported_module(b, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(promise(&mut agent, &realm, &first), "Rejected(Number(2.0))");
    assert_eq!(status(&agent, &root), ModuleStatus::New);
    let second = load(&mut agent, &root, None);
    assert_eq!(calls(&mut agent), ["./b.js"]);
    let [b] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let module_b = module(&mut agent, &realm, "");
    finish(&mut agent, b, &module_b);
    assert_eq!(promise(&mut agent, &realm, &second), "Fulfilled(Undefined)");
    for module in [&root, &module_a, &module_b] {
        assert_eq!(status(&agent, module), ModuleStatus::Unlinked);
    }
    assert_eq!(promise(&mut agent, &realm, &first), "Rejected(Number(2.0))");
}

/// Point 1 of the brief. A diamond with a cycle back and a self-import, every load
/// finished inside the hook from a table with one module per specifier: the first module
/// imports `./b.js`, `./c.js` and itself; `./b.js` and `./c.js` import `./d.js`, which imports
/// `./b.js`. Each (referrer, request) pair is asked for once, in the draft's order, each file
/// is parsed once, and every module ends `Unlinked`.
#[test]
fn a_diamond_with_a_cycle_and_a_self_import_loads_each_module_once() {
    let (mut agent, realm) = agent();
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = vec![
        ("./b.js".to_string(), "import './d.js';".to_string()),
        ("./c.js".to_string(), "import './d.js';".to_string()),
        ("./d.js".to_string(), "import './b.js';".to_string()),
    ];
    let root = module(
        &mut agent,
        &realm,
        "import './b.js'; import './c.js'; import './root.js';",
    );
    let root_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&root))
        .unwrap()
        .unwrap();
    loader(&mut agent).root = Some(("./root.js".to_string(), root_ref));
    let graph = load(&mut agent, &root, None);
    assert_eq!(
        calls(&mut agent),
        [
            "./b.js",
            "./d.js",
            "./b.js",
            "./c.js",
            "./d.js",
            "./root.js"
        ]
    );
    let parsed: Vec<ModuleRef> = loader(&mut agent)
        .parsed
        .iter()
        .map(|(_, module)| *module)
        .collect();
    assert_eq!(parsed.len(), 3);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
}

/// Point 4 of the brief. A module record keeps its [[Realm]] when the host drops
/// the realm's root (its trace marks it: `load_requested_modules` enters it), and its
/// [[HostDefined]] goes with the record once nothing holds the record.
#[test]
fn a_module_keeps_its_realm_and_drops_its_host_defined_with_it() {
    let (mut agent, realm) = agent();
    let defined: HostDefined = Rc::new(Name("kept"));
    let lone = match agent
        .parse_module(&realm, Source::Utf8(""), Some(Rc::clone(&defined)))
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    drop(realm);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let graph = match agent.load_requested_modules(&lone, None) {
        Ok(Outcome::Normal(graph)) => graph,
        other => panic!("{other:?}"),
    };
    assert!(matches!(
        agent.promise_state(&graph),
        Ok(PromiseState::Fulfilled(_))
    ));
    assert_eq!(agent.module_status(&lone), Ok(ModuleStatus::Unlinked));
    assert_eq!(Rc::strong_count(&defined), 2);
    drop(lone);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    assert_eq!(
        Rc::strong_count(&defined),
        1,
        "the record dropped its [[HostDefined]]"
    );
}

/// Whether a chain of `count` modules after the first loads, every load finished
/// inside the hook, with `steps` per entry.
fn chain_loads(count: usize, steps: u64) -> bool {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: steps,
        ..limits()
    });
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = chain(count);
    let root = module(&mut agent, &realm, "import './m1.js';");
    match agent.load_requested_modules(&root, None).unwrap() {
        Outcome::Normal(graph) => promise(&mut agent, &realm, &graph) == "Fulfilled(Undefined)",
        _ => false,
    }
}

/// The fewest steps per entry with which a chain of `count` modules loads.
fn least_steps(count: usize) -> u64 {
    let (mut low, mut high) = (1_u64, 2_048_u64);
    while low < high {
        let middle = (low + high) / 2;
        if chain_loads(count, middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

/// Point 3 of the brief, `engine.md` decision 3, "Modules", items 1 and 2. A module
/// of a chain costs its visit, the read of its one request and its step at the end (the
/// change to `Unlinked`): the fewest steps a chain loads with grow by exactly 3 per module, so
/// a walk that drops one of the three charges fails here.
#[test]
fn the_walk_spends_three_steps_per_module_of_a_chain() {
    let (ten, twenty, forty) = (least_steps(10), least_steps(20), least_steps(40));
    assert_eq!(
        (twenty - ten, forty - twenty),
        (30, 60),
        "{ten} {twenty} {forty}"
    );
}

/// Point 3 of the brief. A module with 10,000 requests whose loads the host keeps,
/// with 64 KiB of the memory budget left, ends loading in `Terminated(MemoryBudget)` before
/// its last request, stays `New`, and a kept request finished later answers `Normal(())` and
/// changes nothing.
#[test]
fn ten_thousand_requests_under_a_small_budget_end_in_memory_budget() {
    let (mut agent, realm) = agent();
    let source: String = (0..10_000)
        .map(|i| format!("import './m{i}.js';"))
        .collect();
    let many = module(&mut agent, &realm, &source);
    let eaten = leave_room(&mut agent, &realm, 64 * 1024);
    let ended = agent.load_requested_modules(&many, None).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
        "{ended:?}"
    );
    let asked = calls(&mut agent).len();
    assert!(asked > 0 && asked < 10_000, "{asked} hook calls");
    assert_eq!(status(&agent, &many), ModuleStatus::New);
    drop(eaten);
    let mut kept = loads(&mut agent);
    kept.truncate(3);
    let module_x = module(&mut agent, &realm, "import './y.js';");
    for request in kept {
        finish(&mut agent, request, &module_x);
    }
    assert!(calls(&mut agent).is_empty());
    assert_eq!(status(&agent, &many), ModuleStatus::New);
    assert_eq!(status(&agent, &module_x), ModuleStatus::New);
}

/// HOST-76, "a later finish of one of its loads answers `Normal(())` and changes
/// nothing": the referrer's [[LoadedModules]] does not keep the module of a finish of a graph a
/// memory budget ended, so a second graph of the same module asks the host for that request
/// again.
#[test]
fn a_finish_of_an_ended_graph_leaves_loaded_modules_as_they_were() {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
    let _graph = load(&mut agent, &root, None);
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
    finish(&mut agent, b, &module_b);
    let _again = load(&mut agent, &root, None);
    let asked = calls(&mut agent);
    assert_eq!(
        asked.last().map(String::as_str),
        Some("./b.js"),
        "{:?}",
        asked.len()
    );
}

/// Point 3 of the brief, decision 10 and `Limits::min_stack_bytes`. A chain of
/// 1,000 modules, every load finished inside the hook, nests its walks up to `reentry_depth`
/// and loads on the stack `limits` promise (seven eighths of it).
#[test]
fn a_chain_of_a_thousand_modules_loads_on_the_promised_stack() {
    let room = stack_with_room(limits());
    let answer = stack_thread(room)
        .spawn(|| {
            let (mut agent, realm) = agent();
            loader(&mut agent).inside = true;
            loader(&mut agent).sources = chain(999);
            let root = module(&mut agent, &realm, "import './m1.js';");
            let graph = load(&mut agent, &root, None);
            (promise(&mut agent, &realm, &graph), calls(&mut agent).len())
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(answer, ("Fulfilled(Undefined)".to_string(), 999));
}

/// The host function `note`: it records its first argument, a String, in the host's notes.
fn note(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let line = match call.args.first().copied() {
        Some(Value::String(string)) => cx.to_rust_string_lossy(string).unwrap(),
        other => format!("{other:?}"),
    };
    cx.host_mut().state_mut::<Loader>().notes.push(line);
    Ok(Value::Undefined)
}

/// Set the global `name` of `realm` to what `value` holds.
fn set_global(agent: &mut Agent<Scripted>, realm: &Realm, name: &str, value: &Root) {
    let global = agent.global_object(realm).unwrap();
    agent
        .with_cx(realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global object");
            };
            let value = cx.get(value).unwrap();
            let key = PropertyKey::String(cx.new_string(name).unwrap());
            cx.set(global, key, value, true).unwrap().unwrap();
        })
        .unwrap();
}

/// Make the host function [`note`] the global `note` of `realm`.
fn define_note(agent: &mut Agent<Scripted>, realm: &Realm) {
    let function = agent
        .with_cx(realm, |cx| {
            let home = cx.realm_ref(realm).unwrap();
            let function = cx
                .new_host_function(home, "note", 1, note, false, None)
                .unwrap()
                .unwrap();
            cx.root(Value::Object(function)).unwrap()
        })
        .unwrap();
    set_global(agent, realm, "note", &function);
}

/// The script `source`, which must complete normally.
fn run(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) {
    let script = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} answered {other:?}"),
    };
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(outcome, Outcome::Normal(_)),
        "{source:?} answered {outcome:?}"
    );
}

/// What the last finish of a sweep finishes `./a.js` with.
#[derive(Clone, Copy, Debug)]
enum Last {
    /// Its module.
    Module,
    /// The thrown Number 76.
    Thrown,
}

/// What the entry of the last finish of a sweep has left.
#[derive(Clone, Copy, Debug)]
enum Budget {
    /// So many steps.
    Steps(u64),
    /// So many bytes of the memory budget.
    Room(u64),
}

/// How the last finish of a sweep ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Swept {
    /// `Normal(())`.
    Normal,
    /// `Terminated`, before the graph's end: every module `New`, the promise pending.
    Before,
    /// `Terminated`, after the graph's end was done whole.
    After,
}

/// The steps per entry of the agents of the sweeps.
const SWEEP_STEPS: u64 = 100_000;

/// One run of a sweep (`module/loading.rs`, "Termination"). The first module imports `./a.js`,
/// which the host keeps; `./a.js` imports `./b.js`, which the hook finishes inside with a
/// module parsed before; the promise has a reaction for each settlement, which notes it. The
/// last finish, of `./a.js` with `last`, runs in an entry with `budget` left. After a
/// `Terminated` the graph is in one of two states, checked here: every module `New`, the
/// promise pending and the graph ended (the host holds no request of it, a checkpoint runs no
/// reaction, and a new graph of the first module loads while the promise stays pending); or
/// the graph's end done whole (with the module every module `Unlinked` and the promise
/// fulfilled, with the thrown value the promise rejected with it), its reaction queued or not.
fn sweep(last: Last, budget: Budget) -> Swept {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = module(&mut agent, &realm, "import './a.js';");
    let module_a = module(&mut agent, &realm, "import './b.js';");
    let module_b = module(&mut agent, &realm, "");
    let b_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&module_b))
        .unwrap()
        .unwrap();
    let state = loader(&mut agent);
    state.inside = true;
    state.keep = vec!["./a.js"];
    state.parsed = vec![("./b.js".to_string(), b_ref)];
    let graph = load(&mut agent, &root, None);
    let [a] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    set_global(&mut agent, &realm, "graph", &graph);
    run(
        &mut agent,
        &realm,
        "graph.then(() => note('fulfilled'), (e) => note('rejected ' + e));",
    );
    let thrown = number(&mut agent, &realm, 76.0);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let (spent, used) = (
        agent.last_entry_steps().unwrap(),
        agent.heap_bytes().unwrap(),
    );
    let answer = agent
        .with_cx(&realm, |cx| {
            let result = match last {
                Last::Module => Ok(cx.module_ref(&module_a).unwrap()),
                Last::Thrown => Err(cx.get(&thrown).unwrap()),
            };
            let _eaten = match budget {
                Budget::Steps(steps) => {
                    cx.charge_steps(SWEEP_STEPS - spent - steps).unwrap();
                    None
                }
                Budget::Room(room) => Some(
                    cx.charge_host_bytes(limits().memory_bytes - used - room)
                        .unwrap(),
                ),
            };
            match cx.finish_loading_imported_module(a, result) {
                Ok(Ok(())) => None,
                Ok(Err(abrupt)) => Some(format!("{abrupt:?}")),
                Err(error) => panic!("the finish answered {:?}", error.error),
            }
        })
        .unwrap();
    let statuses: Vec<ModuleStatus> = [&root, &module_a, &module_b]
        .into_iter()
        .map(|module| status(&agent, module))
        .collect();
    let settled = promise(&mut agent, &realm, &graph);
    let (end_statuses, end_promise, end_note) = match last {
        Last::Module => (
            [ModuleStatus::Unlinked; 3],
            "Fulfilled(Undefined)",
            "fulfilled",
        ),
        Last::Thrown => (
            [ModuleStatus::New; 3],
            "Rejected(Number(76.0))",
            "rejected 76",
        ),
    };
    let context = format!("{last:?}, {budget:?}: {answer:?}");
    let Some(ended) = answer else {
        assert_eq!(
            (statuses.as_slice(), settled.as_str()),
            (end_statuses.as_slice(), end_promise),
            "{context}"
        );
        return Swept::Normal;
    };
    assert!(ended.starts_with("Terminated("), "{context}");
    assert!(loads(&mut agent).is_empty(), "{context}");
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(Outcome::Normal(_))
    ));
    let notes = std::mem::take(&mut loader(&mut agent).notes);
    if settled == "Pending" {
        assert_eq!(statuses, [ModuleStatus::New; 3], "{context}");
        assert!(notes.is_empty(), "{context}: {notes:?}");
        if let Last::Module = last {
            let again = load(&mut agent, &root, None);
            assert_eq!(promise(&mut agent, &realm, &again), "Fulfilled(Undefined)");
        }
        assert_eq!(promise(&mut agent, &realm, &graph), "Pending", "{context}");
        return Swept::Before;
    }
    assert_eq!(
        (statuses.as_slice(), settled.as_str()),
        (end_statuses.as_slice(), end_promise),
        "{context}"
    );
    assert!(
        notes.is_empty() || notes == [end_note],
        "{context}: {notes:?}"
    );
    Swept::After
}

/// The kinds of the sweep of `last` over the budgets `budget(0)`, `budget(1)`, ... up to the
/// first that answers `Normal`, which is its index in the answer; at most `most` of them.
fn sweep_all(last: Last, budget: impl Fn(u64) -> Budget, most: u64) -> (u64, Vec<Swept>) {
    let mut kinds = Vec::new();
    for index in 0..=most {
        match sweep(last, budget(index)) {
            Swept::Normal => return (index, kinds),
            kind => kinds.push(kind),
        }
    }
    panic!("{last:?} did not load within {most} budgets: {kinds:?}");
}

/// `module/loading.rs`, "Termination" (correction 1, ruling 1): every step budget from 0 up to
/// the one that loads a graph of three modules with a reaction on its promise ends either
/// before the graph's end or after it, never between. The last finish spends 7 steps: the
/// visit of `./a.js` (1), the read of its request (1), the visit of `./b.js` inside the hook
/// (1), no step for the two ends of the loops, the change of the three modules to `Unlinked`
/// (3, charged together before any changes), FulfillPromise (none: no call), and the queueing
/// of the reaction (1). So 0 to 5 steps end before, 6 after (the reaction not queued), and 7
/// load. A rejection with a thrown value spends RejectPromise (none) and the queueing of the
/// reaction (1): 0 steps end with the promise rejected, 1 loads.
#[test]
fn a_step_budget_ends_a_graph_before_its_end_or_after_it() {
    let (loads_at, kinds) = sweep_all(Last::Module, Budget::Steps, 64);
    assert_eq!(loads_at, 7, "{kinds:?}");
    let mut expected = vec![Swept::Before; 6];
    expected.push(Swept::After);
    assert_eq!(kinds, expected);
    let (rejects_at, kinds) = sweep_all(Last::Thrown, Budget::Steps, 64);
    assert_eq!((rejects_at, kinds), (1, vec![Swept::After]));
}

/// The step of the memory sweep, in bytes.
const ROOM_STEP: u64 = 16;

/// `module/loading.rs`, "Termination" (correction 1, ruling 1): every memory budget from the
/// smallest that loads down to 0, at 16 bytes apart, ends a graph of three modules with a
/// reaction on its promise either before the graph's end or after it, never between: below the
/// bytes of the request of `./b.js` before, below those of the reaction's queued job after.
/// A rejection ends with the promise rejected at every budget below the one that loads.
#[test]
fn a_memory_budget_ends_a_graph_before_its_end_or_after_it() {
    let (_, kinds) = sweep_all(Last::Module, |i| Budget::Room(i * ROOM_STEP), 512);
    let before = kinds
        .iter()
        .take_while(|kind| **kind == Swept::Before)
        .count();
    assert!(before > 0, "{kinds:?}");
    assert!(kinds.len() > before, "{kinds:?}");
    assert!(
        kinds[before..].iter().all(|kind| *kind == Swept::After),
        "{kinds:?}"
    );
    let (_, kinds) = sweep_all(Last::Thrown, |i| Budget::Room(i * ROOM_STEP), 512);
    assert!(
        !kinds.is_empty() && kinds.iter().all(|kind| *kind == Swept::After),
        "{kinds:?}"
    );
}

/// The hook of the nesting test: it keeps `./a.js` and `./b.js`; handed `./c.js` it finishes the
/// requests it keeps, in the order it was handed them, and then `./c.js`; it finishes every
/// other request at once. Each with the module of the table of sources.
fn finish_kept_at_c(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Loader>();
    state.calls.push(specifier.clone());
    let finished = match specifier.as_str() {
        "./a.js" | "./b.js" => {
            state.loads.push(request);
            Vec::new()
        }
        "./c.js" => {
            let mut kept = std::mem::take(&mut state.loads);
            kept.push(request);
            kept
        }
        _ => vec![request],
    };
    for request in finished {
        let name = String::from_utf16(request.specifier()).unwrap();
        let module = module_for(cx, &name).unwrap();
        let answer = cx.finish_loading_imported_module(request, Ok(module));
        assert!(matches!(answer, Ok(Ok(()))), "{answer:?}");
    }
}

const FINISH_KEPT_AT_C: Hooks = Hooks {
    host_load_imported_module: finish_kept_at_c,
    ..Hooks::PROVIDED
};

/// `module/loading.rs`, "Nesting" (correction 1, ruling 2): the hook calls of a graph come in
/// one sequence at every `reentry_depth`. The first module imports `./a.js`, `./b.js` and
/// `./c.js`; the hook of `./c.js` finishes three requests: `./a.js` and `./b.js`, kept from two
/// earlier hook calls, and `./c.js`. Below them `./a.js` imports `./a1.js`, which imports
/// `./a2.js`; `./b.js` imports `./b1.js`; `./c.js` imports `./c1.js`; those are finished inside
/// their hooks. With `reentry_depth` 0 and 1 all three finishes of the hook of `./c.js` are at
/// the bound; with 2 they nest and the finishes inside the hooks below them are at the bound;
/// with 64 nothing is. The draft's recursion walks each finished module's subtree at its
/// finish: `./a.js`, `./b.js`, `./c.js`, `./a1.js`, `./a2.js`, `./b1.js`, `./c1.js`; every depth
/// gives that sequence, every module `Unlinked` and the promise fulfilled.
#[test]
fn the_hook_calls_of_a_graph_come_in_one_order_at_every_reentry_depth() {
    let sources = [
        ("./a.js", "import './a1.js';"),
        ("./a1.js", "import './a2.js';"),
        ("./a2.js", ""),
        ("./b.js", "import './b1.js';"),
        ("./b1.js", ""),
        ("./c.js", "import './c1.js';"),
        ("./c1.js", ""),
    ];
    let mut runs = Vec::new();
    for reentry_depth in [0_u32, 1, 2, 64] {
        let (mut agent, realm) = agent_with_hooks(
            FINISH_KEPT_AT_C,
            Limits {
                reentry_depth,
                ..limits()
            },
        );
        loader(&mut agent).sources = sources
            .iter()
            .map(|(name, source)| (name.to_string(), source.to_string()))
            .collect();
        let root = module(
            &mut agent,
            &realm,
            "import './a.js'; import './b.js'; import './c.js';",
        );
        let graph = load(&mut agent, &root, None);
        let parsed = loader(&mut agent).parsed.clone();
        let mut statuses = vec![("root".to_string(), Ok(status(&agent, &root)))];
        for (name, module) in parsed {
            let read = agent
                .with_cx(&realm, |cx| cx.module_status(module))
                .unwrap();
            statuses.push((name, read));
        }
        statuses.sort_by(|left, right| left.0.cmp(&right.0));
        runs.push((
            reentry_depth,
            calls(&mut agent),
            statuses,
            promise(&mut agent, &realm, &graph),
        ));
    }
    let expected = [
        "./a.js", "./b.js", "./c.js", "./a1.js", "./a2.js", "./b1.js", "./c1.js",
    ];
    for (reentry_depth, calls, statuses, settled) in &runs {
        assert_eq!(calls, &expected, "reentry_depth {reentry_depth}");
        assert_eq!(statuses.len(), 8, "reentry_depth {reentry_depth}");
        assert!(
            statuses
                .iter()
                .all(|(_, read)| *read == Ok(ModuleStatus::Unlinked)),
            "reentry_depth {reentry_depth}: {statuses:?}"
        );
        assert_eq!(
            settled, "Fulfilled(Undefined)",
            "reentry_depth {reentry_depth}"
        );
    }
}

/// A [[HostDefined]] that holds an engine value, which its `trace` lists.
struct Holder(Value);

impl HostData for Holder {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        tracer.value(self.0);
    }
}

/// `engine.md`, decision 3, "Modules", item 3 (correction 1, ruling 5): a module record marks
/// what its [[HostDefined]] holds while the record lives, and the mark goes with the record: a
/// String held by nothing but a module's [[HostDefined]] lives through two collections; once
/// the module is collected the record has dropped its [[HostDefined]] (the test holds the last
/// `Rc`, which no collection traces) and the String is freed.
#[test]
fn a_module_marks_its_host_defined_until_the_record_goes() {
    let (mut agent, realm) = agent();
    let (string, kept) = agent
        .with_cx(&realm, |cx| {
            let string = cx.new_string("held by the module").unwrap();
            (string, cx.root(Value::String(string)).unwrap())
        })
        .unwrap();
    let defined: HostDefined = Rc::new(Holder(Value::String(string)));
    let held = match agent
        .parse_module(&realm, Source::Utf8(""), Some(Rc::clone(&defined)))
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    drop(kept);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let read = agent
        .with_cx(&realm, |cx| cx.to_rust_string_lossy(string))
        .unwrap();
    assert_eq!(read, Ok("held by the module".to_string()));
    drop(held);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    assert_eq!(Rc::strong_count(&defined), 1);
    let gone = agent
        .with_cx(&realm, |cx| cx.to_rust_string_lossy(string))
        .unwrap();
    assert_eq!(gone, Err(HostError::StaleHandle));
}

/// The host microtask of the job test: it parses a module, calls the function the host keeps
/// (whose allocation starts a collection), and notes the module's status.
fn parse_in_a_job(cx: &mut Cx<'_, Scripted>) {
    let state = cx.host_mut().state_mut::<Loader>();
    let (realm, churn) = (state.realm.unwrap(), state.churn.take().unwrap());
    let module = match cx.parse_module(realm, Source::Utf8(""), None).unwrap() {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let churn = cx.get(&churn).unwrap();
    let called = cx.call(churn, Value::Undefined, &[]);
    assert!(matches!(called, Ok(Ok(Value::Number(_)))), "{called:?}");
    let read = cx.module_status(module);
    let state = cx.host_mut().state_mut::<Loader>();
    state.notes.push(format!("{read:?}"));
    state.job_module = Some(module);
}

/// HOST-170 for modules (correction 1, ruling 5): a module a host microtask parses with
/// `cx.parse_module` is held for the job, so it lives through a collection the job starts
/// (`churn` allocates twice the heap's bytes); once the job has ended it is no longer held, and
/// a collection frees it.
#[test]
fn a_module_parsed_in_a_job_lives_until_the_job_ends() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    });
    let n = (2 * agent.heap_bytes().unwrap()).max(1 << 20);
    run(
        &mut agent,
        &realm,
        &format!("function churn() {{ return 'x'.repeat({n}).length; }}"),
    );
    let global = agent.global_object(&realm).unwrap();
    let churn = agent
        .with_cx(&realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global object");
            };
            let key = PropertyKey::String(cx.new_string("churn").unwrap());
            let churn = cx.get_property(global, key).unwrap().unwrap();
            cx.root(churn).unwrap()
        })
        .unwrap();
    loader(&mut agent).churn = Some(churn);
    agent
        .queue_microtask(&realm, Box::new(parse_in_a_job))
        .unwrap();
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(Outcome::Normal(_))
    ));
    assert_eq!(loader(&mut agent).notes, ["Ok(New)"]);
    let parsed = loader(&mut agent).job_module.unwrap();
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let gone = agent
        .with_cx(&realm, |cx| cx.module_status(parsed))
        .unwrap();
    assert_eq!(gone, Err(HostError::StaleHandle));
}

/// The hook of the test of many finishes at the bound: it keeps every `./m<i>.js`; handed
/// `./m19.js` it finishes them all in the order it was handed them; it finishes every other
/// request at once. Each with the module of the table of sources.
fn finish_twenty_at_once(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Loader>();
    state.calls.push(specifier.clone());
    let finished = if specifier == "./m19.js" {
        let mut kept = std::mem::take(&mut state.loads);
        kept.push(request);
        kept
    } else if specifier.starts_with("./m") {
        state.loads.push(request);
        Vec::new()
    } else {
        vec![request]
    };
    for request in finished {
        let name = String::from_utf16(request.specifier()).unwrap();
        let module = module_for(cx, &name).unwrap();
        let answer = cx.finish_loading_imported_module(request, Ok(module));
        assert!(matches!(answer, Ok(Ok(()))), "{answer:?}");
    }
}

const FINISH_TWENTY_AT_ONCE: Hooks = Hooks {
    host_load_imported_module: finish_twenty_at_once,
    ..Hooks::PROVIDED
};

/// `module/loading.rs`, "Nesting": with `reentry_depth` 0, twenty finishes in one hook call
/// are all at the bound, more than the walk's first room holds; the walk takes them in the
/// order of the finishes, each with the module below it (`./m<i>.js` imports `./c<i>.js`):
/// the hook calls are `./m0.js` to `./m19.js`, then `./c0.js` to `./c19.js`, and the graph is
/// fulfilled.
#[test]
fn twenty_finishes_at_the_bound_are_taken_in_their_order() {
    let (mut agent, realm) = agent_with_hooks(
        FINISH_TWENTY_AT_ONCE,
        Limits {
            reentry_depth: 0,
            ..limits()
        },
    );
    loader(&mut agent).sources = (0..20)
        .flat_map(|i| {
            [
                (format!("./m{i}.js"), format!("import './c{i}.js';")),
                (format!("./c{i}.js"), String::new()),
            ]
        })
        .collect();
    let source: String = (0..20).map(|i| format!("import './m{i}.js';")).collect();
    let root = module(&mut agent, &realm, &source);
    let graph = load(&mut agent, &root, None);
    let expected: Vec<String> = (0..20)
        .map(|i| format!("./m{i}.js"))
        .chain((0..20).map(|i| format!("./c{i}.js")))
        .collect();
    assert_eq!(calls(&mut agent), expected);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
}
