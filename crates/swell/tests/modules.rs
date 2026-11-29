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

use support::host::{limits, seeds, stack_thread};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, AgentState, Completion, Cx, ErrorKind, FinishError, FinishErrorKind, HookCx, HostCall,
    HostData, HostDefined, HostError, ImportAttribute, Limits, LoadRequest, Module, ModuleRef,
    ModuleStatus, ObjectRef, Outcome, Parsed, PromiseState, PropertyKey, Realm, RealmRef, Referrer,
    RejectionOperation, Root, Source, Termination, Tracer, Value,
};

/// The state of the host of these tests.
#[derive(Default)]
pub(crate) struct Loader {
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
    pub(crate) parsed: Vec<(String, ModuleRef)>,
    /// What the hook did, in order: `load <specifier>` when it starts, `done <specifier>` when
    /// its finish returned.
    events: Vec<String>,
    /// What the host function `note` and the host microtasks of the tests recorded.
    pub(crate) notes: Vec<String>,
    /// A function a host microtask of the tests calls.
    churn: Option<Root>,
    /// A module a host microtask of the tests parsed.
    job_module: Option<ModuleRef>,
    /// The steps of the entries `sweep_loaded` made: the parse of the first module, the load.
    sweep_entries: Vec<u64>,
    /// The promise of a graph the plan hook reads after each of its finishes.
    watch: Option<Root>,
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

pub(crate) fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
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
pub(crate) fn agent_with(limits: Limits) -> (Agent<Scripted>, Realm) {
    agent_with_hooks(HOOKS, limits)
}

/// An agent of the host of these tests with the hooks `hooks` and `limits`, and a realm.
pub(crate) fn agent_with_hooks(hooks: Hooks, limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Loader::default(), hooks), limits, seeds()).unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let realm_ref = agent.with_cx(&realm, |cx| cx.realm_ref(&realm)).unwrap();
    agent.host_mut().state_mut::<Loader>().realm = Some(realm_ref.unwrap());
    (agent, realm)
}

pub(crate) fn agent() -> (Agent<Scripted>, Realm) {
    agent_with(limits())
}

pub(crate) fn loader(agent: &mut Agent<Scripted>) -> &mut Loader {
    agent.host_mut().state_mut::<Loader>()
}

/// `parse_module` of `source`, which must parse.
pub(crate) fn module(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> Module {
    match agent
        .parse_module(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// `load_requested_modules` of `module`, which must answer `Normal` with the promise.
pub(crate) fn load(
    agent: &mut Agent<Scripted>,
    module: &Module,
    host_defined: Option<HostDefined>,
) -> Root {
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
pub(crate) fn shown(agent: &mut Agent<Scripted>, realm: &Realm, root: &Root) -> String {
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
pub(crate) fn promise(agent: &mut Agent<Scripted>, realm: &Realm, promise: &Root) -> String {
    match agent.promise_state(promise).unwrap() {
        PromiseState::Pending => "Pending".to_string(),
        PromiseState::Fulfilled(result) => format!("Fulfilled({})", shown(agent, realm, &result)),
        PromiseState::Rejected(result) => format!("Rejected({})", shown(agent, realm, &result)),
    }
}

pub(crate) fn status(agent: &Agent<Scripted>, module: &Module) -> ModuleStatus {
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

/// The graph of HOST-59: the first module imports `./k.js`, which imports `./a.js`, `./b.js`
/// and `./c.js`; `./a.js` imports `./a1.js` and `./b.js` imports `./b1.js`.
const SOURCES_59: [(&str, &str); 6] = [
    (
        "./k.js",
        "import './a.js'; import './b.js'; import './c.js';",
    ),
    ("./a.js", "import './a1.js';"),
    ("./a1.js", ""),
    ("./b.js", "import './b1.js';"),
    ("./b1.js", ""),
    ("./c.js", ""),
];

/// The statuses of the modules `agent` parsed for the graph of `root` (the host's `parsed`
/// list and `extra`), by specifier.
fn statuses(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    root: &Module,
    extra: &[(String, ModuleRef)],
) -> Vec<(String, Result<ModuleStatus, HostError>)> {
    let mut parsed = loader(agent).parsed.clone();
    parsed.extend_from_slice(extra);
    let mut read = vec![("root".to_string(), Ok(status(agent, root)))];
    for (name, module) in parsed {
        read.push((
            name,
            agent.with_cx(realm, |cx| cx.module_status(module)).unwrap(),
        ));
    }
    read.sort_by(|left, right| left.0.cmp(&right.0));
    read
}

/// How a load ended: the hook calls, the promise and the statuses of its modules.
type Ended = (
    Vec<String>,
    String,
    Vec<(String, Result<ModuleStatus, HostError>)>,
);

/// The load of the graph of HOST-59 with every request kept, each finished after
/// `load_requested_modules` returned, the first kept first.
fn host_59_finished_late() -> Ended {
    let (mut agent, realm) = agent();
    let root = module(&mut agent, &realm, "import './k.js';");
    let graph = load(&mut agent, &root, None);
    let mut made = Vec::new();
    loop {
        let mut kept = loads(&mut agent);
        if kept.is_empty() {
            break;
        }
        let request = kept.remove(0);
        loader(&mut agent).loads = kept;
        let name = String::from_utf16(request.specifier()).unwrap();
        let (_, source) = SOURCES_59.iter().find(|(file, _)| *file == name).unwrap();
        let loaded = module(&mut agent, &realm, source);
        let handle = agent
            .with_cx(&realm, |cx| cx.module_ref(&loaded))
            .unwrap()
            .unwrap();
        made.push((name, handle));
        finish(&mut agent, request, &loaded);
    }
    let settled = promise(&mut agent, &realm, &graph);
    let read = statuses(&mut agent, &realm, &root, &made);
    (calls(&mut agent), settled, read)
}

/// HOST-59: a load finished by host code that a walk called continues the graph when that
/// code returns to the walk, the finishes of one call in their order and before the next
/// request of the same module, at every `reentry_depth`; a load finished with no walk below
/// continues before the finish returns; the result equals that of the loads finished after
/// `load_requested_modules` returned. The test finishes `./k.js` from outside a walk; the
/// walk that finish runs calls the hooks of `./k.js`'s requests: the hook of `./a.js` keeps
/// it, the hook of `./b.js` finishes `./a.js` and then `./b.js`, every other hook finishes
/// its own request. After each finish inside a hook, still inside it, no hook call was made
/// and the graph is as before: the promise pending, every module `New`. When the hook of
/// `./b.js` returns, the walk takes the finish of `./a.js` with its subtree (`./a1.js`), then
/// the finish of `./b.js` with its (`./b1.js`), and only then reads `./c.js`, the next request
/// of `./k.js`. The finish of `./k.js` has made all those calls when it returns, and the graph
/// ends as with every load finished late.
#[test]
fn host_59_a_finish_under_a_walk_continues_when_the_hook_returns_one_outside_before_it_returns() {
    let plan = [
        ("./b.js", vec!["./a.js", "./b.js"]),
        ("./a1.js", vec!["./a1.js"]),
        ("./b1.js", vec!["./b1.js"]),
        ("./c.js", vec!["./c.js"]),
    ];
    let late = host_59_finished_late();
    for reentry_depth in [0_u32, 1, 64] {
        let (mut agent, realm) = plan_agent(reentry_depth, &plan, &SOURCES_59);
        let root = module(&mut agent, &realm, "import './k.js';");
        let graph = load(&mut agent, &root, None);
        let [k] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
        let watched = agent.with_cx(&realm, |cx| cx.duplicate(&graph)).unwrap();
        loader(&mut agent).watch = Some(watched.unwrap());
        let module_k = module(&mut agent, &realm, SOURCES_59[0].1);
        let handle_k = agent
            .with_cx(&realm, |cx| cx.module_ref(&module_k))
            .unwrap()
            .unwrap();
        finish(&mut agent, k, &module_k);
        let settled = promise(&mut agent, &realm, &graph);
        let seen = (
            reentry_depth,
            std::mem::take(&mut loader(&mut agent).events),
        );
        assert_eq!(
            seen,
            (
                reentry_depth,
                [
                    r#"./a.js finished: calls ["./k.js", "./a.js", "./b.js"], Pending, all New"#,
                    r#"./b.js finished: calls ["./k.js", "./a.js", "./b.js"], Pending, all New"#,
                    r#"./a1.js finished: calls ["./k.js", "./a.js", "./b.js", "./a1.js"], Pending, all New"#,
                    r#"./b1.js finished: calls ["./k.js", "./a.js", "./b.js", "./a1.js", "./b1.js"], Pending, all New"#,
                    r#"./c.js finished: calls ["./k.js", "./a.js", "./b.js", "./a1.js", "./b1.js", "./c.js"], Pending, all New"#,
                ]
                .map(String::from)
                .to_vec()
            )
        );
        assert_eq!(
            (reentry_depth, settled.as_str()),
            (reentry_depth, "Fulfilled(Undefined)"),
            "the finish from outside a walk made its hook calls before it returned"
        );
        let read = statuses(
            &mut agent,
            &realm,
            &root,
            &[("./k.js".to_string(), handle_k)],
        );
        let mut called = calls(&mut agent);
        assert_eq!(
            called,
            ["./k.js", "./a.js", "./b.js", "./a1.js", "./b1.js", "./c.js"],
            "reentry_depth {reentry_depth}"
        );
        let mut late_calls = late.0.clone();
        called.sort();
        late_calls.sort();
        assert_eq!(
            (called, settled, read),
            (late_calls, late.1.clone(), late.2.clone()),
            "reentry_depth {reentry_depth} against the late finishes"
        );
    }
    assert_eq!(late.2.len(), 7);
    assert!(
        late.2
            .iter()
            .all(|(_, read)| *read == Ok(ModuleStatus::Unlinked)),
        "{:?}",
        late.2
    );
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
pub(crate) fn leave_room(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    room: u64,
) -> swell::HostBytes {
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
/// hook calls come in the same order, since no walk nests (`module/loading.rs`, "Walks do not
/// nest").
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
/// modules end `Unlinked` with the promise fulfilled. Each finish inside a hook continues
/// when the hook returns (`module/loading.rs`, "Walks do not nest"), so the hook of `./a.js`
/// starts after the hook of `./b.js` ended.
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
        ["load ./b.js", "done ./b.js", "load ./a.js", "done ./a.js"]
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

/// `module/loading.rs`, "Walks do not nest": the finishes of one hook call are taken in their
/// order. The first module imports `./a.js` and `./b.js`; the hook of `./b.js` finishes `./a.js`
/// (which imports `./x.js`) and then `./b.js` (which imports `./y.js`). The walk asks for
/// `./x.js` before `./y.js`, with `reentry_depth` 256 and with 1.
#[test]
fn the_finishes_of_one_hook_call_keep_the_order_of_the_hook_calls() {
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

/// Point 3 of the brief, decision 3 ("Modules", item 1), decision 10 and
/// `Limits::min_stack_bytes`. A chain of 1,000 modules, every load finished inside its hook
/// call, nests no walk: it loads with `reentry_depth` 0 and 64 with the same hook calls, each
/// on a thread whose stack is what its limits promise.
#[test]
fn a_chain_of_a_thousand_modules_loads_without_nesting_at_every_reentry_depth() {
    let mut runs = Vec::new();
    for reentry_depth in [0_u32, 64] {
        let limits = Limits {
            reentry_depth,
            ..limits()
        };
        let answer = stack_thread(limits.min_stack_bytes())
            .spawn(move || {
                let (mut agent, realm) = agent_with(limits);
                loader(&mut agent).inside = true;
                loader(&mut agent).sources = chain(999);
                let root = module(&mut agent, &realm, "import './m1.js';");
                let graph = load(&mut agent, &root, None);
                (promise(&mut agent, &realm, &graph), calls(&mut agent))
            })
            .unwrap()
            .join()
            .unwrap();
        runs.push(answer);
    }
    let expected: Vec<String> = (1..=999).map(|i| format!("./m{i}.js")).collect();
    assert_eq!(runs[0], ("Fulfilled(Undefined)".to_string(), expected));
    assert_eq!(runs[1], runs[0], "reentry_depth 64 against 0");
}

/// `module/loading.rs`, "Walks do not nest", and decision 10: a walk a budget ended leaves no
/// walk running. A request kept from a first graph, finished with no walk below after a
/// second graph's walk ended in `Terminated(StepBudget)`, runs its own walk before the finish
/// returns: the first graph is fulfilled.
#[test]
fn a_finish_after_a_walk_a_budget_ended_runs_its_own_walk() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 300,
        ..limits()
    });
    let first = module(&mut agent, &realm, "import './q.js';");
    let graph = load(&mut agent, &first, None);
    let [q] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = chain(199);
    let second = module(&mut agent, &realm, "import './m1.js';");
    let ended = agent.load_requested_modules(&second, None).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::StepBudget)),
        "{ended:?}"
    );
    loader(&mut agent).inside = false;
    let module_q = module(&mut agent, &realm, "");
    finish(&mut agent, q, &module_q);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &first), ModuleStatus::Unlinked);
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
pub(crate) fn define_note(agent: &mut Agent<Scripted>, realm: &Realm) {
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
pub(crate) fn run(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) {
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
pub(crate) const SWEEP_STEPS: u64 = 100_000;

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

/// The hook of the order test: it keeps `./a.js` and `./b.js`; handed `./c.js` it finishes the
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

/// `module/loading.rs`, "Walks do not nest" (correction 1, ruling 2; correction 2, ruling 1):
/// the hook calls of a graph come in one sequence at every `reentry_depth`. The first module
/// imports `./a.js`, `./b.js` and `./c.js`; the hook of `./c.js` finishes three requests:
/// `./a.js` and `./b.js`, kept from two earlier hook calls, and `./c.js`. Below them `./a.js`
/// imports `./a1.js`, which imports `./a2.js`; `./b.js` imports `./b1.js`; `./c.js` imports
/// `./c1.js`; those are finished inside their hooks. When the hook of `./c.js` returns, the
/// walk takes its three finishes in their order, each with its whole subtree: `./a.js`,
/// `./b.js`, `./c.js`, `./a1.js`, `./a2.js`, `./b1.js`, `./c1.js`; every depth gives that
/// sequence, every module `Unlinked` and the promise fulfilled.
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

/// The hook of the test of many finishes in one hook call: it keeps every `./m<i>.js`; handed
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

/// `module/loading.rs`, "Walks do not nest": twenty finishes in one hook call, more than the
/// walk's first room holds; the walk takes them in the order of the finishes, each with the
/// module below it (`./m<i>.js` imports `./c<i>.js`): the hook calls are `./m0.js` to
/// `./m19.js`, then `./c0.js` to `./c19.js`, and the graph is fulfilled.
#[test]
fn twenty_finishes_in_one_hook_call_are_taken_in_their_order() {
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

thread_local! {
    /// What the plan hook does when it is handed a specifier: the actions it runs after it
    /// keeps the request ([`plan_hook`]).
    static PLAN: std::cell::RefCell<Vec<(&'static str, Vec<&'static str>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The request the host keeps for `name`, the first it was handed.
fn take_kept(cx: &mut HookCx<'_, Scripted>, name: &str) -> Option<LoadRequest> {
    let loads = &mut cx.host_mut().state_mut::<Loader>().loads;
    let at = loads
        .iter()
        .position(|request| String::from_utf16_lossy(request.specifier()) == name)?;
    Some(loads.remove(at))
}

/// Finish `request` with the module of the table of sources, or with the thrown Number 7;
/// with a watched graph, note after the finish returned the hook calls so far, whether the
/// graph's promise is pending, and whether every module the hook parsed is `New`.
fn plan_finish(cx: &mut HookCx<'_, Scripted>, request: LoadRequest, thrown: bool) {
    let name = String::from_utf16(request.specifier()).unwrap();
    let answer = if thrown {
        cx.finish_loading_imported_module(request, Err(Value::Number(7.0)))
    } else {
        let module = module_for(cx, &name).unwrap();
        cx.finish_loading_imported_module(request, Ok(module))
    };
    assert!(matches!(answer, Ok(Ok(()))), "{name}: {answer:?}");
    let Some(watched) = cx.host_mut().state_mut::<Loader>().watch.take() else {
        return;
    };
    let pending = matches!(cx.promise_state(&watched), Ok(PromiseState::Pending));
    let state = cx.host_mut().state_mut::<Loader>();
    let (called, parsed) = (state.calls.clone(), state.parsed.clone());
    let all_new = parsed
        .iter()
        .all(|(_, module)| cx.module_status(*module) == Ok(ModuleStatus::New));
    let state = cx.host_mut().state_mut::<Loader>();
    state.watch = Some(watched);
    state.events.push(format!(
        "{name} finished: calls {called:?}, {}, {}",
        if pending { "Pending" } else { "settled" },
        if all_new { "all New" } else { "not all New" }
    ));
}

/// A hook that keeps every request, then runs the actions of the plan for its specifier: a
/// specifier finishes the kept request of it with its module, `!` and a specifier with a
/// thrown value, and `*` finishes the kept requests one by one, the oldest first, until the
/// host keeps none (a host that drains its queue in the hook).
fn plan_hook(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Loader>();
    state.calls.push(specifier.clone());
    state.loads.push(request);
    let actions = PLAN.with(|plan| {
        plan.borrow()
            .iter()
            .find(|(name, _)| *name == specifier)
            .map(|(_, actions)| actions.clone())
    });
    for action in actions.unwrap_or_default() {
        if action == "*" {
            loop {
                let state = cx.host_mut().state_mut::<Loader>();
                if state.loads.is_empty() {
                    break;
                }
                let request = state.loads.remove(0);
                plan_finish(cx, request, false);
            }
        } else if let Some(name) = action.strip_prefix('!') {
            if let Some(request) = take_kept(cx, name) {
                plan_finish(cx, request, true);
            }
        } else if let Some(request) = take_kept(cx, action) {
            plan_finish(cx, request, false);
        }
    }
}

const PLAN_HOOKS: Hooks = Hooks {
    host_load_imported_module: plan_hook,
    ..Hooks::PROVIDED
};

/// An agent with the plan hook, the plan `plan` and the table `sources`, at `reentry_depth`.
fn plan_agent(
    reentry_depth: u32,
    plan: &[(&'static str, Vec<&'static str>)],
    sources: &[(&str, &str)],
) -> (Agent<Scripted>, Realm) {
    PLAN.with(|kept| *kept.borrow_mut() = plan.to_vec());
    let (mut agent, realm) = agent_with_hooks(
        PLAN_HOOKS,
        Limits {
            reentry_depth,
            ..limits()
        },
    );
    loader(&mut agent).sources = sources
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    (agent, realm)
}

/// The graphs of the roots `roots`, loaded one after the other with the plan `plan` and the
/// table `sources`, at `reentry_depth`: the hook calls of each `load_requested_modules`, then
/// each graph's promise and each root's status.
fn run_plan(
    reentry_depth: u32,
    plan: &[(&'static str, Vec<&'static str>)],
    sources: &[(&str, &str)],
    roots: &[&str],
) -> Vec<String> {
    let (mut agent, realm) = plan_agent(reentry_depth, plan, sources);
    let mut seen = Vec::new();
    let mut graphs = Vec::new();
    let mut modules = Vec::new();
    for source in roots {
        let root = module(&mut agent, &realm, source);
        loader(&mut agent).parsed.clear();
        graphs.push(load(&mut agent, &root, None));
        seen.push(format!("calls {:?}", calls(&mut agent)));
        modules.push(root);
    }
    for (graph, root) in graphs.iter().zip(&modules) {
        let settled = promise(&mut agent, &realm, graph);
        seen.push(format!("{settled} {:?}", status(&agent, root)));
    }
    seen
}

/// `module/loading.rs`, "Walks do not nest" (correction 2, ruling 1): a host that finishes
/// several requests in one hook call sees what they cause after the call returns, at every
/// `reentry_depth`. The host keeps every request; handed `./b.js` it finishes what it keeps,
/// the oldest first, until it keeps none. The first module imports `./a.js` and `./b.js`;
/// `./a.js` imports `./x.js`, which imports `./z.js`; `./b.js` imports `./y.js`. The finishes
/// of `./a.js` and `./b.js` are made by host code the walk called, so each leaves its
/// continuation for the walk and asks for nothing before it returns: the host's queue is empty
/// after the second, and its hook call ends. The walk then takes the two finishes and asks for
/// `./x.js` and `./y.js`, which the host keeps, as it keeps every request it is handed outside
/// the hook of `./b.js`. So the hook calls are `./a.js`, `./b.js`, `./x.js`, `./y.js`, the promise
/// is pending and the modules are `New`, at `reentry_depth` 0, 1 and 64. The same host drains
/// its queue once more after `load_requested_modules` returned: those finishes have no walk
/// below, so the finish of `./x.js` asks for `./z.js` before it returns, the host finishes it in
/// turn, and the graph is fulfilled with `./z.js` called last.
#[test]
fn a_host_that_drains_its_requests_in_a_hook_sees_their_loads_when_the_hook_returns() {
    let plan = [("./b.js", vec!["*"])];
    let sources = [
        ("./a.js", "import './x.js';"),
        ("./x.js", "import './z.js';"),
        ("./z.js", ""),
        ("./b.js", "import './y.js';"),
        ("./y.js", ""),
    ];
    let mut runs = Vec::new();
    for reentry_depth in [0_u32, 1, 64] {
        let (mut agent, realm) = plan_agent(reentry_depth, &plan, &sources);
        let root = module(&mut agent, &realm, "import './a.js'; import './b.js';");
        let graph = load(&mut agent, &root, None);
        let mut seen = vec![
            format!("calls {:?}", calls(&mut agent)),
            format!(
                "{} {:?}",
                promise(&mut agent, &realm, &graph),
                status(&agent, &root)
            ),
        ];
        loop {
            let mut kept = loads(&mut agent);
            if kept.is_empty() {
                break;
            }
            let request = kept.remove(0);
            loader(&mut agent).loads = kept;
            let name = String::from_utf16(request.specifier()).unwrap();
            let (_, source) = sources.iter().find(|(file, _)| *file == name).unwrap();
            let loaded = module(&mut agent, &realm, source);
            finish(&mut agent, request, &loaded);
        }
        seen.push(format!("calls {:?}", calls(&mut agent)));
        seen.push(format!(
            "{} {:?}",
            promise(&mut agent, &realm, &graph),
            status(&agent, &root)
        ));
        runs.push((reentry_depth, seen));
    }
    for (reentry_depth, seen) in &runs {
        assert_eq!(
            seen,
            &[
                r#"calls ["./a.js", "./b.js", "./x.js", "./y.js"]"#,
                "Pending New",
                r#"calls ["./z.js"]"#,
                "Fulfilled(Undefined) Unlinked",
            ],
            "reentry_depth {reentry_depth}"
        );
    }
}

/// `module/loading.rs`, "Walks do not nest": graphs the order test does not hold, each the
/// same at `reentry_depth` 0, 1 and 64. (a) One hook call finishes requests of two graphs: the
/// first graph's `./a.js`, kept across the two `load_requested_modules` calls, then its own.
/// (b) A hook call finishes a request of a module deeper than its own (`./a1.js` of `./a.js`),
/// then its own request last. (c) A finish with a thrown value between two finishes with
/// modules.
#[test]
fn finishes_of_two_graphs_of_a_deeper_module_and_a_throw_keep_one_order_at_every_depth() {
    let two_graphs = (
        vec![
            ("./b.js", vec!["./a.js", "./b.js"]),
            ("./a1.js", vec!["./a1.js"]),
            ("./b1.js", vec!["./b1.js"]),
            ("./c.js", vec!["./c.js"]),
        ],
        vec![
            ("./a.js", "import './a1.js';"),
            ("./a1.js", ""),
            ("./b.js", "import './b1.js';"),
            ("./b1.js", ""),
            ("./c.js", ""),
        ],
        vec!["import './a.js';", "import './b.js'; import './c.js';"],
        vec![
            r#"calls ["./a.js"]"#,
            r#"calls ["./b.js", "./a1.js", "./b1.js", "./c.js"]"#,
            "Fulfilled(Undefined) Unlinked",
            "Fulfilled(Undefined) Unlinked",
        ],
    );
    let deeper = (
        vec![
            ("./a.js", vec!["./a.js"]),
            ("./c.js", vec!["./a1.js", "./c.js"]),
            ("./a2.js", vec!["./a2.js"]),
            ("./c1.js", vec!["./c1.js"]),
        ],
        vec![
            ("./a.js", "import './a1.js';"),
            ("./a1.js", "import './a2.js';"),
            ("./a2.js", ""),
            ("./c.js", "import './c1.js';"),
            ("./c1.js", ""),
        ],
        vec!["import './a.js'; import './c.js';"],
        vec![
            r#"calls ["./a.js", "./a1.js", "./c.js", "./a2.js", "./c1.js"]"#,
            "Fulfilled(Undefined) Unlinked",
        ],
    );
    let thrown_between = (
        vec![
            ("./c.js", vec!["./a.js", "!./b.js", "./c.js"]),
            ("./a1.js", vec!["./a1.js"]),
            ("./b1.js", vec!["./b1.js"]),
            ("./c1.js", vec!["./c1.js"]),
        ],
        vec![
            ("./a.js", "import './a1.js';"),
            ("./a1.js", ""),
            ("./b.js", "import './b1.js';"),
            ("./b1.js", ""),
            ("./c.js", "import './c1.js';"),
            ("./c1.js", ""),
        ],
        vec!["import './a.js'; import './b.js'; import './c.js';"],
        vec![
            r#"calls ["./a.js", "./b.js", "./c.js", "./a1.js"]"#,
            "Rejected(Number(7.0)) New",
        ],
    );
    for (name, (plan, sources, roots, expected)) in [
        ("two graphs", two_graphs),
        ("a deeper request", deeper),
        ("a throw between", thrown_between),
    ] {
        for reentry_depth in [64, 1, 0] {
            let seen = run_plan(reentry_depth, &plan, &sources, &roots);
            assert_eq!(seen, expected, "{name}, reentry_depth {reentry_depth}");
        }
    }
}

/// A rejection tracker that notes each of its calls.
fn note_tracker(cx: &mut HookCx<'_, Scripted>, _promise: ObjectRef, operation: RejectionOperation) {
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("tracker {operation:?}"));
}

const NOTE_TRACKER: Hooks = Hooks {
    host_load_imported_module,
    host_promise_rejection_tracker: note_tracker,
    ..Hooks::PROVIDED
};

/// `module/loading.rs`, "The promise" (correction 1, ruling 1). The graph's promise is a
/// promise of the module's realm, which `load_requested_modules` enters (LoadRequestedModules,
/// step 1, `%Promise%` of the current realm): in a second realm its prototype is that realm's
/// `Promise.prototype` and it is `instanceof Promise` there and not in the first realm; `then`
/// from a script before the end and after it runs its reaction; the rejection of an unhandled
/// graph promise calls the tracker with `Reject` once, and a reaction added later with
/// `Handle`.
#[test]
fn the_graph_promise_is_a_promise_of_the_module_realm() {
    let (mut agent, realm) = agent_with_hooks(NOTE_TRACKER, limits());
    define_note(&mut agent, &realm);
    let other = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(other) => other,
        answer => panic!("create_realm answered {answer:?}"),
    };
    define_note(&mut agent, &other);
    let fulfilled = module(&mut agent, &other, "import './a.js';");
    let rejected = module(&mut agent, &other, "import './b.js';");
    let one = load(&mut agent, &fulfilled, None);
    let two = load(&mut agent, &rejected, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    set_global(&mut agent, &other, "one", &one);
    set_global(&mut agent, &realm, "two", &two);
    run(
        &mut agent,
        &other,
        "note(String(Object.getPrototypeOf(one) === Promise.prototype));\
         note(String(one instanceof Promise));\
         one.then((v) => note('fulfilled ' + v));",
    );
    run(&mut agent, &realm, "note(String(two instanceof Promise));");
    let module_a = module(&mut agent, &other, "");
    finish(&mut agent, a, &module_a);
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(Outcome::Normal(_))
    ));
    let thrown = number(&mut agent, &other, 61.0);
    let finished = agent.finish_loading_imported_module(b, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    set_global(&mut agent, &other, "two", &two);
    run(
        &mut agent,
        &other,
        "two.then(null, (e) => note('caught ' + e)); one.then(() => note('after'));",
    );
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(Outcome::Normal(_))
    ));
    assert_eq!(
        loader(&mut agent).notes,
        [
            "true",
            "true",
            "false",
            "fulfilled undefined",
            "tracker Reject",
            "tracker Handle",
            "caught 61",
            "after"
        ]
    );
}

/// HOST-58 for a request of a module below the first. The first module imports `./a.js`,
/// finished inside the hook; `./a.js` imports `./x.js`, then `./j.json` with an attribute the
/// host does not support, then `./y.js`. The draft's loop over the requests of `./a.js` asks
/// for `./x.js`, rejects at the second request and returns: the hook calls are `./a.js` and
/// `./x.js`, the promise is rejected with a `SyntaxError`, and every module stays `New`.
#[test]
fn an_unsupported_attribute_below_the_first_module_rejects_after_the_requests_before_it() {
    let (mut agent, realm) = agent();
    loader(&mut agent).inside = true;
    loader(&mut agent).sources = vec![
        (
            "./a.js".to_string(),
            "import './x.js'; import './j.json' with { type: 'json' }; import './y.js';"
                .to_string(),
        ),
        ("./x.js".to_string(), String::new()),
        ("./y.js".to_string(), String::new()),
    ];
    let root = module(&mut agent, &realm, "import './a.js';");
    let graph = load(&mut agent, &root, None);
    assert_eq!(calls(&mut agent), ["./a.js", "./x.js"]);
    assert_eq!(promise(&mut agent, &realm, &graph), "Rejected(SyntaxError)");
    assert_eq!(status(&agent, &root), ModuleStatus::New);
}

/// A request whose agent was dropped. Dropped after its agent it panics nowhere; given to
/// another agent it is handed back with `ForeignHandle`.
#[test]
fn a_request_outlives_its_agent() {
    let (mut gone, gone_realm) = agent();
    let root = module(&mut gone, &gone_realm, "import './a.js'; import './b.js';");
    let graph = load(&mut gone, &root, None);
    let [a, b] = <[LoadRequest; 2]>::try_from(loads(&mut gone)).unwrap();
    drop(gone);
    drop(b);
    drop((root, graph, gone_realm));
    let (mut other, realm) = agent();
    let module_x = module(&mut other, &realm, "");
    match other.finish_loading_imported_module(a, Ok(&module_x)) {
        Err(FinishError {
            error: FinishErrorKind::ForeignHandle,
            request,
        }) => drop(request),
        answer => panic!("{answer:?}"),
    }
    assert_eq!(other.state(), AgentState::Alive);
}

/// A rejection tracker that finishes the request the host keeps, with a module it parses
/// there.
fn finish_in_the_tracker(
    cx: &mut HookCx<'_, Scripted>,
    _promise: ObjectRef,
    operation: RejectionOperation,
) {
    let state = cx.host_mut().state_mut::<Loader>();
    if operation != RejectionOperation::Reject || state.loads.is_empty() {
        return;
    }
    let request = state.loads.remove(0);
    let realm = state.realm.unwrap();
    let module = match cx.parse_module(realm, Source::Utf8(""), None).unwrap() {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let answer = cx.finish_loading_imported_module(request, Ok(module));
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("tracker finish {answer:?}"));
}

const FINISH_IN_THE_TRACKER: Hooks = Hooks {
    host_load_imported_module,
    host_promise_rejection_tracker: finish_in_the_tracker,
    ..Hooks::PROVIDED
};

/// A host microtask that finishes the request the host keeps, with a module it parses there.
fn finish_in_a_job(cx: &mut Cx<'_, Scripted>) {
    let state = cx.host_mut().state_mut::<Loader>();
    let request = state.loads.remove(0);
    let realm = state.realm.unwrap();
    let module = match cx.parse_module(realm, Source::Utf8(""), None).unwrap() {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let answer = cx.finish_loading_imported_module(request, Ok(module));
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("job finish {answer:?}"));
}

/// Decision 5 (`parse_module` and a finish are on `HookCx` and `Cx`) and "Walks do not nest": a
/// finish made inside the rejection tracker that the rejection of another graph calls, with no
/// walk below, and one made inside a host microtask, each with a module parsed there, load
/// their graphs before they return.
#[test]
fn finishes_inside_another_hook_and_inside_a_job_load_their_graphs() {
    let (mut agent, realm) = agent_with_hooks(FINISH_IN_THE_TRACKER, limits());
    let failing = module(&mut agent, &realm, "import './f.js';");
    let first = load(&mut agent, &failing, None);
    let [f] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let tracked = module(&mut agent, &realm, "import './t.js';");
    let second = load(&mut agent, &tracked, None);
    let thrown = number(&mut agent, &realm, 5.0);
    let finished = agent.finish_loading_imported_module(f, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(promise(&mut agent, &realm, &first), "Rejected(Number(5.0))");
    assert_eq!(loader(&mut agent).notes, ["tracker finish Ok(Ok(()))"]);
    assert_eq!(promise(&mut agent, &realm, &second), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &tracked), ModuleStatus::Unlinked);

    let in_job = module(&mut agent, &realm, "import './j.js';");
    let third = load(&mut agent, &in_job, None);
    agent
        .queue_microtask(&realm, Box::new(finish_in_a_job))
        .unwrap();
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(Outcome::Normal(_))
    ));
    assert_eq!(
        loader(&mut agent).notes,
        ["tracker finish Ok(Ok(()))", "job finish Ok(Ok(()))"]
    );
    assert_eq!(promise(&mut agent, &realm, &third), "Fulfilled(Undefined)");
    assert_eq!(status(&agent, &in_job), ModuleStatus::Unlinked);
    assert_eq!(agent.state(), AgentState::Alive);
}

// ---------------------------------------------------------------------------------------------
// Linking and evaluation (`story:module-linking-and-evaluation`): `link` and `evaluate_module`,
// HOST-38, HOST-40, HOST-42 to HOST-44, HOST-74, HOST-75, HOST-97 and HOST-98, the walks of a
// long chain and of cycles, and the import slot read by slot and by name.
// ---------------------------------------------------------------------------------------------

/// The first module `source` of a graph whose other modules are the table `sources`, every load
/// finished inside the hook, with the first module under the specifier `./root.js`: loaded,
/// its promise fulfilled.
pub(crate) fn loaded(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    sources: &[(&str, &str)],
    source: &str,
) -> Module {
    let state = loader(agent);
    state.inside = true;
    state.parsed.clear();
    state.sources = sources
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    let root = module(agent, realm, source);
    let root_ref = agent
        .with_cx(realm, |cx| cx.module_ref(&root))
        .unwrap()
        .unwrap();
    loader(agent).root = Some(("./root.js".to_string(), root_ref));
    let graph = load(agent, &root, None);
    assert_eq!(promise(agent, realm, &graph), "Fulfilled(Undefined)");
    root
}

/// `link` of `module`, which must answer `Normal(())`.
pub(crate) fn link(agent: &mut Agent<Scripted>, module: &Module) {
    let linked = agent.link(module).unwrap();
    assert!(matches!(linked, Outcome::Normal(())), "{linked:?}");
}

/// `evaluate_module` of `module`, which must answer `Normal` with the promise.
pub(crate) fn evaluate(agent: &mut Agent<Scripted>, module: &Module) -> Root {
    match agent.evaluate_module(module).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("evaluate_module answered {other:?}"),
    }
}

/// The status of every module the hook parsed, by specifier.
fn parsed_statuses(agent: &mut Agent<Scripted>, realm: &Realm) -> Vec<(String, ModuleStatus)> {
    let parsed = loader(agent).parsed.clone();
    agent
        .with_cx(realm, |cx| {
            parsed
                .iter()
                .map(|(name, module)| (name.clone(), cx.module_status(*module).unwrap()))
                .collect()
        })
        .unwrap()
}

/// Make the host function `steps` the global `name` of `realm`.
pub(crate) fn define(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    name: &str,
    steps: swell::HostFn<Scripted>,
) {
    let function = agent
        .with_cx(realm, |cx| {
            let home = cx.realm_ref(realm).unwrap();
            let function = cx
                .new_host_function(home, name, 0, steps, false, None)
                .unwrap()
                .unwrap();
            cx.root(Value::Object(function)).unwrap()
        })
        .unwrap();
    set_global(agent, realm, name, &function);
}

/// The host function `inside`: it notes what `module_status` and then `evaluate_module` of the
/// first module of the graph answer through its `Cx`, while that module's body runs.
fn inside(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let (_, module) = cx.host_mut().state_mut::<Loader>().root.clone().unwrap();
    let status = cx.module_status(module);
    let evaluated = cx.evaluate_module(module);
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("{status:?} {evaluated:?}"));
    Ok(Value::Undefined)
}

/// HOST-38: `evaluate_module` of a linked graph whose body throws answers `Normal` with a promise
/// that reads `Rejected(1)`, never `Throw`; each module of the stack and of the cycle is
/// `Evaluated` and `module_evaluation_error` reads on each the value the promise was rejected
/// with, and `None` on a module evaluated before without an error; a second evaluation
/// answers the same rejection without running a body again.
#[test]
fn host_38_a_throwing_body_rejects_the_promise() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./c.js", "note('c');"),
            ("./a.js", "import './b.js'; note('a'); throw 1;"),
            ("./b.js", "import './a.js'; note('b');"),
        ],
        "import './c.js'; import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(Number(1.0))"
    );
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    let error = agent.module_evaluation_error(&root).unwrap().unwrap();
    assert_eq!(shown(&mut agent, &realm, &error), "Number(1.0)");
    for (name, expected) in [
        ("./a.js", Some("Number(1.0)")),
        ("./b.js", Some("Number(1.0)")),
        ("./c.js", None),
    ] {
        let module = parsed(&mut agent, name);
        let (found, error) = agent
            .with_cx(&realm, |cx| {
                (
                    cx.module_status(module).unwrap(),
                    cx.module_evaluation_error(module).unwrap(),
                )
            })
            .unwrap();
        assert_eq!(found, ModuleStatus::Evaluated, "{name}");
        let error = error.map(|error| shown(&mut agent, &realm, &error));
        assert_eq!(error.as_deref(), expected, "{name}");
    }
    let again = evaluate(&mut agent, &root);
    assert_eq!(promise(&mut agent, &realm, &again), "Rejected(Number(1.0))");
    assert!(same(&mut agent, &realm, &evaluated, &again));
    assert_eq!(loader(&mut agent).notes, ["c", "b", "a"]);
}

/// HOST-40: `link` of a module that imports a name its dependency does not export answers
/// `Throw` of a `SyntaxError`, and the module then reads `Unlinked`; a later `link` answers the
/// same.
#[test]
fn host_40_an_import_of_a_missing_export_throws_a_syntax_error_and_stays_unlinked() {
    let (mut agent, realm) = agent();
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "export let x = 1;")],
        "import { nope } from './a.js';",
    );
    for _ in 0..2 {
        match agent.link(&root).unwrap() {
            Outcome::Throw(error) => assert_eq!(shown(&mut agent, &realm, &error), "SyntaxError"),
            other => panic!("link answered {other:?}"),
        }
        assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    }
}

/// HOST-42: `link` of a module whose status is `New` (never loaded, or with a load the host
/// keeps) answers `Err(ModuleStatus { found: New })` and leaves it `New`.
#[test]
fn host_42_link_of_a_new_module_answers_module_status() {
    let (mut agent, realm) = agent();
    let lone = module(&mut agent, &realm, "export let x = 1;");
    let waiting = module(&mut agent, &realm, "import './a.js';");
    let _graph = load(&mut agent, &waiting, None);
    for module in [&lone, &waiting] {
        assert_eq!(
            agent.link(module).map(|_| ()),
            Err(HostError::ModuleStatus {
                found: ModuleStatus::New
            })
        );
        assert_eq!(status(&agent, module), ModuleStatus::New);
    }
}

/// HOST-43: `evaluate_module` of a `New` and of an `Unlinked` module answers
/// `Err(ModuleStatus { found })` with that status, and no module code runs.
#[test]
fn host_43_evaluate_of_a_new_or_unlinked_module_answers_module_status() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let fresh = module(&mut agent, &realm, "note('new');");
    assert_eq!(
        agent.evaluate_module(&fresh).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::New
        })
    );
    let unlinked = loaded(&mut agent, &realm, &[], "note('unlinked');");
    assert_eq!(
        agent.evaluate_module(&unlinked).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::Unlinked
        })
    );
    assert!(loader(&mut agent).notes.is_empty());
}

/// HOST-44: a host function the body calls during `evaluate_module`, which calls
/// `cx.evaluate_module`, is answered `Err(EvaluationInProgress)`, and the outer evaluation goes
/// on: the body's next statement runs and the promise is fulfilled.
#[test]
fn host_44_evaluate_inside_an_evaluation_answers_evaluation_in_progress() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "inside", inside);
    let root = loaded(&mut agent, &realm, &[], "inside(); note('after');");
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        loader(&mut agent).notes,
        ["Ok(Evaluating) Err(EvaluationInProgress)", "after"]
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
}

/// HOST-74: an evaluation the step budget ends leaves each module that was evaluating at
/// `Evaluating` with `module_terminated` true, and every other module as it was, the flag
/// false; `evaluate_module` of a marked module, or of a `Linked` module that imports it (linked
/// before the evaluation, or loaded and linked after it), then answers `Err(ModuleTerminated)`
/// and runs no code; `link` of the marked module answers `Err(ModuleStatus { found:
/// Evaluating })` and `link` of an importer `Normal`.
#[test]
fn host_74_a_terminated_evaluation_leaves_evaluating_and_module_terminated() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 2_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "note('a'); for (;;) {}"),
            ("./b.js", "note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
    );
    // A module that imports the first one, under `./root.js`, linked with it.
    let importer = module(&mut agent, &realm, "import './root.js'; note('importer');");
    let graph = load(&mut agent, &importer, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &importer);
    let ended = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::StepBudget)),
        "{ended:?}"
    );
    let read = |agent: &mut Agent<Scripted>, module: &Module| {
        (
            status(agent, module),
            agent.module_terminated(module).unwrap(),
        )
    };
    assert_eq!(read(&mut agent, &root), (ModuleStatus::Evaluating, true));
    assert_eq!(read(&mut agent, &importer), (ModuleStatus::Linked, false));
    for (name, expected) in [
        ("./a.js", (ModuleStatus::Evaluating, true)),
        ("./b.js", (ModuleStatus::Linked, false)),
    ] {
        let module = parsed(&mut agent, name);
        let found = agent
            .with_cx(&realm, |cx| {
                (
                    cx.module_status(module).unwrap(),
                    cx.module_terminated(module).unwrap(),
                )
            })
            .unwrap();
        assert_eq!(found, expected, "{name}");
    }
    for module in [&root, &importer] {
        assert_eq!(
            agent.evaluate_module(module).map(|_| ()),
            Err(HostError::ModuleTerminated)
        );
    }
    assert_eq!(
        agent.link(&root).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::Evaluating
        })
    );
    assert!(matches!(agent.link(&importer), Ok(Outcome::Normal(()))));
    // A module that imports the first one, loaded after the evaluation ended.
    let late = module(&mut agent, &realm, "import './root.js'; note('late');");
    let graph = load(&mut agent, &late, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert!(matches!(agent.link(&late), Ok(Outcome::Normal(()))));
    assert_eq!(read(&mut agent, &late), (ModuleStatus::Linked, false));
    assert_eq!(
        agent.evaluate_module(&late).map(|_| ()),
        Err(HostError::ModuleTerminated)
    );
    assert_eq!(loader(&mut agent).notes, ["a"]);
}

/// HOST-75: a `link` that a budget ends leaves every module of the graph `Unlinked`, at every
/// step budget that loads the graph and does not link it, and at a memory budget too small for
/// it; with a budget large enough the same module links and every module is `Linked`.
#[test]
fn host_75_a_terminated_link_leaves_unlinked_and_a_larger_budget_links() {
    let sources = [
        (
            "./a.js",
            "import { r } from './root.js'; import { b, c } from './b.js'; export let a = 2;",
        ),
        ("./b.js", "export let b = 3, c = 4;"),
    ];
    let root_source = "import { a, a as a2, a as a3 } from './a.js'; export let r = 1;";
    let (mut ended, mut linked) = (0, 0);
    for steps in 1..=400 {
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: steps,
            ..limits()
        });
        let state = loader(&mut agent);
        state.inside = true;
        state.sources = sources
            .iter()
            .map(|(name, source)| (name.to_string(), source.to_string()))
            .collect();
        let root = module(&mut agent, &realm, root_source);
        let root_ref = agent
            .with_cx(&realm, |cx| cx.module_ref(&root))
            .unwrap()
            .unwrap();
        loader(&mut agent).root = Some(("./root.js".to_string(), root_ref));
        let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
            continue;
        };
        if promise(&mut agent, &realm, &graph) != "Fulfilled(Undefined)" {
            continue;
        }
        let answer = agent.link(&root).unwrap();
        let mut statuses = parsed_statuses(&mut agent, &realm);
        statuses.push(("./root.js".to_string(), status(&agent, &root)));
        match answer {
            Outcome::Terminated(Termination::StepBudget) => {
                ended += 1;
                assert!(
                    statuses.iter().all(|(_, s)| *s == ModuleStatus::Unlinked),
                    "{steps} steps: {statuses:?}"
                );
            }
            Outcome::Normal(()) => {
                linked += 1;
                assert!(
                    statuses.iter().all(|(_, s)| *s == ModuleStatus::Linked),
                    "{steps} steps: {statuses:?}"
                );
                break;
            }
            other => panic!("{steps} steps: link answered {other:?}"),
        }
    }
    assert!(ended > 0 && linked == 1, "ended {ended}, linked {linked}");

    let (mut agent, realm) = agent();
    let root = loaded(&mut agent, &realm, &sources, root_source);
    let eaten = leave_room(&mut agent, &realm, 0);
    let answer = agent.link(&root).unwrap();
    assert!(
        matches!(answer, Outcome::Terminated(Termination::MemoryBudget)),
        "{answer:?}"
    );
    drop(eaten);
    let mut statuses = parsed_statuses(&mut agent, &realm);
    statuses.push(("./root.js".to_string(), status(&agent, &root)));
    assert!(
        statuses.iter().all(|(_, s)| *s == ModuleStatus::Unlinked),
        "{statuses:?}"
    );
    link(&mut agent, &root);
    let mut statuses = parsed_statuses(&mut agent, &realm);
    statuses.push(("./root.js".to_string(), status(&agent, &root)));
    assert!(
        statuses.iter().all(|(_, s)| *s == ModuleStatus::Linked),
        "{statuses:?}"
    );
}

/// HOST-97: `module_status` of each module of a graph of three reads `New` after
/// `parse_module`, `Unlinked` after the last load, `Linked` after `link` and `Evaluated` after
/// `evaluate_module`.
#[test]
fn host_97_status_through_parse_load_link_and_evaluate() {
    let (mut agent, realm) = agent();
    let fresh = module(&mut agent, &realm, "import './a.js';");
    assert_eq!(status(&agent, &fresh), ModuleStatus::New);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "import { b } from './b.js'; export let a = b;"),
            ("./b.js", "export let b = 1;"),
        ],
        "import { a } from './a.js';",
    );
    let all = |agent: &mut Agent<Scripted>, root: &Module, expected: ModuleStatus| {
        let statuses = parsed_statuses(agent, &realm);
        assert_eq!(statuses.len(), 2);
        assert!(statuses.iter().all(|(_, s)| *s == expected), "{statuses:?}");
        assert_eq!(status(agent, root), expected);
    };
    all(&mut agent, &root, ModuleStatus::Unlinked);
    link(&mut agent, &root);
    all(&mut agent, &root, ModuleStatus::Linked);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    all(&mut agent, &root, ModuleStatus::Evaluated);
}

/// HOST-98: `cx.module_status` of a module, read by a host function its own body calls during
/// `evaluate_module`, answers `Evaluating`.
#[test]
fn host_98_a_host_function_in_the_body_reads_evaluating() {
    let (mut agent, realm) = agent();
    define(&mut agent, &realm, "inside", inside);
    let root = loaded(&mut agent, &realm, &[], "inside();");
    link(&mut agent, &root);
    let _evaluated = evaluate(&mut agent, &root);
    let notes = &loader(&mut agent).notes;
    assert_eq!(notes.len(), 1);
    assert!(notes[0].starts_with("Ok(Evaluating)"), "{notes:?}");
}

/// `#sec-InnerModuleLinking` and `#sec-innermoduleevaluation`: a cycle of three modules
/// (`./root.js` imports `./a.js`, which imports `./b.js`, which imports `./root.js`) links in
/// one strongly connected component and runs each body once, the deepest first; `./b.js` calls
/// a function `./root.js` declares, which InitializeEnvironment made before any body ran. A
/// second evaluation runs nothing.
#[test]
fn a_cycle_of_three_modules_links_and_evaluates_once() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./a.js",
                "import { b } from './b.js'; export let a = 'A'; note('a ' + b);",
            ),
            (
                "./b.js",
                "import { r } from './root.js'; export let b = 'B'; note('b ' + r());",
            ),
        ],
        "import { a } from './a.js'; export function r() { return 'r'; } note('root ' + a);",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["b r", "a B", "root A"]);
    let again = evaluate(&mut agent, &root);
    assert_eq!(promise(&mut agent, &realm, &again), "Fulfilled(Undefined)");
    assert_eq!(loader(&mut agent).notes.len(), 3);
    let statuses = parsed_statuses(&mut agent, &realm);
    assert!(
        statuses.iter().all(|(_, s)| *s == ModuleStatus::Evaluated),
        "{statuses:?}"
    );
}

/// `#sec-module-environment-records-getbindingvalue-n-s`: in a cycle, `./a.js` runs first and
/// reads the `let` binding `x` of `./root.js` before its declaration ran: a `ReferenceError`
/// that rejects the promise, and both modules are `Evaluated`.
#[test]
fn an_import_read_before_its_initialization_throws_a_reference_error() {
    let (mut agent, realm) = agent();
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "import { x } from './root.js'; x;")],
        "import './a.js'; export let x = 1;",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(ReferenceError)"
    );
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    assert_eq!(
        parsed_statuses(&mut agent, &realm),
        [("./a.js".to_string(), ModuleStatus::Evaluated)]
    );
}

/// The table of sources of a chain of `count` modules after the first, each importing eight
/// names of the next, the last exporting the one name.
fn import_chain(count: usize) -> Vec<(String, String)> {
    (1..=count)
        .map(|i| {
            let source = if i == count {
                "export let v = 1;".to_string()
            } else {
                format!(
                    "import {{ v as a, v as b, v as c, v as d, v as e, v as f, v as g, v as h }} \
                     from './m{}.js'; export let v = 1;",
                    i + 1
                )
            };
            (format!("./m{i}.js"), source)
        })
        .collect()
}

/// Link a chain of 500 modules (the first and the 499 of [`import_chain`]) with `limits`, on a
/// thread whose stack is what the limits promise: the answer of `link`, `None` when the graph
/// did not load.
fn link_chain(limits: Limits) -> Option<String> {
    stack_thread(limits.min_stack_bytes())
        .spawn(move || {
            let (mut agent, realm) = agent_with(limits);
            loader(&mut agent).inside = true;
            loader(&mut agent).sources = import_chain(499);
            let root = module(&mut agent, &realm, "import { v } from './m1.js';");
            let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
                return None;
            };
            if promise(&mut agent, &realm, &graph) != "Fulfilled(Undefined)" {
                return None;
            }
            Some(format!("{:?}", agent.link(&root).unwrap()))
        })
        .unwrap()
        .join()
        .unwrap()
}

/// `engine.md`, decision 3, "Modules", items 1 and 2: the walk of `link` over a chain of 500
/// modules runs on a work stack, not the Rust stack: it links on a thread of the stack its
/// limits promise; with 3,000 steps per entry the chain loads (three steps a module) and its
/// link (a visit, a request and eight resolutions a module) ends in `Terminated(StepBudget)`.
#[test]
fn a_long_chain_of_modules_ends_link_in_step_budget() {
    assert_eq!(link_chain(limits()).as_deref(), Some("Normal(())"));
    assert_eq!(
        link_chain(Limits {
            steps_per_entry: 3_000,
            ..limits()
        })
        .as_deref(),
        Some("Terminated(StepBudget)")
    );
}

/// `#sec-resolveexport`: a name that a cycle of star exports (`./a.js` and `./b.js` each
/// `export *` from the other) does not export resolves to `null`, so its import throws a
/// `SyntaxError` at `link`; a name one of them declares resolves through the cycle.
#[test]
fn a_star_export_cycle_resolves_to_null() {
    let sources = [
        ("./a.js", "export * from './b.js';"),
        ("./b.js", "export * from './a.js'; export let z = 3;"),
    ];
    let (mut first, realm) = agent();
    let missing = loaded(
        &mut first,
        &realm,
        &sources,
        "import { missing } from './a.js';",
    );
    match first.link(&missing).unwrap() {
        Outcome::Throw(error) => assert_eq!(shown(&mut first, &realm, &error), "SyntaxError"),
        other => panic!("link answered {other:?}"),
    }
    assert_eq!(status(&first, &missing), ModuleStatus::Unlinked);

    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let found = loaded(
        &mut agent,
        &realm,
        &sources,
        "import { z } from './a.js'; note(String(z));",
    );
    link(&mut agent, &found);
    let evaluated = evaluate(&mut agent, &found);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["3"]);
}

/// The module documentation's reason for the import slot: `eval("x")` in the body and in a
/// function of the module looks `x` up by name and reads the binding of `./a.js` as it is at
/// the time of the read, after `./a.js` changed it.
#[test]
fn a_direct_eval_in_module_code_reads_an_import() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[(
            "./a.js",
            "export let x = 1; export function bump() { x = x + 1; }",
        )],
        "import { x, bump } from './a.js'; \
         function read() { return eval('x'); } \
         bump(); note(String(eval('x'))); bump(); note(String(read())); \
         try { eval('x = 0'); } catch (e) { note(e.constructor.name); }",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["2", "3", "TypeError"]);
}

/// `#sec-moduleevaluation`, steps 4 to 6: two `evaluate_module` calls of one evaluated module
/// answer roots of one promise, the [[TopLevelCapability]] of its cycle root.
#[test]
fn a_second_evaluate_answers_the_same_promise() {
    let (mut agent, realm) = agent();
    let root = loaded(&mut agent, &realm, &[], "export let x = 1;");
    link(&mut agent, &root);
    let first = evaluate(&mut agent, &root);
    let second = evaluate(&mut agent, &root);
    let same = agent
        .with_cx(&realm, |cx| {
            let (first, second) = (cx.get(&first).unwrap(), cx.get(&second).unwrap());
            matches!(first, Value::Object(_)) && first == second
        })
        .unwrap();
    assert!(same, "the two roots hold one promise");
}

/// The module body's frame and the functions InitializeEnvironment makes carry the module as
/// their ScriptOrModule component: a function the module exports and puts on the global object,
/// called by a script after `evaluate_module` returned and after a collection, runs its code
/// and reads its import through to the value `./a.js` set since.
#[test]
fn a_closure_made_in_module_code_runs_after_the_evaluation_ended() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[(
            "./a.js",
            "export let x = 1; globalThis.bump = function () { x = 10; };",
        )],
        "import { x } from './a.js'; export function read() { return x; } \
         globalThis.read = read;",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    drop(evaluated);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    run(
        &mut agent,
        &realm,
        "note(String(read())); bump(); note(String(read()));",
    );
    assert_eq!(loader(&mut agent).notes, ["1", "10"]);
}

// ---------------------------------------------------------------------------------------------
// More cases of `story:module-linking-and-evaluation`, first written by its adversary: the
// draft's linking and evaluation walks, ResolveExport, the import binding and the budgets of
// both entries.
// ---------------------------------------------------------------------------------------------

/// The handle of the module the hook parsed for `specifier`.
pub(crate) fn parsed(agent: &mut Agent<Scripted>, specifier: &str) -> ModuleRef {
    loader(agent)
        .parsed
        .iter()
        .find(|(name, _)| name == specifier)
        .map(|(_, module)| *module)
        .unwrap()
}

/// `cx.evaluate_module` of `module` in an entry of its own: the promise, rooted, or what the
/// call answered.
fn evaluate_ref(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    module: ModuleRef,
) -> Result<Root, String> {
    agent
        .with_cx(realm, |cx| match cx.evaluate_module(module) {
            Ok(Ok(value)) => Ok(cx.root(value).unwrap()),
            other => Err(format!("{other:?}")),
        })
        .unwrap()
}

/// Whether the roots `a` and `b` hold one object.
pub(crate) fn same(agent: &mut Agent<Scripted>, realm: &Realm, a: &Root, b: &Root) -> bool {
    agent
        .with_cx(realm, |cx| {
            let (a, b) = (cx.get(a).unwrap(), cx.get(b).unwrap());
            matches!(a, Value::Object(_)) && a == b
        })
        .unwrap()
}

/// Load, link and evaluate the graph of `source` with the modules `sources`: `link <error>
/// <status of the first module>` when `link` throws, or the evaluation's promise and the notes.
fn outcome(sources: &[(&str, &str)], source: &str) -> String {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(&mut agent, &realm, sources, source);
    match agent.link(&root).unwrap() {
        Outcome::Normal(()) => {}
        Outcome::Throw(error) => {
            let shown = shown(&mut agent, &realm, &error);
            return format!("link {shown} {:?}", status(&agent, &root));
        }
        other => panic!("{source}: link answered {other:?}"),
    }
    let evaluated = evaluate(&mut agent, &root);
    let settled = promise(&mut agent, &realm, &evaluated);
    format!("{settled} {}", loader(&mut agent).notes.join(","))
}

/// The host function `ev(left)`: it spends the steps of the entry but `left`, then calls
/// `cx.evaluate_module` of the first module of the graph, on the steps of the running script,
/// and notes `ev ok` when that answered the promise.
pub(crate) fn evaluate_on_steps(
    cx: &mut Cx<'_, Scripted>,
    call: HostCall<'_>,
) -> Completion<Value> {
    let left = match call.args.first().copied() {
        Some(Value::Number(n)) => n as u64,
        _ => 0,
    };
    let (_, module) = cx.host_mut().state_mut::<Loader>().root.clone().unwrap();
    cx.charge_steps(SWEEP_STEPS - left)?;
    match cx.evaluate_module(module) {
        Ok(Ok(_)) => {
            cx.host_mut()
                .state_mut::<Loader>()
                .notes
                .push("ev ok".to_string());
            Ok(Value::Undefined)
        }
        Ok(Err(abrupt)) => Err(abrupt),
        Err(error) => panic!("evaluate_module answered {error:?}"),
    }
}

/// HOST-74 and `#sec-moduleevaluation`, steps 4 to 8: an evaluation the step budget ends at
/// any step, the first included, leaves a graph that a later `evaluate_module` refuses with
/// `ModuleTerminated` or evaluates, each body once, its promise fulfilled; never a module that
/// reads `Linked` and answers a promise that stays pending with no body run. The evaluation is
/// `cx.evaluate_module` in a host function a script calls, so that it runs on the script's
/// steps.
#[test]
fn an_evaluation_ended_at_any_step_leaves_no_pending_promise_behind() {
    for left in 0..200u64 {
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: SWEEP_STEPS,
            ..limits()
        });
        define_note(&mut agent, &realm);
        define(&mut agent, &realm, "ev", evaluate_on_steps);
        let root = loaded(
            &mut agent,
            &realm,
            &[("./a.js", "note('a');")],
            "import './a.js'; note('root');",
        );
        link(&mut agent, &root);
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("ev({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let _ = agent.evaluate_script(&script).unwrap();
        let context = format!("{left} steps left");
        if loader(&mut agent).notes.last().map(String::as_str) == Some("ev ok") {
            assert_eq!(
                loader(&mut agent).notes,
                ["a", "root", "ev ok"],
                "{context}"
            );
            return;
        }
        match agent.evaluate_module(&root) {
            Err(HostError::ModuleTerminated) => {
                assert_eq!(status(&agent, &root), ModuleStatus::Evaluating, "{context}");
            }
            Ok(Outcome::Normal(evaluated)) => {
                let settled = promise(&mut agent, &realm, &evaluated);
                let found = status(&agent, &root);
                assert_eq!(
                    settled, "Fulfilled(Undefined)",
                    "{context}: the module reads {found:?}"
                );
                assert_eq!(loader(&mut agent).notes, ["a", "root"], "{context}");
            }
            other => panic!("{context}: {other:?}"),
        }
    }
    panic!("no budget evaluated the graph");
}

/// The same through the memory budget and `Agent::evaluate_module`: every room from none up
/// to the one that evaluates leaves the module refused (`ModuleTerminated`) or evaluated once.
#[test]
fn an_evaluation_ended_by_the_memory_budget_leaves_no_pending_promise_behind() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(&mut agent, &realm, &[], "note('root');");
    link(&mut agent, &root);
    let mut room = 0u64;
    loop {
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.evaluate_module(&root);
        drop(eaten);
        match answer {
            Ok(Outcome::Normal(evaluated)) => {
                let settled = promise(&mut agent, &realm, &evaluated);
                let found = status(&agent, &root);
                assert_eq!(
                    settled, "Fulfilled(Undefined)",
                    "{room} bytes of room: the module reads {found:?}"
                );
                assert_eq!(loader(&mut agent).notes, ["root"], "{room} bytes of room");
                return;
            }
            Ok(Outcome::Terminated(Termination::MemoryBudget)) => {}
            Err(HostError::ModuleTerminated) => return,
            other => panic!("{room} bytes of room: {other:?}"),
        }
        room += 4;
        assert!(room < 1 << 16, "no room evaluated the module");
    }
}

/// The four modules below the first module of the sweeps of `evaluate_module`'s budgets
/// (`SWEEP_ROOT`): a cycle of two (`./a.js`, `./b.js`), a module below it (`./c.js`) and one
/// beside it (`./d.js`); the bodies of `./c.js` and `./d.js` spend steps in a loop, and that of
/// `./c.js` also allocates what `c_extra` says.
fn sweep_sources(c_extra: &str) -> Vec<(&'static str, String)> {
    vec![
        ("./a.js", "import './b.js'; note('a');".to_string()),
        (
            "./b.js",
            "import './a.js'; import './c.js'; note('b');".to_string(),
        ),
        (
            "./c.js",
            format!("let s = 0; for (let i = 0; i < 3; i++) s += i; {c_extra} note('c');"),
        ),
        (
            "./d.js",
            "let t = 0; for (let i = 0; i < 3; i++) t += i; note('d');".to_string(),
        ),
    ]
}

/// The first module of the sweep graph.
const SWEEP_ROOT: &str = "import './a.js'; import './d.js'; note('root');";

/// The order of the bodies of the sweep graph (`#sec-innermoduleevaluation`): `./c.js` below
/// the cycle, the cycle from its inner module, `./d.js`, the first module.
const SWEEP_NOTES: [&str; 5] = ["c", "b", "a", "d", "root"];

/// The sweep graph loaded in `agent`, its first module under `./root.js`; `None` when the
/// budget ends the load.
fn sweep_loaded(agent: &mut Agent<Scripted>, realm: &Realm, c_extra: &str) -> Option<Module> {
    let state = loader(agent);
    state.inside = true;
    state.parsed.clear();
    state.sources = sweep_sources(c_extra)
        .into_iter()
        .map(|(name, source)| (name.to_string(), source))
        .collect();
    let root = match agent
        .parse_module(realm, Source::Utf8(SWEEP_ROOT), None)
        .unwrap()
    {
        Parsed::Parsed(root) => root,
        _ => return None,
    };
    let parse = agent.last_entry_steps().unwrap();
    let root_ref = agent.with_cx(realm, |cx| cx.module_ref(&root)).ok()?.ok()?;
    loader(agent).root = Some(("./root.js".to_string(), root_ref));
    let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
        return None;
    };
    let load = agent.last_entry_steps().unwrap();
    loader(agent).sweep_entries = vec![parse, load];
    (promise(agent, realm, &graph) == "Fulfilled(Undefined)").then_some(root)
}

/// Each module of the sweep graph, `./a.js` to `./d.js` and then the first module, with its
/// status and `module_terminated`; each must read one of the three states an evaluation a
/// termination ended may leave (HOST-74, decision 10): `Linked` and not marked, `Evaluating`
/// and marked, or `Evaluated` and not marked.
fn sweep_states(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    root: &Module,
    context: &str,
) -> Vec<(String, ModuleRef, ModuleStatus)> {
    let root_ref = agent
        .with_cx(realm, |cx| cx.module_ref(root))
        .unwrap()
        .unwrap();
    let mut modules = loader(agent).parsed.clone();
    modules.sort_by(|x, y| x.0.cmp(&y.0));
    modules.push(("./root.js".to_string(), root_ref));
    let mut states = Vec::new();
    for (name, module) in modules {
        let (found, terminated) = agent
            .with_cx(realm, |cx| {
                (
                    cx.module_status(module).unwrap(),
                    cx.module_terminated(module).unwrap(),
                )
            })
            .unwrap();
        assert!(
            matches!(
                (found, terminated),
                (ModuleStatus::Linked, false)
                    | (ModuleStatus::Evaluating, true)
                    | (ModuleStatus::Evaluated, false)
            ),
            "{context}: {name} reads {found:?}, module_terminated {terminated}"
        );
        states.push((name, module, found));
    }
    states
}

/// After an evaluation of the sweep graph a termination ended, with the steps of a full entry:
/// a marked module answers `Err(ModuleTerminated)` to `evaluate_module` and
/// `Err(ModuleStatus { found: Evaluating })` to `link`; an evaluated one answers a promise
/// already fulfilled; a linked one is evaluated, or answers `Err(ModuleTerminated)` when its
/// graph reaches a marked module. When the first module was
/// left `Linked`, nothing was, and its evaluation runs every body in the draft's order; no body
/// ever runs twice.
fn sweep_after(agent: &mut Agent<Scripted>, realm: &Realm, root: &Module, context: &str) {
    let states = sweep_states(agent, realm, root, context);
    let ran = loader(agent).notes.clone();
    if status(agent, root) == ModuleStatus::Linked {
        assert!(ran.is_empty(), "{context}: {ran:?}");
        let evaluated = evaluate(agent, root);
        assert_eq!(
            promise(agent, realm, &evaluated),
            "Fulfilled(Undefined)",
            "{context}"
        );
        assert_eq!(loader(agent).notes, SWEEP_NOTES, "{context}");
        return;
    }
    for (name, module, found) in states {
        let evaluated = evaluate_ref(agent, realm, module);
        match found {
            ModuleStatus::Evaluating => {
                assert_eq!(
                    evaluated.map(|_| ()),
                    Err("Err(ModuleTerminated)".to_string()),
                    "{context}: {name}"
                );
                let linked = agent
                    .with_cx(realm, |cx| cx.link(module).map(|_| ()))
                    .unwrap();
                assert_eq!(
                    linked,
                    Err(HostError::ModuleStatus {
                        found: ModuleStatus::Evaluating
                    }),
                    "{context}: {name}"
                );
            }
            ModuleStatus::Evaluated => {
                let evaluated = evaluated.unwrap();
                assert_eq!(
                    promise(agent, realm, &evaluated),
                    "Fulfilled(Undefined)",
                    "{context}: {name}"
                );
            }
            _ => match evaluated {
                Ok(evaluated) => assert_eq!(
                    promise(agent, realm, &evaluated),
                    "Fulfilled(Undefined)",
                    "{context}: {name}"
                ),
                Err(answer) => assert_eq!(answer, "Err(ModuleTerminated)", "{context}: {name}"),
            },
        }
    }
    let notes = loader(agent).notes.clone();
    for note in SWEEP_NOTES {
        assert!(
            notes.iter().filter(|n| n.as_str() == note).count() <= 1,
            "{context}: {notes:?}"
        );
    }
}

/// `define_note` in an agent whose budget may end it: whether the global `note` was made.
fn note_defined(agent: &mut Agent<Scripted>, realm: &Realm) -> bool {
    let Ok(global) = agent.global_object(realm) else {
        return false;
    };
    agent
        .with_cx(realm, |cx| {
            let home = cx.realm_ref(realm).unwrap();
            let Ok(function) = cx
                .new_host_function(home, "note", 1, note, false, None)
                .unwrap()
            else {
                return false;
            };
            let Value::Object(global) = cx.get(&global).unwrap() else {
                return false;
            };
            let Ok(name) = cx.new_string("note") else {
                return false;
            };
            let key = PropertyKey::String(name);
            matches!(
                cx.set(global, key, Value::Object(function), true),
                Ok(Ok(true))
            )
        })
        .unwrap_or(false)
}

/// An agent with `steps` per entry that defined `note` and loaded and linked the sweep graph,
/// with its realm and first module; `None` when the budget ends one of those entries.
fn sweep_linked(steps: u64) -> Option<(Agent<Scripted>, Realm, Module)> {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: steps,
        ..limits()
    });
    if !note_defined(&mut agent, &realm) {
        return None;
    }
    let root = sweep_loaded(&mut agent, &realm, "")?;
    matches!(agent.link(&root).unwrap(), Outcome::Normal(())).then_some((agent, realm, root))
}

/// The step budgets of the sweeps of `evaluate_module` are taken this far apart: a budget
/// every few steps, so that each sweep holds about a dozen evaluations, each with its own
/// collections at every safe point in the mode `collect-every-safe-point`. The first steps
/// of an evaluation, one by one, are those of
/// `an_evaluation_ended_at_any_step_leaves_no_pending_promise_behind`.
///
/// A run at a stride of 1 was made on `db45a743` (the adversary's second pass): through
/// `Agent`, budgets 16 to 180, 164 of them terminated; through `Cx`, 0 to 197 steps left, 198
/// terminated; every one left the three states. It cost 0.87 s (`Agent`) and 0.23 s (`Cx`) of
/// wall time in the default mode; in the mode `collect-every-safe-point` the sweeps read 1.2
/// and 1.7 CPU seconds at 7, so at 1 they would pass the bound of 2 several times over. They
/// stay at 7, and the next change of `module/evaluate.rs` repeats the run at 1 by hand (set
/// this to 1, run both sweeps alone in the default mode, set it back).
pub(crate) const SWEEP_STRIDE: u64 = 7;

/// The least `steps_per_entry` with which an agent defines `note`, and parses, loads and links
/// the sweep graph: the most steps one of those entries spends, read with a large budget.
fn sweep_least_steps() -> u64 {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    assert!(note_defined(&mut agent, &realm));
    let note = agent.last_entry_steps().unwrap();
    let root = sweep_loaded(&mut agent, &realm, "").unwrap();
    link(&mut agent, &root);
    let linked = agent.last_entry_steps().unwrap();
    let entries = loader(&mut agent).sweep_entries.clone();
    entries.into_iter().fold(note.max(linked), u64::max)
}

/// HOST-74 and decision 10 through `Agent::evaluate_module`: an agent whose `steps_per_entry`
/// is the least that defines `note` and loads and links the sweep graph (`sweep_least_steps`,
/// one less does not), then every `SWEEP_STRIDE` more up to the count that evaluates it, ends
/// each evaluation short of that count in `Terminated(StepBudget)` with every module in one of
/// the three states (`sweep_states`), and a second call with the same budget answers
/// `Err(ModuleTerminated)` when the first module is marked, and otherwise ends as the first
/// did, the graph unchanged: never a promise left pending. The count that evaluates answers a
/// promise fulfilled with every body run once. The counts below the least are the steps of the
/// other entries; the next test reaches the first steps of the evaluation.
#[test]
fn an_evaluation_ended_at_each_step_budget_leaves_three_states_only() {
    let least = sweep_least_steps();
    assert!(sweep_linked(least - 1).is_none(), "{least}");
    let mut steps = least;
    let mut terminated = 0;
    loop {
        assert!(steps < 2_000, "no budget evaluated the graph");
        let context = format!("{steps} steps per entry");
        let (mut agent, realm, root) = sweep_linked(steps).unwrap();
        steps += SWEEP_STRIDE;
        match agent.evaluate_module(&root).unwrap() {
            Outcome::Normal(evaluated) => {
                assert_eq!(
                    promise(&mut agent, &realm, &evaluated),
                    "Fulfilled(Undefined)",
                    "{context}"
                );
                assert_eq!(loader(&mut agent).notes, SWEEP_NOTES, "{context}");
                break;
            }
            Outcome::Terminated(Termination::StepBudget) => terminated += 1,
            other => panic!("{context}: {other:?}"),
        }
        let before = sweep_states(&mut agent, &realm, &root, &context);
        let again = agent.evaluate_module(&root);
        if before.last().map(|state| state.2) == Some(ModuleStatus::Evaluating) {
            assert_eq!(
                again.map(|_| ()),
                Err(HostError::ModuleTerminated),
                "{context}"
            );
        } else {
            assert!(
                matches!(again, Ok(Outcome::Terminated(Termination::StepBudget))),
                "{context}: {again:?}"
            );
            let after = sweep_states(&mut agent, &realm, &root, &context);
            let statuses = |states: &[(String, ModuleRef, ModuleStatus)]| {
                states.iter().map(|state| state.2).collect::<Vec<_>>()
            };
            assert_eq!(statuses(&before), statuses(&after), "{context}");
        }
    }
    assert!(terminated > 5, "{terminated} budgets ended the evaluation");
}

/// The same through `cx.evaluate_module` from a script's host function, on the steps the script
/// left (`ev(left)`), from 0 steps left, every `SWEEP_STRIDE` steps, to the count that evaluates
/// the graph, on one agent that loads and links a new copy of the graph for each count: each
/// call a termination ends leaves the three states only, and the calls of `sweep_after` with
/// the steps of a full entry end as it says. After the first termination each evaluation
/// first walks its graph for a marked module (`module/evaluate.rs`, "Termination"), so the
/// counts reach that walk too.
#[test]
fn an_evaluation_through_cx_ended_at_each_step_leaves_three_states_only() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "ev", evaluate_on_steps);
    for left in (0..2_000u64).step_by(SWEEP_STRIDE as usize) {
        let context = format!("{left} steps left");
        loader(&mut agent).notes.clear();
        let root = sweep_loaded(&mut agent, &realm, "").unwrap();
        link(&mut agent, &root);
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("ev({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let answer = agent.evaluate_script(&script).unwrap();
        if loader(&mut agent).notes.last().map(String::as_str) == Some("ev ok") {
            let mut expected = SWEEP_NOTES.to_vec();
            expected.push("ev ok");
            assert_eq!(loader(&mut agent).notes, expected, "{context}");
            assert!(left > 20, "{context}");
            return;
        }
        assert!(
            matches!(answer, Outcome::Terminated(Termination::StepBudget)),
            "{context}: {answer:?}"
        );
        sweep_after(&mut agent, &realm, &root, &context);
    }
    panic!("no budget evaluated the graph");
}

/// Decision 10 for the memory budget, through `Agent::evaluate_module`, at its three points:
/// before the promise and before the first module is marked (every room from none, on one agent,
/// while each call ends with the first module still `Linked`, each such call leaving the graph
/// as it was), and inside a body (a String of 400 KB that `./c.js` makes with 128 KiB of room,
/// once the walk has marked the cycle). Each call a termination ends leaves the three states
/// only, and the calls of `sweep_after` with the room back end as it says.
#[test]
fn an_evaluation_ended_by_the_memory_budget_at_three_points_leaves_three_states_only() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = sweep_loaded(&mut agent, &realm, "").unwrap();
    link(&mut agent, &root);
    let mut room = 0u64;
    let mut early = 0;
    loop {
        let context = format!("{room} bytes of room");
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.evaluate_module(&root);
        drop(eaten);
        match answer {
            Ok(Outcome::Terminated(Termination::MemoryBudget)) => {}
            Ok(Outcome::Normal(evaluated)) => {
                assert_eq!(
                    promise(&mut agent, &realm, &evaluated),
                    "Fulfilled(Undefined)",
                    "{context}"
                );
                break;
            }
            other => panic!("{context}: {other:?}"),
        }
        if status(&agent, &root) != ModuleStatus::Linked {
            sweep_after(&mut agent, &realm, &root, &context);
            break;
        }
        sweep_states(&mut agent, &realm, &root, &context);
        assert!(loader(&mut agent).notes.is_empty(), "{context}");
        early += 1;
        room += 4;
        assert!(room < 1 << 16, "no room let the walk mark a module");
    }
    assert!(
        early > 2,
        "{early} rooms ended the call before a module was marked"
    );
    let (mut agent, realm) = agent_with(limits());
    define_note(&mut agent, &realm);
    let root = sweep_loaded(&mut agent, &realm, "let big = 'x'.repeat(200000);").unwrap();
    link(&mut agent, &root);
    let context = "a body over the room";
    let eaten = leave_room(&mut agent, &realm, 128 << 10);
    let answer = agent.evaluate_module(&root);
    drop(eaten);
    assert!(
        matches!(answer, Ok(Outcome::Terminated(Termination::MemoryBudget))),
        "{context}: {answer:?}"
    );
    let states: Vec<ModuleStatus> = sweep_states(&mut agent, &realm, &root, context)
        .into_iter()
        .map(|state| state.2)
        .collect();
    assert_eq!(
        states,
        [
            ModuleStatus::Evaluating,
            ModuleStatus::Evaluating,
            ModuleStatus::Evaluating,
            ModuleStatus::Linked,
            ModuleStatus::Evaluating,
        ],
        "{context}"
    );
    sweep_after(&mut agent, &realm, &root, context);
    assert_eq!(loader(&mut agent).notes, ["d"]);
}

/// The steps `Agent::evaluate_module` spends on a chain of `count` modules, each importing the
/// next, every body empty, as `last_entry_steps` reads them right after the call.
fn evaluation_steps(count: usize) -> u64 {
    let (mut agent, realm) = agent();
    let chain: Vec<(String, String)> = (1..count)
        .map(|i| {
            let source = if i + 1 < count {
                format!("import './m{}.js';", i + 1)
            } else {
                String::new()
            };
            (format!("./m{i}.js"), source)
        })
        .collect();
    let sources: Vec<(&str, &str)> = chain
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect();
    let first = if count > 1 { "import './m1.js';" } else { "" };
    let root = loaded(&mut agent, &realm, &sources, first);
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let steps = agent.last_entry_steps().unwrap();
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    steps
}

/// `module/evaluate.rs`, "Steps": InnerModuleEvaluation spends one step per module it visits
/// and one per request it reads, and ExecuteModule the steps of the body, of which an empty
/// body spends 3 (its frame's, `Undefined` and `Return`). Worked out from that text: a lone
/// module spends 4 (a visit, an empty body), and each module a chain adds 5 more (a visit, a
/// request read, an empty body), so a chain of two spends 5 more than a lone module and a chain
/// of four 15 more. Each charge, removed alone, changes both differences.
#[test]
fn evaluation_spends_the_steps_its_module_documentation_names() {
    let lone = evaluation_steps(1);
    let two = evaluation_steps(2);
    let four = evaluation_steps(4);
    assert_eq!(
        (two - lone, four - lone),
        (5, 15),
        "lone {lone}, two {two}, four {four}"
    );
}

/// `#sec-innermoduleevaluation`: the bodies run in the order of the draft's recursion, worked
/// out by hand from the clause: a diamond whose left side is a cycle, two cycles that share a
/// module, and a self-import beside a cycle back to the first module.
#[test]
fn bodies_run_in_the_order_of_the_drafts_recursion() {
    let diamond: &[(&str, &str)] = &[
        ("./a.js", "import './c.js'; note('a');"),
        ("./b.js", "import './c.js'; note('b');"),
        ("./c.js", "import './a.js'; note('c');"),
    ];
    let shared: &[(&str, &str)] = &[
        ("./x.js", "import './y.js'; note('x');"),
        ("./y.js", "import './x.js'; import './z.js'; note('y');"),
        ("./z.js", "import './y.js'; note('z');"),
    ];
    let selfish: &[(&str, &str)] = &[("./s.js", "import './s.js'; import './root.js'; note('s');")];
    let cases = [
        (
            diamond,
            "import './a.js'; import './b.js'; note('root');",
            "Fulfilled(Undefined) c,a,b,root",
        ),
        (
            shared,
            "import './x.js'; note('root');",
            "Fulfilled(Undefined) z,y,x,root",
        ),
        (
            selfish,
            "import './root.js'; import './s.js'; note('root');",
            "Fulfilled(Undefined) s,root",
        ),
    ];
    for (sources, source, expected) in cases {
        assert_eq!(outcome(sources, source), expected, "{source}");
    }
}

/// `#sec-moduleevaluation`, step 9, and `#sec-innermoduleevaluation`, step 2: a body of a cycle
/// that throws leaves each module of the stack `Evaluated` with the error; a later evaluation
/// of each answers a promise rejected with the same value, one promise per module, and so does
/// a module of another graph that imports them, which runs no body.
#[test]
fn a_throw_in_a_cycle_is_kept_by_each_module_of_the_stack() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "import './b.js'; note('a'); throw 7;"),
            ("./b.js", "import './a.js'; note('b');"),
        ],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(Number(7.0))"
    );
    assert_eq!(loader(&mut agent).notes, ["b", "a"]);
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    for specifier in ["./a.js", "./b.js"] {
        let module = parsed(&mut agent, specifier);
        let first = evaluate_ref(&mut agent, &realm, module).unwrap();
        let second = evaluate_ref(&mut agent, &realm, module).unwrap();
        assert_eq!(
            promise(&mut agent, &realm, &first),
            "Rejected(Number(7.0))",
            "{specifier}"
        );
        assert!(same(&mut agent, &realm, &first, &second), "{specifier}");
    }
    let root_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&root))
        .unwrap()
        .unwrap();
    let state = loader(&mut agent);
    state.parsed.clear();
    state.root = Some(("./root.js".to_string(), root_ref));
    let importer = module(&mut agent, &realm, "import './root.js'; note('importer');");
    let graph = load(&mut agent, &importer, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &importer);
    let again = evaluate(&mut agent, &importer);
    assert_eq!(promise(&mut agent, &realm, &again), "Rejected(Number(7.0))");
    assert_eq!(status(&agent, &importer), ModuleStatus::Evaluated);
    assert_eq!(loader(&mut agent).notes, ["b", "a"]);
}

/// `#sec-moduleevaluation`, steps 3 and 4: a module of a cycle answers its cycle root's
/// promise; a module below it that is its own cycle root answers a promise of its own, the
/// same one on a second call.
#[test]
fn a_module_of_a_cycle_answers_the_promise_of_its_cycle_root() {
    let (mut agent, realm) = agent();
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "import './root.js';"),
            ("./c.js", "export let c = 1;"),
        ],
        "import './a.js'; import './c.js';",
    );
    link(&mut agent, &root);
    let first = evaluate(&mut agent, &root);
    let a = parsed(&mut agent, "./a.js");
    let c = parsed(&mut agent, "./c.js");
    let of_a = evaluate_ref(&mut agent, &realm, a).unwrap();
    assert!(same(&mut agent, &realm, &first, &of_a));
    let of_c = evaluate_ref(&mut agent, &realm, c).unwrap();
    assert!(!same(&mut agent, &realm, &first, &of_c));
    assert_eq!(promise(&mut agent, &realm, &of_c), "Fulfilled(Undefined)");
    let of_c_again = evaluate_ref(&mut agent, &realm, c).unwrap();
    assert!(same(&mut agent, &realm, &of_c, &of_c_again));
}

/// `#sec-resolveexport`: two star exports of two bindings make a name ambiguous (a
/// `SyntaxError` for its import) and leave the other names; two paths to one binding are not
/// ambiguous; an indirect export cycle is a `SyntaxError` of InitializeEnvironment's step 1;
/// `default` does not pass a star export; the resolveSet holds (module, name) pairs, so a module
/// that forwards a name to another name of itself resolves; `export { x as default }` is the
/// default.
#[test]
fn resolve_export_answers_as_the_draft() {
    let two_stars: &[(&str, &str)] = &[
        ("./a.js", "export * from './b.js'; export * from './c.js';"),
        ("./b.js", "export let x = 1, y = 'y';"),
        ("./c.js", "export let x = 2;"),
    ];
    assert_eq!(
        outcome(two_stars, "import { x } from './a.js';"),
        "link SyntaxError Unlinked"
    );
    assert_eq!(
        outcome(two_stars, "import { y } from './a.js'; note(y);"),
        "Fulfilled(Undefined) y"
    );
    assert_eq!(
        outcome(
            &[
                ("./a.js", "export * from './b.js'; export * from './c.js';"),
                ("./b.js", "export let x = 1;"),
                ("./c.js", "export * from './b.js';"),
            ],
            "import { x } from './a.js'; note(String(x));",
        ),
        "Fulfilled(Undefined) 1"
    );
    assert_eq!(
        outcome(
            &[
                ("./a.js", "export { x } from './b.js';"),
                ("./b.js", "export { x } from './a.js';"),
            ],
            "import './a.js';",
        ),
        "link SyntaxError Unlinked"
    );
    assert_eq!(
        outcome(
            &[
                ("./a.js", "export * from './b.js';"),
                ("./b.js", "export default 1;"),
            ],
            "import d from './a.js';",
        ),
        "link SyntaxError Unlinked"
    );
    assert_eq!(
        outcome(
            &[(
                "./b.js",
                "let v = 3; export { v as y }; export { y as x } from './b.js';",
            )],
            "import { x } from './b.js'; note(String(x));",
        ),
        "Fulfilled(Undefined) 3"
    );
    assert_eq!(
        outcome(
            &[("./a.js", "let x = 4; export { x as default };")],
            "import d from './a.js'; note(String(d));",
        ),
        "Fulfilled(Undefined) 4"
    );
}

/// `#sec-createimportbinding`: an import reads its target binding as it is now, through two
/// indirect exports and a star export, for a `let`, a `var`, a `const`, a function, a class and
/// the default.
#[test]
fn imports_follow_their_targets_through_indirect_exports() {
    let sources: &[(&str, &str)] = &[
        (
            "./c.js",
            "export let v = 1; export var w = 1; export const k = { n: 1 }; \
             export function f() { return 'f' + v; } \
             export class K { static t() { return 'K' + v; } } \
             export default function () { return 'd' + v; } \
             export function set(n) { v = n; w = n; }",
        ),
        (
            "./b.js",
            "export { v as vv, w, k, f, K, default as d, set } from './c.js';",
        ),
        (
            "./a.js",
            "export { vv as z } from './b.js'; export * from './b.js';",
        ),
    ];
    assert_eq!(
        outcome(
            sources,
            "import { z, w, k, f, K, d, set } from './a.js'; \
             const show = () => [z, w, k.n, f(), K.t(), d()].join(' '); \
             note(show()); set(7); note(show());",
        ),
        "Fulfilled(Undefined) 1 1 1 f1 K1 d1,7 7 1 f7 K7 d7"
    );
}

/// `#sec-createimportbinding` (an immutable binding) and
/// `#sec-declarative-environment-records-setmutablebinding-n-v-s`, step 5: every form of a
/// write to an import is a `TypeError`, in a closure and at the top level, and the target keeps
/// its value; a logical assignment that does not assign throws nothing.
#[test]
fn every_write_to_an_import_is_a_type_error() {
    assert_eq!(
        outcome(
            &[("./a.js", "export let x = 1;")],
            "import { x } from './a.js'; const out = []; \
             const t = (f) => { try { f(); out.push('none'); } \
                                catch (e) { out.push(e.constructor.name); } }; \
             t(() => { x = 1; }); t(() => { x += 1; }); t(() => { x++; }); t(() => { --x; }); \
             t(() => { [x] = [1]; }); t(() => { ({ x } = { x: 1 }); }); \
             t(() => { for (x of [1]) {} }); t(() => { for (x in { p: 1 }) {} }); \
             t(() => { x &&= 2; }); t(() => { x ??= 2; }); t(() => { x ||= 2; }); \
             note(out.join(' ')); note(String(x)); \
             try { x = 5; } catch (e) { note('top ' + e.constructor.name); }",
        ),
        "Fulfilled(Undefined) TypeError TypeError TypeError TypeError TypeError TypeError \
         TypeError TypeError TypeError none none,1,top TypeError"
    );
}

/// The readers of an import slot from the places the story lists: a class's method, getter,
/// static field and private field initializer, a default parameter, an arrow function and a
/// nested function each read the import through to its current value.
#[test]
fn an_import_is_read_from_every_kind_of_function() {
    assert_eq!(
        outcome(
            &[(
                "./a.js",
                "export let x = 1; export function set(n) { x = n; }"
            )],
            "import { x, set } from './a.js'; \
             class C { #p = x; static s = x; m() { return x + this.#p; } get g() { return x; } } \
             function f(a = x) { return a; } const g = () => x; \
             function outer() { return function inner() { return x; }; } \
             set(5); note([new C().m(), C.s, new C().g, f(), g(), outer()()].join(','));",
        ),
        "Fulfilled(Undefined) 10,1,5,5,5,5"
    );
}

/// `#sec-source-text-module-record-execute-module` and `#sec-newmoduleenvironment`: `this` is
/// undefined at the top level of module code, in an arrow function there and in a direct
/// `eval` there.
#[test]
fn this_is_undefined_in_module_code() {
    assert_eq!(
        outcome(
            &[],
            "note(String(this)); note(String((() => this)())); note(String(eval('this')));",
        ),
        "Fulfilled(Undefined) undefined,undefined,undefined"
    );
}

/// `#sec-evaldeclarationinstantiation`, step 3 runs only for eval code that is not strict:
/// module code is strict, so a direct `eval('var x')` in it declares `x` in the eval's own
/// variable environment beside an import `x`, and the import is unchanged.
#[test]
fn a_strict_eval_var_beside_an_import_declares_its_own_binding() {
    assert_eq!(
        outcome(
            &[("./a.js", "export let x = 1;")],
            "import { x } from './a.js'; note(String(eval('var x = 5; x'))); note(String(x));",
        ),
        "Fulfilled(Undefined) 5,1"
    );
}

/// `#sec-moduleevaluation`, step 6 (`! NewPromiseCapability(%Promise%)`): a script that
/// replaced `Promise` and `Promise.prototype.then` changes neither the evaluation's promise nor
/// its settlement.
#[test]
fn a_patched_promise_does_not_change_the_evaluation_promise() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    run(
        &mut agent,
        &realm,
        "Promise.prototype.then = function () { throw new Error('then'); }; \
         Promise = function () { throw new Error('ctor'); };",
    );
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "throw 3;")],
        "import './a.js';",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(Number(3.0))"
    );
    let fine = loaded(&mut agent, &realm, &[], "note('fine');");
    link(&mut agent, &fine);
    let evaluated = evaluate(&mut agent, &fine);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["fine"]);
}

/// `#sec-innermoduleevaluation` with InitializeEnvironment's functions: a default export that
/// is a function declaration is made before any body runs, so a module of the cycle calls it
/// before the first module's body ran; a default expression and a default class are not, and
/// their read is a `ReferenceError`.
#[test]
fn a_default_export_read_from_a_cycle_before_its_body_ran() {
    assert_eq!(
        outcome(
            &[("./a.js", "import d from './root.js'; note(d());")],
            "import './a.js'; export default function () { return 'D'; }",
        ),
        "Fulfilled(Undefined) D"
    );
    for source in [
        "import './a.js'; export default 42;",
        "import './a.js'; export default class {}",
    ] {
        assert_eq!(
            outcome(
                &[(
                    "./a.js",
                    "import d from './root.js'; \
                     try { d; } catch (e) { note(e.constructor.name); }",
                )],
                source,
            ),
            "Fulfilled(Undefined) ReferenceError",
            "{source}"
        );
    }
}

/// The host function `lk(left)`: it spends the steps of the entry but `left`, then calls
/// `cx.link` of the first module of the graph on the steps of the running script, and notes
/// `lk ok` when that linked it.
fn link_on_steps(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let left = match call.args.first().copied() {
        Some(Value::Number(n)) => n as u64,
        _ => 0,
    };
    let (_, module) = cx.host_mut().state_mut::<Loader>().root.clone().unwrap();
    cx.charge_steps(SWEEP_STEPS - left)?;
    match cx.link(module) {
        Ok(Ok(())) => {
            cx.host_mut()
                .state_mut::<Loader>()
                .notes
                .push("lk ok".to_string());
            Ok(Value::Undefined)
        }
        Ok(Err(abrupt)) => Err(abrupt),
        Err(error) => panic!("link answered {error:?}"),
    }
}

/// HOST-75 at every step: `cx.link` of a graph of five modules with a cycle, on the steps of a
/// script with 0, 1, 2, ... steps left, ends with every module `Unlinked`, on one agent, until
/// the budget links it; the graph then evaluates through the import bindings the last `link`
/// made.
#[test]
fn a_link_ended_at_any_step_leaves_all_unlinked_and_links_later() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./a.js",
                "import { b } from './b.js'; export let a = 'a'; \
                 export function ab() { return a + b; }",
            ),
            (
                "./b.js",
                "import { ab } from './a.js'; import { c } from './c.js'; export let b = 'b'; \
                 export function bab() { return ab(); }",
            ),
            (
                "./c.js",
                "import { d } from './d.js'; export let c = 'c' + d;",
            ),
            ("./d.js", "export const d = 'd';"),
        ],
        "import { ab } from './a.js'; import { d } from './d.js'; import { bab } from './b.js'; \
         note(ab() + d + bab());",
    );
    define(&mut agent, &realm, "lk", link_on_steps);
    let mut left = 0u64;
    loop {
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("lk({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let answer = format!("{:?}", agent.evaluate_script(&script).unwrap());
        let mut statuses: Vec<ModuleStatus> = parsed_statuses(&mut agent, &realm)
            .into_iter()
            .map(|(_, found)| found)
            .collect();
        statuses.push(status(&agent, &root));
        assert_eq!(statuses.len(), 5);
        if loader(&mut agent).notes.last().map(String::as_str) == Some("lk ok") {
            assert!(
                statuses.iter().all(|s| *s == ModuleStatus::Linked),
                "{left}: {statuses:?}"
            );
            loader(&mut agent).notes.clear();
            break;
        }
        assert!(
            statuses.iter().all(|s| *s == ModuleStatus::Unlinked),
            "{left} steps left, {answer}: {statuses:?}"
        );
        left += 1;
        assert!(left < 2_000, "no budget linked the graph");
    }
    assert!(left > 10, "the graph linked with {left} steps left");
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["abdab"]);
}

/// The sources of a chain of `count` modules, each `export *` from the next, the last exporting
/// `v`.
fn star_chain(count: usize) -> Vec<(String, String)> {
    (1..=count)
        .map(|i| {
            let source = if i == count {
                "export let v = 'end';".to_string()
            } else {
                format!("export * from './m{}.js';", i + 1)
            };
            (format!("./m{i}.js"), source)
        })
        .collect()
}

/// `engine.md`, decision 3, "Modules", item 1, for ResolveExport: an import resolved through a
/// chain of 500 star exports is found on the walk's own stack, on a thread of the stack the
/// limits promise, and reads the last module's binding.
#[test]
fn a_chain_of_500_star_exports_resolves_on_the_walks_stack() {
    let limits = limits();
    let notes = stack_thread(limits.min_stack_bytes())
        .spawn(move || {
            let (mut agent, realm) = agent_with(limits);
            define_note(&mut agent, &realm);
            loader(&mut agent).inside = true;
            loader(&mut agent).sources = star_chain(499);
            let root = module(&mut agent, &realm, "import { v } from './m1.js'; note(v);");
            let graph = load(&mut agent, &root, None);
            assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
            link(&mut agent, &root);
            let evaluated = evaluate(&mut agent, &root);
            assert_eq!(
                promise(&mut agent, &realm, &evaluated),
                "Fulfilled(Undefined)"
            );
            loader(&mut agent).notes.clone()
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(notes, ["end"]);
}

/// Arbitrary module namespace names (`#sec-modules`, ModuleExportName): an export and an
/// import named by a String resolve to one binding.
#[test]
fn a_string_export_name_resolves() {
    assert_eq!(
        outcome(
            &[("./c.js", "let v = 5; export { v as 'a b' };")],
            "import { 'a b' as s } from './c.js'; note(String(s));",
        ),
        "Fulfilled(Undefined) 5"
    );
}

/// `#sec-moduledeclarationlinking`, step 4: a `link` that throws puts every module of the stack
/// back to `Unlinked`, a module of the cycle whose own requests were done included; a module
/// whose component was linked before the throw stays `Linked`.
#[test]
fn a_throw_in_link_puts_back_every_module_of_the_cycle() {
    let (mut agent, realm) = agent();
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./a.js",
                "import './b.js'; import { nope } from './c.js'; export let av = 1;",
            ),
            ("./b.js", "import { av } from './a.js'; export let bv = av;"),
            ("./c.js", "export let cv = 1;"),
        ],
        "import './a.js';",
    );
    match agent.link(&root).unwrap() {
        Outcome::Throw(error) => assert_eq!(shown(&mut agent, &realm, &error), "SyntaxError"),
        other => panic!("link answered {other:?}"),
    }
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    let mut statuses = parsed_statuses(&mut agent, &realm);
    statuses.sort_by(|x, y| x.0.cmp(&y.0));
    assert_eq!(
        statuses,
        [
            ("./a.js".to_string(), ModuleStatus::Unlinked),
            ("./b.js".to_string(), ModuleStatus::Unlinked),
            ("./c.js".to_string(), ModuleStatus::Linked),
        ]
    );
}

/// The host function `other`: it notes what `cx.evaluate_module` of the module the hook parsed
/// for `./other.js`, a linked module of another graph, answers while the body runs.
fn evaluate_other(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let state = cx.host_mut().state_mut::<Loader>();
    let other = state
        .parsed
        .iter()
        .find(|(name, _)| name == "./other.js")
        .map(|(_, module)| *module)
        .unwrap();
    let answer = cx.evaluate_module(other).map(|_| ());
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("{answer:?}"));
    Ok(Value::Undefined)
}

/// HOST-44, "of any module": `cx.evaluate_module` of a linked module of another graph, from a
/// host function the body calls, answers `Err(EvaluationInProgress)`, runs no code of it and
/// leaves it `Linked`.
#[test]
fn evaluate_of_another_graph_inside_an_evaluation_answers_evaluation_in_progress() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "other", evaluate_other);
    let first = loaded(
        &mut agent,
        &realm,
        &[("./other.js", "note('other');")],
        "import './other.js';",
    );
    link(&mut agent, &first);
    let other = parsed(&mut agent, "./other.js");
    let root = loaded(&mut agent, &realm, &[], "other(); note('after');");
    loader(&mut agent)
        .parsed
        .push(("./other.js".to_string(), other));
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(
        loader(&mut agent).notes,
        ["Err(EvaluationInProgress)", "after"]
    );
    let found = agent
        .with_cx(&realm, |cx| cx.module_status(other))
        .unwrap()
        .unwrap();
    assert_eq!(found, ModuleStatus::Linked);
}

/// The least steps left at `lk(left)` with which `cx.link` links the graph of `source` with the
/// modules `sources`, on one agent: each `link` the budget ends leaves the graph `Unlinked`, so
/// the next one starts from the same state.
fn link_steps(sources: &[(&str, &str)], source: &str) -> u64 {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    define(&mut agent, &realm, "lk", link_on_steps);
    let root = loaded(&mut agent, &realm, sources, source);
    for left in 0..500u64 {
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("lk({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let _ = agent.evaluate_script(&script).unwrap();
        if loader(&mut agent).notes.last().map(String::as_str) == Some("lk ok") {
            assert_eq!(status(&agent, &root), ModuleStatus::Linked);
            return left;
        }
        assert_eq!(status(&agent, &root), ModuleStatus::Unlinked, "{left}");
    }
    panic!("{source}: no budget linked the graph");
}

/// `module/link.rs`, "Steps": InnerModuleLinking spends one step per module it visits and one
/// per request it reads, ResolveExport one per (module, name) pair, InitializeEnvironment one
/// per slot and per function. Worked out by hand from that text: a lone module of one `let`
/// links in 2 (a visit, a slot); a module importing `v` of it in 4 more (a visit, a request
/// read, a resolution, a slot); one importing `v` twice and declaring a function in 8 more
/// than the lone one (a visit, a request read, two resolutions, three slots, a function). Each
/// charge, removed alone, changes one of the two differences.
#[test]
fn link_spends_the_steps_its_module_documentation_names() {
    let lone = link_steps(&[], "export let v = 1;");
    let one = link_steps(
        &[("./a.js", "export let v = 1;")],
        "import { v } from './a.js';",
    );
    let two = link_steps(
        &[("./a.js", "export let v = 1;")],
        "import { v, v as w } from './a.js'; export function f() {}",
    );
    assert_eq!(
        (one - lone, two - lone),
        (4, 8),
        "lone {lone}, one {one}, two {two}"
    );
}

// ---------------------------------------------------------------------------------------------
// More cases first written by the adversary, its second pass: the states a terminated
// evaluation leaves, the two reads, the steps of an evaluation, the lookup by name, the realm of
// an evaluation and of a link error, template objects and jobs of module code, the memory
// charge of a wide environment, the re-entry bound, an importer of a terminated module, and the
// walk of `evaluate_module` for a marked module.
// ---------------------------------------------------------------------------------------------

/// Every module the hook parsed, by specifier, then the first module.
pub(crate) fn graph_modules(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    root: &Module,
) -> Vec<(String, ModuleRef)> {
    let root_ref = agent
        .with_cx(realm, |cx| cx.module_ref(root))
        .unwrap()
        .unwrap();
    let mut modules = loader(agent).parsed.clone();
    modules.sort_by(|x, y| x.0.cmp(&y.0));
    modules.push(("./root.js".to_string(), root_ref));
    modules
}

/// The status of `module` and its `module_terminated`, read through a `Cx`.
pub(crate) fn state_of(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    module: ModuleRef,
) -> (ModuleStatus, bool) {
    agent
        .with_cx(realm, |cx| {
            (
                cx.module_status(module).unwrap(),
                cx.module_terminated(module).unwrap(),
            )
        })
        .unwrap()
}

/// What one count of `sweep_counts` left.
struct CountLeft {
    /// The status of each module right after the ended evaluation, the first module last.
    states: Vec<(String, ModuleStatus)>,
    /// What `evaluate_module` of each module answered then, with the steps of a full entry.
    answers: Vec<(String, String)>,
    /// The notes at the end.
    notes: Vec<String>,
}

/// HOST-74 at every step: `cx.evaluate_module` of the graph of `source` and `sources` through
/// `ev(left)`, for every `left` from 0 up to the count that evaluates it, on one agent that loads
/// and links a new copy of the graph for each count, with the host functions `setup` defines.
/// Each ended evaluation leaves each module `Linked` and not marked, `Evaluating` and marked, or
/// `Evaluated` and not marked; a marked module answers `Err(ModuleTerminated)` to
/// `evaluate_module` and `Err(ModuleStatus { found: Evaluating })` to `link`, an evaluated one
/// a fulfilled promise, a linked one a
/// fulfilled promise or `Err(ModuleTerminated)`; no body runs twice; a first module left
/// `Linked` ran no body, and a later call runs every body in `order`.
fn sweep_counts(
    sources: &[(&str, &str)],
    source: &str,
    order: &[&str],
    setup: fn(&mut Agent<Scripted>, &Realm),
) -> Vec<CountLeft> {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: SWEEP_STEPS,
        ..limits()
    });
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "ev", evaluate_on_steps);
    setup(&mut agent, &realm);
    let mut budgets = Vec::new();
    for left in 0..5_000u64 {
        let context = format!("{left} steps left");
        loader(&mut agent).notes.clear();
        let root = loaded(&mut agent, &realm, sources, source);
        link(&mut agent, &root);
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("ev({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let answer = agent.evaluate_script(&script).unwrap();
        let notes = loader(&mut agent).notes.clone();
        if notes.last().map(String::as_str) == Some("ev ok") {
            let mut expected: Vec<&str> = order.to_vec();
            expected.push("ev ok");
            assert_eq!(notes, expected, "{context}");
            return budgets;
        }
        assert!(
            matches!(answer, Outcome::Terminated(Termination::StepBudget)),
            "{context}: {answer:?}"
        );
        let modules = graph_modules(&mut agent, &realm, &root);
        let mut states = Vec::new();
        for (name, module) in &modules {
            let (found, terminated) = state_of(&mut agent, &realm, *module);
            assert!(
                matches!(
                    (found, terminated),
                    (ModuleStatus::Linked, false)
                        | (ModuleStatus::Evaluating, true)
                        | (ModuleStatus::Evaluated, false)
                ),
                "{context}: {name} reads {found:?}, module_terminated {terminated}"
            );
            states.push((name.clone(), found));
        }
        let mut answers = Vec::new();
        if status(&agent, &root) == ModuleStatus::Linked {
            assert!(notes.is_empty(), "{context}: {notes:?}");
            let evaluated = evaluate(&mut agent, &root);
            let settled = promise(&mut agent, &realm, &evaluated);
            assert_eq!(settled, "Fulfilled(Undefined)", "{context}");
            assert_eq!(loader(&mut agent).notes, order, "{context}");
            answers.push(("./root.js".to_string(), settled));
        } else {
            for ((name, module), (_, found)) in modules.iter().zip(states.iter()) {
                let shown = match evaluate_ref(&mut agent, &realm, *module) {
                    Ok(evaluated) => promise(&mut agent, &realm, &evaluated),
                    Err(answer) => answer,
                };
                match found {
                    ModuleStatus::Evaluating => {
                        assert_eq!(shown, "Err(ModuleTerminated)", "{context}: {name}");
                        let linked = agent
                            .with_cx(&realm, |cx| cx.link(*module).map(|_| ()))
                            .unwrap();
                        assert_eq!(
                            linked,
                            Err(HostError::ModuleStatus {
                                found: ModuleStatus::Evaluating
                            }),
                            "{context}: {name}"
                        );
                    }
                    ModuleStatus::Evaluated => {
                        assert_eq!(shown, "Fulfilled(Undefined)", "{context}: {name}");
                    }
                    _ => assert!(
                        shown == "Fulfilled(Undefined)" || shown == "Err(ModuleTerminated)",
                        "{context}: {name} answered {shown}"
                    ),
                }
                answers.push((name.clone(), shown));
            }
        }
        let notes = loader(&mut agent).notes.clone();
        for note in order {
            assert!(
                notes.iter().filter(|n| n.as_str() == *note).count() <= 1,
                "{context}: {notes:?}"
            );
        }
        budgets.push(CountLeft {
            states,
            answers,
            notes,
        });
    }
    panic!("no budget evaluated the graph");
}

/// No host function beyond `note` and `ev`.
fn no_setup(_agent: &mut Agent<Scripted>, _realm: &Realm) {}

/// Whether some count left exactly the statuses `states`, in the order of `graph_modules`.
fn counts_left<'a>(budgets: &'a [CountLeft], states: &[ModuleStatus]) -> Vec<&'a CountLeft> {
    budgets
        .iter()
        .filter(|budget| {
            budget
                .states
                .iter()
                .map(|state| state.1)
                .eq(states.iter().copied())
        })
        .collect()
}

/// HOST-74, a termination inside the second body of a cycle: `./b.js` ran, `./a.js` (the
/// cycle's root, whose body runs second) started; every module of the cycle and the first
/// module stay `Evaluating` and marked, and neither body runs again.
#[test]
fn a_termination_inside_the_second_body_of_a_cycle_leaves_three_states_only() {
    use ModuleStatus::Evaluating;
    let budgets = sweep_counts(
        &[
            ("./a.js", "import './b.js'; note('a'); note('a2');"),
            ("./b.js", "import './a.js'; note('b');"),
        ],
        "import './a.js'; note('root');",
        &["b", "a", "a2", "root"],
        no_setup,
    );
    let inside = counts_left(&budgets, &[Evaluating, Evaluating, Evaluating]);
    assert!(
        inside.iter().any(|budget| budget.notes == ["b", "a"]),
        "no count ended the second body"
    );
}

/// HOST-74, a termination between two cycles: the first cycle `Evaluated`, the second
/// untouched (`Linked`), the first module `Evaluating` and marked. The second cycle's later
/// evaluation is a first one (its bodies run once, its promise fulfilled); the first cycle
/// answers a fulfilled promise; the first module answers `Err(ModuleTerminated)`.
#[test]
fn a_termination_between_two_cycles_leaves_the_second_one_to_a_first_evaluation() {
    use ModuleStatus::{Evaluated, Evaluating, Linked};
    let budgets = sweep_counts(
        &[
            ("./a.js", "import './b.js'; note('a');"),
            ("./b.js", "import './a.js'; note('b');"),
            ("./c.js", "import './d.js'; note('c');"),
            ("./d.js", "import './c.js'; note('d');"),
        ],
        "import './a.js'; import './c.js'; note('root');",
        &["b", "a", "d", "c", "root"],
        no_setup,
    );
    let between = counts_left(
        &budgets,
        &[Evaluated, Evaluated, Linked, Linked, Evaluating],
    );
    assert!(!between.is_empty(), "no count ended between the cycles");
    for budget in between {
        let answers: Vec<(&str, &str)> = budget
            .answers
            .iter()
            .map(|(name, answer)| (name.as_str(), answer.as_str()))
            .collect();
        assert_eq!(
            answers,
            [
                ("./a.js", "Fulfilled(Undefined)"),
                ("./b.js", "Fulfilled(Undefined)"),
                ("./c.js", "Fulfilled(Undefined)"),
                ("./d.js", "Fulfilled(Undefined)"),
                ("./root.js", "Err(ModuleTerminated)"),
            ]
        );
        assert_eq!(budget.notes, ["b", "a", "d", "c"]);
    }
}

/// The host function `reenter()`: it runs a script of its own through `cx.evaluate_script`, a
/// re-entry, and answers what it completed with.
fn reenter_script(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let realm = cx.host_mut().state_mut::<Loader>().realm.unwrap();
    let source = "note('inner');";
    let script = match cx.parse_script(realm, Source::Utf8(source), None).unwrap() {
        Parsed::Parsed(script) => script,
        Parsed::Terminated(termination) => return Err(swell::Abrupt::Terminated(termination)),
        other => panic!("{other:?}"),
    };
    cx.evaluate_script(script).unwrap()
}

/// `reenter` defined.
fn reenter_setup(agent: &mut Agent<Scripted>, realm: &Realm) {
    define(agent, realm, "reenter", reenter_script);
}

/// HOST-74, a termination inside a body that a host function re-entered: at every count, the
/// three states; a count that ends the re-entered script before its note and one that ends
/// the body after it, each leaving `./a.js` and the first module marked and `./b.js` linked,
/// which a later call evaluates.
#[test]
fn a_termination_inside_a_reentered_body_leaves_three_states_only() {
    use ModuleStatus::{Evaluating, Linked};
    let budgets = sweep_counts(
        &[
            ("./a.js", "note('a'); reenter(); note('a2');"),
            ("./b.js", "note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
        &["a", "inner", "a2", "b", "root"],
        reenter_setup,
    );
    let inside = counts_left(&budgets, &[Evaluating, Linked, Evaluating]);
    assert!(
        inside.iter().any(|budget| budget.notes == ["a", "b"]),
        "no count ended the re-entered script"
    );
    assert!(
        inside
            .iter()
            .any(|budget| budget.notes == ["a", "inner", "b"]),
        "no count ended the body after the re-entry"
    );
}

thread_local! {
    /// The interrupt handle `stop()` sets.
    static STOP_INTERRUPT: std::cell::RefCell<Option<swell::InterruptHandle>> =
        const { std::cell::RefCell::new(None) };
}

/// The host function `stop()`: the host asks for the end of the run (its interrupt handle).
fn stop_run(_cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    STOP_INTERRUPT.with(|handle| handle.borrow().as_ref().unwrap().interrupt());
    Ok(Value::Undefined)
}

/// HOST-74, a termination by the host's request from a host function a body calls: the call
/// answers `Terminated(Interrupted)`; the first module and `./a.js` are `Evaluating` and marked;
/// `./s.js`, evaluated before by a call of its own, keeps the promise that call handed out;
/// `./b.js`, never visited, is `Linked` and a later call evaluates it; the first module and an
/// importer linked before and never walked answer `Err(ModuleTerminated)` to
/// `evaluate_module`; `link` of the first module answers `Err(ModuleStatus { found:
/// Evaluating })` and `link` of the importer `Normal`, which reads `Linked` and
/// `module_terminated` false; no module has an evaluation error.
#[test]
fn an_interrupt_from_a_body_leaves_three_states_and_refuses_an_importer() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "stop", stop_run);
    STOP_INTERRUPT.with(|handle| *handle.borrow_mut() = Some(agent.interrupt_handle()));
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./s.js", "note('s');"),
            ("./a.js", "note('a'); stop(); note('a2');"),
            ("./b.js", "note('b');"),
        ],
        "import './s.js'; import './a.js'; import './b.js'; note('root');",
    );
    let importer = module(&mut agent, &realm, "import './root.js'; note('importer');");
    let graph = load(&mut agent, &importer, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &importer);
    let shared = parsed(&mut agent, "./s.js");
    let first = evaluate_ref(&mut agent, &realm, shared).unwrap();
    assert_eq!(promise(&mut agent, &realm, &first), "Fulfilled(Undefined)");
    let ended = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::Interrupted)),
        "{ended:?}"
    );
    let states: Vec<(String, (ModuleStatus, bool))> = graph_modules(&mut agent, &realm, &root)
        .into_iter()
        .map(|(name, module)| {
            let state = state_of(&mut agent, &realm, module);
            (name, state)
        })
        .collect();
    let expected = [
        ("./a.js", (ModuleStatus::Evaluating, true)),
        ("./b.js", (ModuleStatus::Linked, false)),
        ("./s.js", (ModuleStatus::Evaluated, false)),
        ("./root.js", (ModuleStatus::Evaluating, true)),
    ];
    let found: Vec<(&str, (ModuleStatus, bool))> = states
        .iter()
        .map(|(name, state)| (name.as_str(), *state))
        .collect();
    assert_eq!(found, expected);
    let again = evaluate_ref(&mut agent, &realm, shared).unwrap();
    assert!(same(&mut agent, &realm, &first, &again));
    for module in [&root, &importer] {
        assert_eq!(
            agent.evaluate_module(module).map(|_| ()),
            Err(HostError::ModuleTerminated)
        );
    }
    assert_eq!(
        agent.link(&root).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::Evaluating
        })
    );
    assert!(matches!(agent.link(&importer), Ok(Outcome::Normal(()))));
    assert_eq!(status(&agent, &importer), ModuleStatus::Linked);
    assert!(!agent.module_terminated(&importer).unwrap());
    assert!(agent.module_evaluation_error(&root).unwrap().is_none());
    let other = parsed(&mut agent, "./b.js");
    let evaluated = evaluate_ref(&mut agent, &realm, other).unwrap();
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["s", "a", "b"]);
}

/// HOST-74, a termination of the checkpoint after the evaluation: the evaluation's promise is
/// fulfilled; a job the body queued reads the import live (directly and through a direct
/// `eval`), then another job spins until the checkpoint ends in `Terminated(StepBudget)`; the
/// module stays `Evaluated` and not marked, a later call answers the same promise, and `link`
/// of it answers `Normal`.
#[test]
fn a_terminated_checkpoint_after_the_evaluation_leaves_it_evaluated() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 3_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[(
            "./a.js",
            "export let x = 1; export function set(n) { x = n; }",
        )],
        "import { x, set } from './a.js'; \
         Promise.resolve().then(() => { note(String(x)); set(5); note(String(eval('x'))); }); \
         Promise.resolve().then(() => { note('spin'); for (;;) {} }); \
         note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(
        matches!(checkpoint, Outcome::Terminated(Termination::StepBudget)),
        "{checkpoint:?}"
    );
    assert_eq!(loader(&mut agent).notes, ["root", "1", "5", "spin"]);
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    assert!(!agent.module_terminated(&root).unwrap());
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
    link(&mut agent, &root);
}

/// The read `module_evaluation_error` of each module of a cycle whose second body threw an
/// object is that object itself, the reason of the promise; `None` on a module below that ran
/// before the throw; `None` on an importer linked before, until its own evaluation, which
/// rejects its own promise with the same object and gives it the same error; a second
/// evaluation changes nothing; the root a read answers holds no charge after it is dropped
/// (`heap_bytes` as before); and the value stays readable after every other root of the graph
/// is dropped and a collection ran.
#[test]
fn the_evaluation_error_is_the_thrown_object_and_stays_rooted() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./c.js", "note('c');"),
            ("./a.js", "import './b.js'; note('a'); throw { tag: 7 };"),
            ("./b.js", "import './a.js'; note('b');"),
        ],
        "import './c.js'; import './a.js'; note('root');",
    );
    let importer = module(&mut agent, &realm, "import './root.js'; note('importer');");
    let graph = load(&mut agent, &importer, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &importer);
    assert!(agent.module_evaluation_error(&importer).unwrap().is_none());
    let evaluated = evaluate(&mut agent, &root);
    let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
        panic!("the promise is not rejected");
    };
    let mut kept = Vec::new();
    for name in ["./a.js", "./b.js"] {
        let module = parsed(&mut agent, name);
        let error = agent
            .with_cx(&realm, |cx| cx.module_evaluation_error(module).unwrap())
            .unwrap()
            .unwrap();
        assert!(same(&mut agent, &realm, &error, &reason), "{name}");
        kept.push(error);
    }
    let own = agent.module_evaluation_error(&root).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &own, &reason));
    let below = parsed(&mut agent, "./c.js");
    let none = agent
        .with_cx(&realm, |cx| cx.module_evaluation_error(below).unwrap())
        .unwrap();
    assert!(none.is_none());
    assert!(agent.module_evaluation_error(&importer).unwrap().is_none());
    let above = evaluate(&mut agent, &importer);
    assert!(!same(&mut agent, &realm, &above, &evaluated));
    let PromiseState::Rejected(above_reason) = agent.promise_state(&above).unwrap() else {
        panic!("the importer's promise is not rejected");
    };
    assert!(same(&mut agent, &realm, &above_reason, &reason));
    let importer_error = agent.module_evaluation_error(&importer).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &importer_error, &reason));
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &again, &evaluated));
    let after = agent.module_evaluation_error(&root).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &after, &reason));
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let before = agent.heap_bytes().unwrap();
    let read = agent.module_evaluation_error(&root).unwrap().unwrap();
    drop(read);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(agent.heap_bytes().unwrap(), before);
    let error = kept.remove(0);
    drop((
        kept,
        evaluated,
        again,
        above,
        reason,
        above_reason,
        own,
        importer_error,
        after,
        graph,
    ));
    drop((root, importer));
    loader(&mut agent).parsed.clear();
    loader(&mut agent).root = None;
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    set_global(&mut agent, &realm, "kept", &error);
    run(&mut agent, &realm, "note(String(kept.tag));");
    assert_eq!(loader(&mut agent).notes, ["c", "b", "a", "7"]);
}

/// A rejection tracker that notes what the `HookCx` reads of the first module of the graph:
/// its status, `module_terminated` and whether `module_evaluation_error` holds a value.
fn root_tracker(cx: &mut HookCx<'_, Scripted>, _promise: ObjectRef, operation: RejectionOperation) {
    let (_, module) = cx.host_mut().state_mut::<Loader>().root.clone().unwrap();
    let line = format!(
        "tracker {operation:?} {:?} {:?} {:?}",
        cx.module_status(module),
        cx.module_terminated(module),
        cx.module_evaluation_error(module)
            .map(|error| error.is_some())
    );
    cx.host_mut().state_mut::<Loader>().notes.push(line);
}

const ROOT_TRACKER: Hooks = Hooks {
    host_load_imported_module,
    host_promise_rejection_tracker: root_tracker,
    ..Hooks::PROVIDED
};

/// The read `module_evaluation_error`, a throw of `undefined`: the promise is rejected with
/// `undefined`, the tracker reads through its `HookCx` the first module `Evaluated`, not
/// marked, with an evaluation error; `module_evaluation_error` answers `Some` of a root that holds `undefined` (told from `None`)
/// on the module that threw and on the first module; `None` on a module that ran cleanly.
#[test]
fn a_throw_of_undefined_is_an_evaluation_error_told_from_none() {
    let (mut agent, realm) = agent_with_hooks(ROOT_TRACKER, limits());
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./c.js", "note('c');"), ("./a.js", "throw undefined;")],
        "import './c.js'; import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(Undefined)"
    );
    assert_eq!(
        loader(&mut agent).notes,
        ["c", "tracker Reject Ok(Evaluated) Ok(false) Ok(true)"]
    );
    let error = agent.module_evaluation_error(&root).unwrap().unwrap();
    let value = agent.with_cx(&realm, |cx| cx.get(&error).unwrap()).unwrap();
    assert_eq!(value, Value::Undefined);
    let thrower = parsed(&mut agent, "./a.js");
    let clean = parsed(&mut agent, "./c.js");
    let (thrown, none) = agent
        .with_cx(&realm, |cx| {
            let thrown = cx
                .module_evaluation_error(thrower)
                .unwrap()
                .map(|error| cx.get(&error).unwrap());
            (thrown, cx.module_evaluation_error(clean).unwrap().is_none())
        })
        .unwrap();
    assert_eq!(thrown, Some(Value::Undefined));
    assert!(none);
}

/// `module/evaluate.rs`, "Steps", worked out by hand: a lone module spends 4 (its visit, an
/// empty body of 3: frame, `Undefined`, `Return`); a chain of two 5 more (a request read, a
/// visit, an empty body); a cycle of two 7 more than the lone module (a request read and the
/// visit of `./a.js`, its request read and the visit of the first module, `evaluating`, and the
/// empty body of `./a.js`).
fn graph_evaluation_steps(sources: &[(&str, &str)], source: &str) -> u64 {
    let (mut agent, realm) = agent();
    let root = loaded(&mut agent, &realm, sources, source);
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let steps = agent.last_entry_steps().unwrap();
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    steps
}

#[test]
fn evaluation_steps_of_a_lone_module_a_chain_and_a_cycle_of_two() {
    let lone = graph_evaluation_steps(&[], "");
    let chain = graph_evaluation_steps(&[("./a.js", "")], "import './a.js';");
    let cycle = graph_evaluation_steps(&[("./a.js", "import './root.js';")], "import './a.js';");
    assert_eq!(
        (lone, chain - lone, cycle - lone),
        (4, 5, 7),
        "lone {lone}, chain {chain}, cycle {cycle}"
    );
}

/// The lookup by name in module code: a direct `eval` reads and writes, by name, an
/// import (of a `let` and of a `const` export), a `const` of the module, a `const` of a
/// function of the module and a `const` of a script; every read answers the value, every
/// write a `TypeError`, and `typeof` answers through each.
#[test]
fn a_lookup_by_name_answers_each_kind_of_binding() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "export let x = 1; export const k = 2;")],
        "import { x, k } from './a.js'; \
         const own = 3; \
         function write(code) { try { eval(code); return 'none'; } catch (e) { return e.constructor.name; } } \
         function inner() { const fn = 4; let w; try { eval('fn = 5'); w = 'none'; } catch (e) { w = e.constructor.name; } return [eval('fn'), w].join(' '); } \
         note([eval('x'), write('x = 9'), eval('k'), write('k = 9'), eval('own'), write('own = 9'), inner(), \
               eval('typeof x'), eval('typeof k'), eval('typeof own')].join(','));",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    run(
        &mut agent,
        &realm,
        "const s = 6; \
         note([eval('s'), (() => { try { eval('s = 7'); return 'none'; } catch (e) { return e.constructor.name; } })()].join(','));",
    );
    assert_eq!(
        loader(&mut agent).notes,
        [
            "1,TypeError,2,TypeError,3,TypeError,4 TypeError,number,number,number",
            "6,TypeError"
        ]
    );
}

/// Template objects of module code (`#sec-gettemplateobject`): one object per site, the same at
/// each evaluation of the site, another for another site with the same strings and another
/// for a script's site with the same strings; frozen, with its raw strings.
#[test]
fn a_template_site_of_module_code_has_one_object_of_its_own() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[],
        "function tag(s) { return s; } \
         function site() { return tag`a${0}b`; } \
         globalThis.fromModule = [site(), site(), tag`a${0}b`];",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    run(
        &mut agent,
        &realm,
        "function tag(s) { return s; } const fromScript = tag`a${0}b`; \
         note([fromModule[0] === fromModule[1], fromModule[0] === fromModule[2], \
               fromModule[0] === fromScript, Object.isFrozen(fromModule[0]), \
               fromModule[0].raw.join('|')].join(','));",
    );
    assert_eq!(loader(&mut agent).notes, ["true,false,false,true,a|b"]);
}

/// A module of the first realm evaluated through `cx.evaluate_module` while the current realm
/// is a second one: the body runs in the module's realm (its global `home`); the `TypeError` of
/// a write to an import and the `ReferenceError` of a read of an import not initialized yet
/// are thrown by running code, of the module's realm, the first; the promise is of the current
/// realm, the second (Evaluate step 6, `NewPromiseCapability(%Promise%)`); and `cx.link` from
/// the second realm throws a `SyntaxError` of the current realm, the second
/// (InitializeEnvironment throws it before the module's context is pushed).
#[test]
fn a_module_evaluated_while_another_realm_is_current() {
    let (mut agent, realm) = agent();
    let other = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(other) => other,
        other => panic!("create_realm answered {other:?}"),
    };
    define_note(&mut agent, &realm);
    define_note(&mut agent, &other);
    run(&mut agent, &realm, "globalThis.home = 'first';");
    run(&mut agent, &other, "globalThis.home = 'second';");
    let root = loaded(
        &mut agent,
        &realm,
        &[(
            "./a.js",
            "import { y } from './root.js'; export let x = 1; \
             try { y; } catch (e) { globalThis.read = e; }",
        )],
        "import { x } from './a.js'; export let y = 2; note(home); \
         try { x = 2; } catch (e) { globalThis.written = e; }",
    );
    link(&mut agent, &root);
    let evaluated = agent
        .with_cx(&other, |cx| {
            let module = cx.module_ref(&root).unwrap();
            match cx.evaluate_module(module) {
                Ok(Ok(value)) => cx.root(value).unwrap(),
                other => panic!("evaluate_module answered {other:?}"),
            }
        })
        .unwrap();
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    set_global(&mut agent, &realm, "p", &evaluated);
    set_global(&mut agent, &other, "p", &evaluated);
    run(
        &mut agent,
        &realm,
        "note('first ' + (Object.getPrototypeOf(p) === Promise.prototype) + ' ' + \
         (Object.getPrototypeOf(written) === TypeError.prototype) + ' ' + \
         (Object.getPrototypeOf(read) === ReferenceError.prototype));",
    );
    run(
        &mut agent,
        &other,
        "note('second ' + (Object.getPrototypeOf(p) === Promise.prototype));",
    );
    let bad = loaded(
        &mut agent,
        &realm,
        &[("./b.js", "export let y = 1;")],
        "import { nope } from './b.js';",
    );
    let thrown = agent
        .with_cx(&other, |cx| {
            let module = cx.module_ref(&bad).unwrap();
            match cx.link(module).unwrap() {
                Err(swell::Abrupt::Throw(value)) => cx.root(value).unwrap(),
                other => panic!("link answered {other:?}"),
            }
        })
        .unwrap();
    set_global(&mut agent, &realm, "thrown", &thrown);
    set_global(&mut agent, &other, "thrown", &thrown);
    run(
        &mut agent,
        &realm,
        "note('first ' + (Object.getPrototypeOf(thrown) === SyntaxError.prototype));",
    );
    run(
        &mut agent,
        &other,
        "note('second ' + (Object.getPrototypeOf(thrown) === SyntaxError.prototype));",
    );
    assert_eq!(
        loader(&mut agent).notes,
        [
            "first",
            "first false true true",
            "second true",
            "first false",
            "second true"
        ]
    );
}

/// A first module of 10,000 `let` bindings, loaded in a new agent, then `link` of it with each
/// of `rooms` bytes of the budget left, in order: for each call, what it answered, `heap_bytes`
/// after a collection before the call and after it, and the module's status.
fn wide_links(rooms: &[u64]) -> Vec<(String, u64, u64, ModuleStatus)> {
    let (mut agent, realm) = agent();
    let source: String = (0..10_000).map(|i| format!("let v{i} = {i}; ")).collect();
    let root = loaded(&mut agent, &realm, &[], &source);
    rooms
        .iter()
        .map(|&room| {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            let before = agent.heap_bytes().unwrap();
            let eaten = leave_room(&mut agent, &realm, room);
            let answer = format!("{:?}", agent.link(&root).unwrap());
            drop(eaten);
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            let after = agent.heap_bytes().unwrap();
            (answer, before, after, status(&agent, &root))
        })
        .collect()
}

/// The memory charge of a module environment of 10,000 bindings: `link` keeps `need` bytes
/// charged, at least 16 a binding; with `need - 1`, half of it or none left, `link` ends in
/// `Terminated(MemoryBudget)`, the module stays `Unlinked`, and after a collection the heap is
/// charged what it was before the call; then, on the same agent, a `link` with room links and
/// keeps `need` bytes.
#[test]
fn a_link_one_byte_short_of_a_wide_environment_leaves_no_charge() {
    let linked = wide_links(&[16 << 20]);
    let (answer, before, after, found) = &linked[0];
    assert_eq!(
        (answer.as_str(), *found),
        ("Normal(())", ModuleStatus::Linked)
    );
    let need = after - before;
    assert!(need >= 160_000, "{need}");
    let rooms = [0, need / 2, need - 1, 16 << 20];
    let probes = wide_links(&rooms);
    for (room, (answer, before, after, found)) in rooms.iter().zip(&probes).take(3) {
        assert_eq!(
            (answer.as_str(), *found),
            ("Terminated(MemoryBudget)", ModuleStatus::Unlinked),
            "{room}"
        );
        assert_eq!(after, before, "{room}");
    }
    let (answer, before, after, found) = &probes[3];
    assert_eq!(
        (answer.as_str(), *found),
        ("Normal(())", ModuleStatus::Linked)
    );
    assert_eq!(after - before, need);
}

/// HOST-74 and the memory budget: the memory sweep of `evaluate_module`, every byte of room
/// from none until the first module is no longer `Linked`: after every call the budget ends, a
/// collection brings `heap_bytes` back to what it was before the call; and at some room the call made and
/// charged the promise (the heap holds more right after the call) before it ended in
/// `MemoryBudget`.
#[test]
fn an_evaluation_ended_after_its_promise_leaves_no_charge() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "note('a');")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let mut made = 0;
    let mut room = 0u64;
    loop {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let before = agent.heap_bytes().unwrap();
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.evaluate_module(&root).unwrap();
        let right_after = agent.heap_bytes().unwrap();
        drop(eaten);
        match answer {
            Outcome::Terminated(Termination::MemoryBudget) => {}
            Outcome::Normal(_) => break,
            other => panic!("{room}: {other:?}"),
        }
        if status(&agent, &root) != ModuleStatus::Linked {
            break;
        }
        if right_after > before {
            made += 1;
        }
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(agent.heap_bytes().unwrap(), before, "{room} bytes of room");
        room += 1;
        assert!(room < 1 << 16, "no room let the walk mark a module");
    }
    assert!(
        made > 0,
        "no room made the promise before the budget ended the call"
    );
}

/// The host function `nested(n)`: `n` calls of itself through `cx.call`, then
/// `cx.evaluate_module` of the first module of the graph, whose answer it notes.
fn evaluate_nested(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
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
    let (_, module) = cx.host_mut().state_mut::<Loader>().root.clone().unwrap();
    let answer = match cx.evaluate_module(module) {
        Ok(Ok(_)) => "Normal".to_string(),
        Ok(Err(swell::Abrupt::Throw(_))) => "Throw".to_string(),
        Ok(Err(swell::Abrupt::Terminated(termination))) => format!("{termination:?}"),
        Err(error) => format!("{error:?}"),
    };
    cx.host_mut()
        .state_mut::<Loader>()
        .notes
        .push(format!("evaluate {answer}"));
    Ok(Value::Undefined)
}

/// `cx.evaluate_module` at the `reentry_depth` bound, from the innermost host function the bound
/// allows and from one level above it: the agent stays `Alive`; one level above, the body runs
/// and the promise is fulfilled; at the bound, the body's entry is the re-entry past the bound,
/// so the body does not run, and the module is `Evaluated` with a `RangeError` its promise is
/// rejected with, kept for every later call.
#[test]
fn evaluate_module_at_the_reentry_bound() {
    for (reentry_depth, nested) in [(1_u32, 0_u32), (1, 1), (3, 2), (3, 3)] {
        let context = format!("reentry_depth {reentry_depth}, {nested} nested calls");
        let (mut agent, realm) = agent_with(Limits {
            reentry_depth,
            ..limits()
        });
        define_note(&mut agent, &realm);
        let root = loaded(&mut agent, &realm, &[], "note('body');");
        link(&mut agent, &root);
        let called = agent
            .with_cx(&realm, |cx| {
                let home = cx.realm_ref(&realm).unwrap();
                let f = cx
                    .new_host_function(home, "nested", 1, evaluate_nested, false, None)
                    .unwrap()
                    .unwrap();
                format!(
                    "{:?}",
                    cx.call(
                        Value::Object(f),
                        Value::Undefined,
                        &[Value::Number(f64::from(nested))]
                    )
                )
            })
            .unwrap();
        assert_eq!(agent.state(), AgentState::Alive, "{context}: {called}");
        let notes = loader(&mut agent).notes.clone();
        let evaluated = evaluate(&mut agent, &root);
        let settled = promise(&mut agent, &realm, &evaluated);
        if nested < reentry_depth {
            assert_eq!(notes, ["body", "evaluate Normal"], "{context}");
            assert_eq!(settled, "Fulfilled(Undefined)", "{context}");
        } else {
            assert_eq!(notes, ["evaluate Normal"], "{context}");
            assert_eq!(settled, "Rejected(RangeError)", "{context}");
        }
    }
}

/// HOST-74 and HOST-43 for an importer of a module a terminated evaluation marked. Loaded after
/// the termination: `evaluate_module` answers `Err(ModuleStatus { found: Unlinked })` before
/// `link`, whatever it imports; `link` answers `Normal` (a walk of `link` passes the marked
/// module as any module past linking); it then reads `Linked` and not marked, and
/// `evaluate_module` answers `Err(ModuleTerminated)` and runs no body (`note`, a host function
/// in each importer's body, is never called for either). Linked before the termination and
/// never walked by it: `evaluate_module` answers the same, `link` answers `Normal`. The marked
/// module itself answers `Err(ModuleStatus { found: Evaluating })` to `link`.
#[test]
fn an_importer_loaded_after_a_termination_links_and_is_refused_at_its_evaluation() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 2_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "note('a'); for (;;) {}")],
        "import './a.js'; note('root');",
    );
    let early = module(&mut agent, &realm, "import './root.js'; note('early');");
    let graph = load(&mut agent, &early, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &early);
    let ended = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::StepBudget)),
        "{ended:?}"
    );
    let late = module(&mut agent, &realm, "import './root.js'; note('late');");
    let graph = load(&mut agent, &late, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert_eq!(
        agent.evaluate_module(&late).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::Unlinked
        })
    );
    assert!(matches!(agent.link(&late), Ok(Outcome::Normal(()))));
    assert_eq!(status(&agent, &late), ModuleStatus::Linked);
    assert!(!agent.module_terminated(&late).unwrap());
    assert_eq!(
        agent.evaluate_module(&late).map(|_| ()),
        Err(HostError::ModuleTerminated)
    );
    assert_eq!(
        agent.evaluate_module(&early).map(|_| ()),
        Err(HostError::ModuleTerminated)
    );
    assert!(matches!(agent.link(&early), Ok(Outcome::Normal(()))));
    assert_eq!(status(&agent, &early), ModuleStatus::Linked);
    assert!(!agent.module_terminated(&early).unwrap());
    assert_eq!(
        agent.link(&root).map(|_| ()),
        Err(HostError::ModuleStatus {
            found: ModuleStatus::Evaluating
        })
    );
    assert_eq!(loader(&mut agent).notes, ["a"]);
}

/// What [`marked_walk_steps`] measured on one agent.
#[derive(Debug, PartialEq)]
struct WalkSteps {
    /// `link` of the first module, `Linked`.
    link: u64,
    /// `evaluate_module` of the first module, `Linked`, which runs every body left.
    evaluate: u64,
    /// `evaluate_module` of the first module again, `Evaluated`.
    again: u64,
}

/// The steps of a chain of `count` modules, the first importing `./m1.js` and `./m<i>.js`
/// importing the next, every body empty, linked; `./m<evaluated>.js` evaluated first when
/// `evaluated` is set, so it and every module below are `Evaluated`; with `terminated`, an
/// unrelated module's evaluation ended by an interrupt before. On a thread of the stack the
/// limits promise, so the walks run on work stacks.
fn marked_walk_steps(count: usize, evaluated: Option<usize>, terminated: bool) -> WalkSteps {
    let limits = limits();
    stack_thread(limits.min_stack_bytes())
        .spawn(move || {
            let (mut agent, realm) = agent_with(Limits {
                steps_per_entry: 5_000,
                ..limits
            });
            if terminated {
                define(&mut agent, &realm, "stop", stop_run);
                STOP_INTERRUPT.with(|handle| *handle.borrow_mut() = Some(agent.interrupt_handle()));
                let spin = loaded(&mut agent, &realm, &[], "stop(); 0;");
                link(&mut agent, &spin);
                let ended = agent.evaluate_module(&spin).unwrap();
                assert!(matches!(
                    ended,
                    Outcome::Terminated(Termination::Interrupted)
                ));
            }
            let chain = chain(count - 1);
            let sources: Vec<(&str, &str)> = chain
                .iter()
                .map(|(name, source)| (name.as_str(), source.as_str()))
                .collect();
            let root = loaded(&mut agent, &realm, &sources, "import './m1.js';");
            link(&mut agent, &root);
            if let Some(index) = evaluated {
                let below = parsed(&mut agent, &format!("./m{index}.js"));
                let first = evaluate_ref(&mut agent, &realm, below).unwrap();
                assert_eq!(promise(&mut agent, &realm, &first), "Fulfilled(Undefined)");
            }
            link(&mut agent, &root);
            let link = agent.last_entry_steps().unwrap();
            let evaluated = evaluate(&mut agent, &root);
            let evaluate_steps = agent.last_entry_steps().unwrap();
            assert_eq!(
                promise(&mut agent, &realm, &evaluated),
                "Fulfilled(Undefined)"
            );
            let again = evaluate(&mut agent, &root);
            assert!(same(&mut agent, &realm, &evaluated, &again));
            WalkSteps {
                link,
                evaluate: evaluate_steps,
                again: agent.last_entry_steps().unwrap(),
            }
        })
        .unwrap()
        .join()
        .unwrap()
}

/// `module/evaluate.rs`, "Which call runs" and "Steps": once an evaluation of the agent
/// terminated, `evaluate_module` of a `Linked` module first walks its graph for a marked
/// module, a step per module taken and per request read. For the first module of a `Linked`
/// chain of 100 that is 199 steps more than on an agent where nothing terminated (2n - 1);
/// with `./m50.js` and the 49 modules below it `Evaluated` before, 101 more (the first module
/// and `./m1.js` to `./m49.js` entered with their 50 requests, `./m50.js` taken and not
/// entered). `evaluate_module` of an `Evaluated` module and `link` of a `Linked` one (1 step,
/// as before the walk existed) cost the same on both agents.
#[test]
fn evaluate_module_walks_a_linked_graph_once_an_evaluation_terminated() {
    for (evaluated, walk) in [(None, 199), (Some(50), 101)] {
        let clean = marked_walk_steps(100, evaluated, false);
        let after = marked_walk_steps(100, evaluated, true);
        let context = format!("{evaluated:?}: {clean:?}, {after:?}");
        assert_eq!(after.evaluate - clean.evaluate, walk, "{context}");
        assert_eq!(
            (after.link, after.again),
            (clean.link, clean.again),
            "{context}"
        );
        assert_eq!(clean.link, 1, "{context}");
    }
}
