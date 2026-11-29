//! `import()` (ECMA-262 13.3.10, `#sec-import-call-runtime-semantics-evaluation`,
//! EvaluateImportCall; `#sec-ContinueDynamicImport`; `docs/design/host-interface.md`,
//! section 9): the referrer of its load (the active script or module, or the current realm,
//! `#sec-getactivescriptormodule`), the request it hands to the hook, the [[LoadedModules]] of a
//! script, a module and a realm, and its promise through loading, linking and evaluation to the
//! namespace, with HOST-55, HOST-65 and HOST-66. Written by `story:dynamic-import`.
//!
//! The host of these tests records every request it is handed (specifier, referrer, whether it
//! is an `import()`'s, its `host_defined`, and for a module referrer the module's
//! [[HostDefined]]). It keeps each request for the test to finish, or, with `inside` set,
//! finishes it inside the hook (but for the specifiers of `keep`) with a module it parses from
//! its table of sources. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, AgentState, Completion, Cx, FinishErrorKind, HookCx, HostBytes, HostCall, HostData,
    HostDefined, HostFn, Limits, LoadRequest, Module, ModuleRef, ModuleStatus, Outcome, Parsed,
    PromiseState, PropertyKey, Realm, RealmRef, Referrer, Root, Script, ScriptRef, Source,
    Termination, Tracer, Value,
};

/// What the hook was handed with one request.
struct Seen {
    specifier: String,
    referrer: Referrer,
    dynamic: bool,
    host_defined: Option<HostDefined>,
    /// The [[HostDefined]] of the referrer, for a module referrer.
    referrer_defined: Option<HostDefined>,
    attributes: usize,
    /// The number of hook calls this one ran inside of.
    depth: usize,
}

/// The state of the host of these tests.
#[derive(Default)]
struct Importer {
    /// Each request the hook was handed, in order.
    seen: Vec<Seen>,
    /// The requests kept for the test to finish.
    loads: Vec<LoadRequest>,
    /// Finish each request inside the hook.
    inside: bool,
    /// The specifiers the hook keeps even with `inside` set.
    keep: Vec<&'static str>,
    /// The source of each specifier the hook finishes with.
    sources: Vec<(&'static str, &'static str)>,
    /// The specifier whose hook call first finishes every request kept before it.
    drain_on: Option<&'static str>,
    /// Drop every request instead of keeping it.
    drop_all: bool,
    /// The realm the hook parses in.
    realm: Option<RealmRef>,
    /// The global object, for the host function of HOST-66.
    global: Option<Root>,
    /// The modules the hook finished requests with, by specifier: handles the [[LoadedModules]]
    /// of their referrers keep alive.
    parsed: Vec<(String, ModuleRef)>,
    /// The number of hook calls running.
    depth: usize,
}

/// The [[HostDefined]] of these tests, told apart by its `Rc`.
struct Name;

impl HostData for Name {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// Finish `request` inside a hook with a module parsed from the table of sources.
fn finish_inside(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host().state::<Importer>();
    let realm = state.realm.unwrap();
    let source = state
        .sources
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, source)| *source)
        .unwrap_or_else(|| panic!("no source for {specifier}"));
    let Parsed::Parsed(module) = cx.parse_module(realm, Source::Utf8(source), None).unwrap() else {
        panic!("{specifier} did not parse");
    };
    let finished = cx.finish_loading_imported_module(request, Ok(module));
    assert!(matches!(finished, Ok(Ok(()))), "{specifier}: {finished:?}");
    cx.host_mut()
        .state_mut::<Importer>()
        .parsed
        .push((specifier, module));
}

fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let state = cx.host_mut().state_mut::<Importer>();
    let depth = state.depth;
    state.depth = depth + 1;
    hook_body(cx, request, depth);
    cx.host_mut().state_mut::<Importer>().depth = depth;
}

/// The hook's steps for `request`, called inside `depth` other hook calls.
fn hook_body(cx: &mut HookCx<'_, Scripted>, request: LoadRequest, depth: usize) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let referrer_defined = match request.referrer() {
        Referrer::Module(module) => cx.module_host_defined(module).unwrap(),
        Referrer::Script(_) | Referrer::Realm(_) => None,
    };
    let state = cx.host_mut().state_mut::<Importer>();
    state.seen.push(Seen {
        specifier: specifier.clone(),
        referrer: request.referrer(),
        dynamic: request.is_dynamic(),
        host_defined: request.host_defined().cloned(),
        referrer_defined,
        attributes: request.attributes().len(),
        depth,
    });
    if state.drop_all {
        return;
    }
    if state.drain_on == Some(specifier.as_str()) {
        let kept = std::mem::take(&mut state.loads);
        for request in kept {
            finish_inside(cx, request);
        }
    }
    let state = cx.host_mut().state_mut::<Importer>();
    if state.inside && !state.keep.contains(&specifier.as_str()) {
        finish_inside(cx, request);
    } else {
        state.loads.push(request);
    }
}

const HOOKS: Hooks = Hooks {
    host_load_imported_module,
    ..Hooks::PROVIDED
};

fn agent_with(limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Importer::default(), HOOKS), limits, seeds()).unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let realm_ref = agent.with_cx(&realm, |cx| cx.realm_ref(&realm)).unwrap();
    importer(&mut agent).realm = Some(realm_ref.unwrap());
    (agent, realm)
}

fn agent() -> (Agent<Scripted>, Realm) {
    agent_with(limits())
}

fn importer(agent: &mut Agent<Scripted>) -> &mut Importer {
    agent.host_mut().state_mut::<Importer>()
}

/// The requests the hook was handed, taken from the host.
fn seen(agent: &mut Agent<Scripted>) -> Vec<Seen> {
    std::mem::take(&mut importer(agent).seen)
}

/// The specifiers of the requests the hook was handed, taken from the host.
fn specifiers(agent: &mut Agent<Scripted>) -> Vec<String> {
    seen(agent).into_iter().map(|seen| seen.specifier).collect()
}

/// The requests the host keeps, taken from it.
fn loads(agent: &mut Agent<Scripted>) -> Vec<LoadRequest> {
    std::mem::take(&mut importer(agent).loads)
}

/// `parse_script` of `source`, which must parse.
fn script(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> Script {
    match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// The script `source`, evaluated: its completion value, which must be normal.
fn run(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> Root {
    let script = script(agent, realm, source);
    match agent.evaluate_script(&script).unwrap() {
        Outcome::Normal(root) => root,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// The completion value of the script `source`, a String, as text.
fn text(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> String {
    let root = run(agent, realm, source);
    agent
        .with_cx(realm, |cx| match cx.get(&root).unwrap() {
            Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
            other => format!("{other:?}"),
        })
        .unwrap()
}

/// A microtask checkpoint, which must complete.
fn checkpoint(agent: &mut Agent<Scripted>) {
    let report = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(report, Outcome::Normal(_)), "{report:?}");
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

/// Finish `request` with `module`, which must answer `Normal(())`.
fn finish(agent: &mut Agent<Scripted>, request: LoadRequest, module: &Module) {
    let finished = agent.finish_loading_imported_module(request, Ok(module));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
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

/// Load, link and evaluate `module`, a module without static requests.
fn run_module(agent: &mut Agent<Scripted>, realm: &Realm, module: &Module) -> Root {
    let Outcome::Normal(graph) = agent.load_requested_modules(module, None).unwrap() else {
        panic!("load_requested_modules did not answer Normal");
    };
    assert_eq!(promise(agent, realm, &graph), "Fulfilled(Undefined)");
    assert!(matches!(agent.link(module).unwrap(), Outcome::Normal(())));
    match agent.evaluate_module(module).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("evaluate_module answered {other:?}"),
    }
}

/// HOST-55: the `host_defined` given to `parse_script` and `parse_module` is the one
/// `script_host_defined` and `module_host_defined` return, the same `Rc`; the referrer of an
/// `import()` in that script is that script (`Referrer::Script` with the `ScriptRef` the
/// script was handed out as), and of one in that module the module, whose [[HostDefined]] the
/// hook reads as the same `Rc`.
#[test]
fn host_55_host_defined_is_the_same_rc_and_the_referrer_is_that_script_or_module() {
    let (mut agent, realm) = agent();
    let script_defined: HostDefined = Rc::new(Name);
    let module_defined: HostDefined = Rc::new(Name);
    let parsed = match agent
        .parse_script(
            &realm,
            Source::Utf8("import('./s.js')"),
            Some(Rc::clone(&script_defined)),
        )
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{other:?}"),
    };
    let read = agent.script_host_defined(&parsed).unwrap().unwrap();
    assert!(Rc::ptr_eq(&read, &script_defined));
    let handed: ScriptRef = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let Parsed::Parsed(script) = cx
                .parse_script(
                    realm,
                    Source::Utf8("import('./s.js')"),
                    Some(Rc::clone(&script_defined)),
                )
                .unwrap()
            else {
                panic!("the script did not parse");
            };
            cx.evaluate_script(script).unwrap().unwrap();
            script
        })
        .unwrap();
    let [from_script] = <[Seen; 1]>::try_from(seen(&mut agent)).ok().unwrap();
    assert_eq!(from_script.specifier, "./s.js");
    assert_eq!(from_script.referrer, Referrer::Script(handed));
    let module = match agent
        .parse_module(
            &realm,
            Source::Utf8("import('./m.js');"),
            Some(Rc::clone(&module_defined)),
        )
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{other:?}"),
    };
    let read = agent.module_host_defined(&module).unwrap().unwrap();
    assert!(Rc::ptr_eq(&read, &module_defined));
    run_module(&mut agent, &realm, &module);
    let [from_module] = <[Seen; 1]>::try_from(seen(&mut agent)).ok().unwrap();
    let module_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&module))
        .unwrap()
        .unwrap();
    assert_eq!(from_module.referrer, Referrer::Module(module_ref));
    assert!(Rc::ptr_eq(
        from_module.referrer_defined.as_ref().unwrap(),
        &module_defined
    ));
    assert!(from_module.dynamic && from_module.host_defined.is_none());
}

/// HOST-65: `import()` in a script calls the hook with `Referrer::Script` of that script,
/// `is_dynamic()` true, `host_defined()` `None` and no attributes, from the script's own code,
/// from direct and indirect eval code, from the body of a `Function` and from an arrow made in
/// eval code. A function made by the script and the arrow made in its eval code keep the script
/// as their referrer when a second script calls them (GetActiveScriptOrModule reads the
/// component of the running context: the function's own).
#[test]
fn host_65_import_in_a_script_has_a_script_referrer_and_no_host_defined() {
    let (mut agent, realm) = agent();
    let first = "import('./a.js'); eval(\"import('./b.js')\"); (0, eval)(\"import('./c.js')\"); \
                 Function(\"return import('./d.js')\")(); \
                 var later = eval(\"() => import('./e.js')\"); later(); \
                 function own() { return import('./f.js'); }";
    let (one, two) = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let mut handed = Vec::new();
            for source in [first, "later(); own();"] {
                let Parsed::Parsed(script) =
                    cx.parse_script(realm, Source::Utf8(source), None).unwrap()
                else {
                    panic!("{source:?} did not parse");
                };
                cx.evaluate_script(script).unwrap().unwrap();
                handed.push(script);
            }
            (handed[0], handed[1])
        })
        .unwrap();
    assert_ne!(one, two);
    let seen = seen(&mut agent);
    let read: Vec<(&str, Referrer, bool, bool, usize)> = seen
        .iter()
        .map(|seen| {
            (
                seen.specifier.as_str(),
                seen.referrer,
                seen.dynamic,
                seen.host_defined.is_none(),
                seen.attributes,
            )
        })
        .collect();
    let script = Referrer::Script(one);
    assert_eq!(
        read,
        [
            ("./a.js", script, true, true, 0),
            ("./b.js", script, true, true, 0),
            ("./c.js", script, true, true, 0),
            ("./d.js", script, true, true, 0),
            ("./e.js", script, true, true, 0),
            ("./e.js", script, true, true, 0),
            ("./f.js", script, true, true, 0),
        ]
    );
}

/// The host function of HOST-66: with no script or module on the stack, it makes a function
/// with the `Function` constructor whose body calls `import('./f.js')` and calls it, then calls
/// the global `eval` (an indirect eval) with `import('./e.js')`.
fn import_from_the_host(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let root = cx.host_mut().state_mut::<Importer>().global.take().unwrap();
    let global = cx.get(&root).unwrap();
    cx.host_mut().state_mut::<Importer>().global = Some(root);
    let Value::Object(global) = global else {
        panic!("the global object is {global:?}");
    };
    let name =
        |cx: &mut Cx<'_, Scripted>, text: &str| PropertyKey::String(cx.new_string(text).unwrap());
    let key = name(cx, "Function");
    let constructor = cx.get_property(global, key).unwrap()?;
    let body = Value::String(cx.new_string("return import('./f.js')").unwrap());
    let made = cx.construct(constructor, &[body], None).unwrap()?;
    cx.call(made, Value::Undefined, &[]).unwrap()?;
    let key = name(cx, "eval");
    let eval = cx.get_property(global, key).unwrap()?;
    let code = Value::String(cx.new_string("import('./e.js')").unwrap());
    cx.call(eval, Value::Undefined, &[code]).unwrap()?;
    Ok(Value::Undefined)
}

/// HOST-66: `import()` evaluated by code a host function runs while no script or module is on
/// the stack (from `agent.call` of a function made by `new_host_function`): the body of a
/// `Function` it made and an indirect eval it called each call the hook with `Referrer::Realm`
/// of the current realm. The realm keeps its [[LoadedModules]]: the request finished with a
/// module fulfils its promise with the namespace, and the realm's request finished again with
/// another module is refused (HOST-63).
#[test]
fn host_66_import_from_a_host_function_without_a_script_has_a_realm_referrer() {
    let (mut agent, realm) = agent();
    let global = agent.global_object(&realm).unwrap();
    importer(&mut agent).global = Some(global);
    let function = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let f = cx
                .new_host_function(realm, "importer", 0, import_from_the_host, false, None)
                .unwrap()
                .unwrap();
            cx.root(Value::Object(f)).unwrap()
        })
        .unwrap();
    let undefined = agent
        .with_cx(&realm, |cx| cx.root(Value::Undefined).unwrap())
        .unwrap();
    let called = agent.call(&realm, &function, &undefined, &[]).unwrap();
    assert!(matches!(called, Outcome::Normal(_)), "{called:?}");
    let realm_ref = agent
        .with_cx(&realm, |cx| cx.realm_ref(&realm))
        .unwrap()
        .unwrap();
    let seen = seen(&mut agent);
    let read: Vec<(&str, Referrer, bool, bool)> = seen
        .iter()
        .map(|seen| {
            (
                seen.specifier.as_str(),
                seen.referrer,
                seen.dynamic,
                seen.host_defined.is_none(),
            )
        })
        .collect();
    let referrer = Referrer::Realm(realm_ref);
    assert_eq!(
        read,
        [
            ("./f.js", referrer, true, true),
            ("./e.js", referrer, true, true)
        ]
    );
    let [f, e] = <[LoadRequest; 2]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let loaded = module(&mut agent, &realm, "export var x = 'realm';");
    finish(&mut agent, f, &loaded);
    checkpoint(&mut agent);
    let other = module(&mut agent, &realm, "");
    let called = agent.call(&realm, &function, &undefined, &[]).unwrap();
    assert!(matches!(called, Outcome::Normal(_)), "{called:?}");
    let [f2, _e2] = <[LoadRequest; 2]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let refused = agent
        .finish_loading_imported_module(f2, Ok(&other))
        .err()
        .map(|error| error.error);
    assert_eq!(refused, Some(FinishErrorKind::ModuleMismatch));
    let thrown = agent
        .with_cx(&realm, |cx| cx.root(Value::Number(3.0)).unwrap())
        .unwrap();
    let finished = agent.finish_loading_imported_module(e, Err(&thrown));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// EvaluateImportCall, steps 6 to 10: the specifier and the options are evaluated first, then
/// the specifier's ToString; options that are not an Object, a `with` that throws or is not an
/// Object, an attribute value that is not a String, an `ownKeys` of the `with` object that
/// throws and a specifier whose ToString throws each reject the promise (a TypeError, or the
/// value thrown) and call no hook; the script itself completes normally.
#[test]
fn an_options_object_that_throws_rejects_and_calls_no_hook() {
    let (mut agent, realm) = agent();
    let source = "var log = []; var order = []; var ps = [\
        import('./a.js', { get with() { throw new RangeError('w'); } }),\
        import('./a.js', 1),\
        import('./a.js', { with: 1 }),\
        import('./a.js', { with: { type: 1 } }),\
        import({ toString() { throw new EvalError('s'); } }),\
        import('./a.js', { with: new Proxy({}, { ownKeys() { throw new URIError('k'); } }) }),\
        import({ toString() { order.push('specifier'); throw 7; } }, (order.push('options'), 1)),\
    ];\
    ps.forEach((p, i) => p.then(() => log.push(i + ' fulfilled'),\
        e => log.push(i + ' ' + (typeof e === 'object' ? e.name : e))));\
    order.join();";
    assert_eq!(text(&mut agent, &realm, source), "options,specifier");
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "0 RangeError,1 TypeError,2 TypeError,3 TypeError,4 EvalError,5 URIError,6 7"
    );
    assert!(specifiers(&mut agent).is_empty());
}

/// EvaluateImportCall, step 10.e: an attribute whose key the host does not support
/// (`SUPPORTED_IMPORT_ATTRIBUTES` of this host is empty) rejects the promise with a TypeError
/// and calls no hook (the draft's TypeError, `#sec-import-call-runtime-semantics-evaluation`;
/// the static form's is a SyntaxError, HOST-58). Options with no `with`, a `with` of
/// undefined and an empty `with` object call the hook with no attributes.
#[test]
fn an_unsupported_attribute_rejects_with_a_type_error() {
    let (mut agent, realm) = agent();
    let source = "var log = [];\
        import('./a.js', { with: { type: 'json' } })\
            .then(() => log.push('fulfilled'), e => log.push(e.name));\
        import('./b.js', {}); import('./c.js', { with: undefined }); import('./d.js', { with: {} });";
    run(&mut agent, &realm, source);
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "TypeError");
    let read: Vec<(String, usize)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.attributes))
        .collect();
    assert_eq!(
        read,
        [
            ("./b.js".to_string(), 0),
            ("./c.js".to_string(), 0),
            ("./d.js".to_string(), 0)
        ]
    );
}

/// ContinueDynamicImport: every failure rejects the promise with its error, and nothing
/// throws: a load finished with a thrown value (that value), a module whose graph's load fails
/// (the value the graph was rejected with), a module that does not link (the `SyntaxError` of
/// its import) and a module whose evaluation throws (its error).
#[test]
fn import_of_a_module_that_throws_rejects_with_its_error() {
    let (mut agent, realm) = agent();
    importer(&mut agent).inside = true;
    importer(&mut agent).keep = vec!["./thrown.js", "./missing.js"];
    importer(&mut agent).sources = vec![
        ("./graph.js", "import './missing.js';"),
        ("./unlinked.js", "import { nothing } from './empty.js';"),
        ("./empty.js", ""),
        (
            "./throws.js",
            "export let x = 1; throw new RangeError('evaluation');",
        ),
    ];
    let source = "var log = [];\
        for (const name of ['thrown', 'graph', 'unlinked', 'throws']) {\
            import('./' + name + '.js').then(() => log.push(name + ' fulfilled'),\
                e => log.push(name + ' ' + (typeof e === 'object' ? e.name : e)));\
        }";
    run(&mut agent, &realm, source);
    let kept = loads(&mut agent);
    let names: Vec<String> = kept
        .iter()
        .map(|request| String::from_utf16(request.specifier()).unwrap())
        .collect();
    assert_eq!(names, ["./thrown.js", "./missing.js"]);
    for (request, value) in kept.into_iter().zip([5.0, 6.0]) {
        let thrown = agent
            .with_cx(&realm, |cx| cx.root(Value::Number(value)).unwrap())
            .unwrap();
        let finished = agent.finish_loading_imported_module(request, Err(&thrown));
        assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    }
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "thrown 5,unlinked SyntaxError,graph 6,throws RangeError"
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// FinishLoadingImportedModule, step 1: a script's [[LoadedModules]] holds one module per
/// (specifier, attributes). Two `import()`s of one specifier call the hook twice (the draft's
/// EvaluateImportCall calls HostLoadImportedModule each time); finished with one module both
/// promises are fulfilled with one namespace object. A third request of the same specifier
/// finished with another module is refused with `ModuleMismatch` (HOST-63), and one of another
/// specifier is not.
#[test]
fn two_imports_of_one_specifier_share_one_module() {
    let (mut agent, realm) = agent();
    let source = "var log = [];\
        Promise.all([import('./a.js'), import('./a.js')])\
            .then(([one, two]) => log.push(one === two));\
        function more() { import('./a.js'); import('./b.js'); }";
    run(&mut agent, &realm, source);
    let [one, two] = <[LoadRequest; 2]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let shared = module(&mut agent, &realm, "export var x = 'a';");
    finish(&mut agent, one, &shared);
    finish(&mut agent, two, &shared);
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "true");
    run(&mut agent, &realm, "more();");
    let [three, four] = <[LoadRequest; 2]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let other = module(&mut agent, &realm, "export var x = 'other';");
    let refused = agent
        .finish_loading_imported_module(three, Ok(&other))
        .err()
        .map(|error| error.error);
    assert_eq!(refused, Some(FinishErrorKind::ModuleMismatch));
    finish(&mut agent, four, &other);
    assert_eq!(
        specifiers(&mut agent),
        ["./a.js", "./a.js", "./a.js", "./b.js"]
    );
}

/// The referrer of an `import()` in a module is the module, and its request uses the module's
/// [[LoadedModules]]: a request equal to one of the module's static requests (ModuleRequestsEqual)
/// finished with the module its static import loaded fulfils with that module's namespace, and
/// with another module is refused (HOST-63); a request of a specifier the module does not
/// import statically is kept per module too.
#[test]
fn import_inside_a_module_has_the_module_as_referrer() {
    let (mut agent, realm) = agent();
    let root = module(
        &mut agent,
        &realm,
        "import { x } from './b.js'; globalThis.got = [];\
         import('./b.js').then(ns => got.push(ns.x === x));\
         import('./b.js'); import('./c.js'); import('./c.js');",
    );
    let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
        panic!("load_requested_modules did not answer Normal");
    };
    let [b] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let module_b = module(&mut agent, &realm, "export var x = 'b';");
    finish(&mut agent, b, &module_b);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    assert!(matches!(agent.link(&root).unwrap(), Outcome::Normal(())));
    let evaluated = agent.evaluate_module(&root).unwrap();
    assert!(matches!(evaluated, Outcome::Normal(_)), "{evaluated:?}");
    let root_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&root))
        .unwrap()
        .unwrap();
    let read: Vec<(String, Referrer, bool)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer, seen.dynamic))
        .collect();
    let referrer = Referrer::Module(root_ref);
    assert_eq!(
        read,
        [
            ("./b.js".to_string(), referrer, false),
            ("./b.js".to_string(), referrer, true),
            ("./b.js".to_string(), referrer, true),
            ("./c.js".to_string(), referrer, true),
            ("./c.js".to_string(), referrer, true),
        ]
    );
    let [first, second, c1, c2] = <[LoadRequest; 4]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    finish(&mut agent, first, &module_b);
    let other = module(&mut agent, &realm, "export var x = 'other';");
    let refused = agent
        .finish_loading_imported_module(second, Ok(&other))
        .err()
        .map(|error| error.error);
    assert_eq!(refused, Some(FinishErrorKind::ModuleMismatch));
    let module_c = module(&mut agent, &realm, "");
    finish(&mut agent, c1, &module_c);
    let refused = agent
        .finish_loading_imported_module(c2, Ok(&other))
        .err()
        .map(|error| error.error);
    assert_eq!(refused, Some(FinishErrorKind::ModuleMismatch));
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "got.join()"), "true");
}

/// ContinueDynamicImport, steps 6.d to 6.f: the promise of an `import()` of a module with
/// top-level `await` settles after the module's evaluation: pending while the module waits on
/// a promise the test settles later, fulfilled with the namespace once its body completed.
#[test]
fn import_of_a_module_with_top_level_await_settles_after_it() {
    let (mut agent, realm) = agent();
    importer(&mut agent).inside = true;
    importer(&mut agent).sources = vec![(
        "./t.js",
        "globalThis.log.push('t starts'); export const v = await globalThis.gate; \
         globalThis.log.push('t done');",
    )];
    let source = "var log = []; var open; var gate = new Promise(r => { open = r; });\
        var p = import('./t.js').then(ns => log.push('ns ' + ns.v)); p";
    run(&mut agent, &realm, source);
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "t starts");
    run(&mut agent, &realm, "open(2);");
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "t starts,t done,ns 2"
    );
}

/// HOST-67 for `import()`: a request the host drops unfinished leaves the promise pending, also
/// after a collection and a checkpoint, and the agent alive.
#[test]
fn a_dropped_request_of_import_leaves_its_promise_pending() {
    let (mut agent, realm) = agent();
    importer(&mut agent).drop_all = true;
    let pending = run(&mut agent, &realm, "import('./a.js')");
    assert_eq!(specifiers(&mut agent), ["./a.js"]);
    assert!(loads(&mut agent).is_empty());
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    checkpoint(&mut agent);
    assert_eq!(promise(&mut agent, &realm, &pending), "Pending");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The search of a script's [[LoadedModules]] for the request of an `import()` spends a step
/// per entry it compares, before the hook call: one `import()` from a function of a script
/// that made `n` other requests spends exactly `n` steps more than with none.
#[test]
fn the_search_of_loaded_modules_spends_a_step_per_entry() {
    let mut spent = Vec::new();
    for n in [0_usize, 10, 20] {
        let (mut agent, realm) = agent();
        importer(&mut agent).drop_all = true;
        let made: String = (0..n).map(|i| format!("f('./{i}.js');")).collect();
        run(
            &mut agent,
            &realm,
            &format!("function f(s) {{ return import(s); }} {made}"),
        );
        run(&mut agent, &realm, "f('./last.js')");
        spent.push(agent.last_entry_steps().unwrap());
        assert_eq!(seen(&mut agent).len(), n + 1);
    }
    assert_eq!(
        [spent[1] - spent[0], spent[2] - spent[0]],
        [10, 20],
        "{spent:?}"
    );
}

/// ContinueDynamicImport, fulfilledClosure: the namespace is passed to the promise's resolve
/// function (`#sec-promise-resolve-functions`), so a namespace that exports a function `then`
/// settles the promise through it (NewPromiseResolveThenableJob), and one whose `then` is not
/// callable fulfils it with the namespace. The promise is made from the intrinsic
/// (`! NewPromiseCapability(%Promise%)`): a script that replaced `Promise` and
/// `Promise.prototype.then` changes nothing of it.
#[test]
fn a_namespace_that_exports_then_settles_through_the_resolve_steps() {
    let (mut agent, realm) = agent();
    importer(&mut agent).inside = true;
    importer(&mut agent).sources = vec![
        (
            "./then.js",
            "export function then(resolve) { resolve('through then'); }",
        ),
        ("./value.js", "export const then = 5;"),
        ("./other.js", "export const then = 6;"),
    ];
    let source = "var log = []; var proto = Promise.prototype; var then = proto.then;\
        var a = import('./then.js'); var b = import('./value.js');\
        Promise = function () { throw new Error('replaced'); };\
        proto.then = function () { throw new Error('replaced then'); };\
        var c = import('./other.js');\
        log.push(Object.getPrototypeOf(c) === proto);\
        proto.then = then;\
        a.then(v => log.push(v));\
        b.then(ns => log.push(typeof ns + ' ' + ns.then));\
        c.then(ns => log.push('c ' + ns.then));";
    run(&mut agent, &realm, source);
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "true,object 5,c 6,through then"
    );
}

/// The roots of the graph `G` (`./g1.js`, `./g2.js`) and the module an `import()` loads
/// (`./d.js`, which imports `./e.js`).
const WALK_SOURCES: [(&str, &str); 4] = [
    ("./g1.js", ""),
    ("./g2.js", ""),
    ("./d.js", "import './e.js'; export var d = 'd';"),
    ("./e.js", ""),
];

/// Loading never nests (HOST-59, `module/loading.rs`, "Walks do not nest"): an `import()`
/// request kept by the host and finished inside the hook of a graph's walk (the hook of
/// `./g1.js` of `G`) loads the imported module's graph in that walk, after the hook returns,
/// before `G`'s next request, at `reentry_depth` 0, 1 and 256: the hook calls are `./d.js`, then
/// `./g1.js`, `./e.js`, `./g2.js`, none inside another (a walk of `./d.js`'s graph inside the
/// hook of `./g1.js` would call the hook of `./e.js` there), and both graphs end alike: `G`'s
/// promise fulfilled, its first module and `./d.js` `Unlinked`. After a checkpoint the `import()`'s promise is fulfilled with
/// `./d.js`'s namespace at depth 1 and 256 (read through the host: at depth 0 a `then` called
/// by the script would itself be a re-entry past the bound); at depth 0 the evaluation of
/// `./d.js`, which linkAndEvaluate runs from a built-in function, is a re-entry past the bound,
/// and its error rejects the promise.
#[test]
fn an_import_finished_under_a_walk_is_left_to_that_walk_at_every_depth() {
    let mut ends = Vec::new();
    let mut logs = Vec::new();
    for reentry_depth in [0_u32, 1, 256] {
        let (mut agent, realm) = agent_with(Limits {
            reentry_depth,
            ..limits()
        });
        let state = importer(&mut agent);
        state.inside = true;
        state.keep = vec!["./d.js"];
        state.drain_on = Some("./g1.js");
        state.sources = WALK_SOURCES.to_vec();
        let import = run(&mut agent, &realm, "import('./d.js')");
        let root = module(&mut agent, &realm, "import './g1.js'; import './g2.js';");
        let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
            panic!("load_requested_modules did not answer Normal");
        };
        let calls: Vec<(String, usize)> = seen(&mut agent)
            .into_iter()
            .map(|seen| (seen.specifier, seen.depth))
            .collect();
        let settled = promise(&mut agent, &realm, &graph);
        let status = agent.module_status(&root).unwrap();
        let (_, d) = importer(&mut agent)
            .parsed
            .iter()
            .find(|(name, _)| name == "./d.js")
            .cloned()
            .unwrap();
        let d_status = agent
            .with_cx(&realm, |cx| cx.module_status(d))
            .unwrap()
            .unwrap();
        checkpoint(&mut agent);
        logs.push((reentry_depth, export_d(&mut agent, &realm, &import)));
        ends.push((reentry_depth, calls, settled, status, d_status));
    }
    for (reentry_depth, calls, settled, status, d_status) in &ends {
        assert_eq!(
            (calls.as_slice(), settled.as_str(), *status, *d_status),
            (
                [("./d.js", 0), ("./g1.js", 0), ("./e.js", 0), ("./g2.js", 0)]
                    .map(|(name, depth)| (name.to_string(), depth))
                    .as_slice(),
                "Fulfilled(Undefined)",
                ModuleStatus::Unlinked,
                ModuleStatus::Unlinked
            ),
            "reentry_depth {reentry_depth}"
        );
    }
    assert_eq!(
        logs,
        [
            (0, "Rejected(RangeError)".to_string()),
            (1, "d".to_string()),
            (256, "d".to_string())
        ]
    );
}

/// The export `d` of the namespace the promise `import` was fulfilled with, read through the
/// host, which calls no code; else the promise's state.
fn export_d(agent: &mut Agent<Scripted>, realm: &Realm, import: &Root) -> String {
    let PromiseState::Fulfilled(namespace) = agent.promise_state(import).unwrap() else {
        return promise(agent, realm, import);
    };
    agent
        .with_cx(realm, |cx| {
            let Value::Object(namespace) = cx.get(&namespace).unwrap() else {
                panic!("the namespace is not an object");
            };
            let key = PropertyKey::String(cx.new_string("d").unwrap());
            match cx.get_property(namespace, key).unwrap().unwrap() {
                Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
                other => format!("{other:?}"),
            }
        })
        .unwrap()
}

// A host with a module map, for the tests below.

/// The state of a host with a module map: it records every request and finishes it
/// inside the hook (unless `keep_all`) with the module its specifier names, parsed once and
/// handed out again for the same specifier, as a host with a module map does; a specifier with
/// no source is finished with the thrown value 13.
#[derive(Default)]
struct Mapped {
    seen: Vec<(String, Referrer)>,
    sources: Vec<(&'static str, &'static str)>,
    modules: Vec<(String, ModuleRef)>,
    notes: Vec<String>,
    kept: Vec<LoadRequest>,
    keep_all: bool,
    realm: Option<RealmRef>,
}

fn mapped_hook(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Mapped>();
    state.seen.push((specifier.clone(), request.referrer()));
    if state.keep_all {
        state.kept.push(request);
        return;
    }
    let realm = state.realm.unwrap();
    let source = state
        .sources
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, source)| *source);
    let cached = state
        .modules
        .iter()
        .rev()
        .find(|(name, _)| *name == specifier)
        .map(|(_, module)| *module);
    let cached = cached.filter(|module| cx.module_status(*module).is_ok());
    let answer = match (cached, source) {
        (Some(module), _) => cx.finish_loading_imported_module(request, Ok(module)),
        (None, Some(source)) => match cx.parse_module(realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(module)) => {
                cx.host_mut()
                    .state_mut::<Mapped>()
                    .modules
                    .push((specifier.clone(), module));
                cx.finish_loading_imported_module(request, Ok(module))
            }
            other => {
                let note = format!("{specifier}: parse {other:?}");
                cx.host_mut().state_mut::<Mapped>().notes.push(note);
                return;
            }
        },
        (None, None) => cx.finish_loading_imported_module(request, Err(Value::Number(13.0))),
    };
    let note = match answer {
        Ok(Ok(())) => format!("{specifier}: ok"),
        Ok(Err(abrupt)) => format!("{specifier}: {abrupt:?}"),
        Err(error) => format!("{specifier}: {:?}", error.error),
    };
    cx.host_mut().state_mut::<Mapped>().notes.push(note);
}

const MAPPED_HOOKS: Hooks = Hooks {
    host_load_imported_module: mapped_hook,
    ..Hooks::PROVIDED
};

fn mapped_agent(
    limits: Limits,
    sources: &[(&'static str, &'static str)],
) -> (Agent<Scripted>, Realm) {
    let state = Mapped {
        sources: sources.to_vec(),
        ..Mapped::default()
    };
    let mut agent = Agent::new(Scripted::new(state, MAPPED_HOOKS), limits, seeds()).unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let realm_ref = agent.with_cx(&realm, |cx| cx.realm_ref(&realm)).unwrap();
    mapped(&mut agent).realm = Some(realm_ref.unwrap());
    (agent, realm)
}

fn mapped(agent: &mut Agent<Scripted>) -> &mut Mapped {
    agent.host_mut().state_mut::<Mapped>()
}

/// Make a host function of `realm` with the steps `steps` its global `name`.
fn define(agent: &mut Agent<Scripted>, realm: &Realm, name: &str, steps: HostFn<Scripted>) {
    let global = agent.global_object(realm).unwrap();
    agent
        .with_cx(realm, |cx| {
            let home = cx.realm_ref(realm).unwrap();
            let function = cx
                .new_host_function(home, name, 1, steps, false, None)
                .unwrap()
                .unwrap();
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global is not an object");
            };
            let key = PropertyKey::String(cx.new_string(name).unwrap());
            cx.set(global, key, Value::Object(function), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
}

/// The steps per entry of the step sweeps.
const SWEEP_STEPS: u64 = 100_000;

/// `burn(left)`: charge the entry so that `left` steps less what it spent before are left.
fn burn(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let left = match call.args.first().copied() {
        Some(Value::Number(n)) => n as u64,
        _ => 0,
    };
    cx.charge_steps(SWEEP_STEPS - left)?;
    Ok(Value::Undefined)
}

/// The status of the module the host with a module map handed out last for `specifier`.
fn status_of(agent: &mut Agent<Scripted>, realm: &Realm, specifier: &str) -> Option<ModuleStatus> {
    let module = mapped(agent)
        .modules
        .iter()
        .rev()
        .find(|(name, _)| name == specifier)
        .map(|(_, module)| *module)?;
    agent
        .with_cx(realm, |cx| cx.module_status(module))
        .unwrap()
        .ok()
}

/// Charge host bytes until `room` bytes of the budget are left, after a collection.
fn leave_room(agent: &mut Agent<Scripted>, realm: &Realm, room: u64) -> HostBytes {
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let used = agent.heap_bytes().unwrap();
    let budget = limits().memory_bytes;
    agent
        .with_cx(realm, |cx| {
            cx.charge_host_bytes(budget - used - room).unwrap()
        })
        .unwrap()
}

/// The modules of the sweeps: one that imports another.
const SWEEP_SOURCES: [(&str, &str); 2] = [
    ("./a.js", "import './b.js'; export var x = 1;"),
    ("./b.js", "export var y = 2;"),
];

/// Whether a terminated evaluation left `./a.js` or `./b.js` `evaluating` (HOST-74), after
/// which an `import()` of `./a.js` stays pending.
fn evaluation_ended(agent: &mut Agent<Scripted>, realm: &Realm) -> bool {
    [
        status_of(agent, realm, "./a.js"),
        status_of(agent, realm, "./b.js"),
    ]
    .contains(&Some(ModuleStatus::Evaluating))
}

/// HostEnqueuePromiseJob (`#sec-hostenqueuepromisejob`): "Let scriptOrModule be
/// GetActiveScriptOrModule() at the time HostEnqueuePromiseJob is invoked ... scriptOrModule is
/// the active script or module at the time of job's invocation"; `engine.md`, "Queued jobs": the
/// entry keeps it and "the job makes [it] active again". `eval` called by a job directly makes
/// an eval context whose ScriptOrModule is the built-in's, null (PerformEval, BuiltinCallOrConstruct
/// step 7), so GetActiveScriptOrModule answers the job's: the script that called `then`. The
/// same for a function the `Function` constructor makes in a job (its [[ScriptOrModule]] is
/// GetActiveScriptOrModule() then) and a job calls.
#[test]
fn a_promise_job_makes_the_script_that_queued_it_active() {
    let (mut agent, realm) = agent();
    let source = "Promise.resolve(\"import('./j.js')\").then(eval);\
        Promise.resolve(\"return import('./k.js')\").then(Function)\
            .then(f => { Promise.resolve().then(f); });";
    let handed: ScriptRef = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let Parsed::Parsed(script) =
                cx.parse_script(realm, Source::Utf8(source), None).unwrap()
            else {
                panic!("the script did not parse");
            };
            cx.evaluate_script(script).unwrap().unwrap();
            script
        })
        .unwrap();
    checkpoint(&mut agent);
    let read: Vec<(String, Referrer)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    let script = Referrer::Script(handed);
    assert_eq!(
        read,
        [
            ("./j.js".to_string(), script),
            ("./k.js".to_string(), script)
        ]
    );
}

/// A Script Record's [[LoadedModules]] is the script's (`#sec-script-records`) and goes with
/// it. Twenty-two scripts each run `import('./x.js')` and are then held by nothing and
/// collected: the `import()` of the last spends the steps of the second's, and the bytes after
/// its collection are those after the second's.
#[test]
fn scripts_collected_leave_no_loaded_modules_behind() {
    let (mut agent, realm) = agent();
    importer(&mut agent).drop_all = true;
    let mut steps = Vec::new();
    let mut bytes = Vec::new();
    for _ in 0..22 {
        run(&mut agent, &realm, "import('./x.js'); 0");
        steps.push(agent.last_entry_steps().unwrap());
        let collected = agent.collect().unwrap();
        assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
        bytes.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(seen(&mut agent).len(), 22);
    assert_eq!(
        (steps[21] - steps[1], bytes[21] as i64 - bytes[1] as i64),
        (0, 0),
        "steps {steps:?} bytes {bytes:?}"
    );
}

/// One specifier from two scripts is two requests, each finished with a module of its own; a
/// script made after another was collected (in the freed slot or not) gets no module of the
/// other; a request refused with `ModuleMismatch` comes back in the error, and finished with
/// the module kept it fulfils its promise.
#[test]
fn one_specifier_from_scripts_is_kept_per_script() {
    let (mut agent, realm) = agent();
    run(
        &mut agent,
        &realm,
        "var log = []; function again() { return import('./a.js'); } \
         import('./a.js').then(ns => log.push('first ' + ns.x)); 0",
    );
    let [one] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let kept = module(&mut agent, &realm, "export var x = 'one';");
    finish(&mut agent, one, &kept);
    run(
        &mut agent,
        &realm,
        "import('./a.js').then(ns => log.push('second ' + ns.x)); 0",
    );
    let [two] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let other = module(&mut agent, &realm, "export var x = 'two';");
    finish(&mut agent, two, &other);
    for round in 0..3 {
        run(
            &mut agent,
            &realm,
            "import('./a.js').then(ns => log.push(ns.x)); 0",
        );
        let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
            .ok()
            .unwrap();
        let source = format!("export var x = 'r{round}';");
        let fresh = module(&mut agent, &realm, &source);
        finish(&mut agent, request, &fresh);
        drop(fresh);
        let collected = agent.collect().unwrap();
        assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    }
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "first one,second two,r0,r1,r2"
    );
    run(
        &mut agent,
        &realm,
        "again().then(ns => log.push('again ' + ns.x)); 0",
    );
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let refused = agent
        .finish_loading_imported_module(request, Ok(&other))
        .err()
        .unwrap();
    assert_eq!(refused.error, FinishErrorKind::ModuleMismatch);
    finish(&mut agent, refused.request, &kept);
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "first one,second two,r0,r1,r2,again one"
    );
}

/// fulfilledClosure passes the namespace to the resolve steps: a `then` the namespace exports is
/// called once, in a job, with the namespace as `this` and two functions; the first call of
/// either settles the promise and later calls change nothing; a `then` that throws rejects it
/// with the value thrown.
#[test]
fn a_then_export_is_called_once_in_a_job_with_two_functions() {
    let (mut agent, realm) = mapped_agent(
        limits(),
        &[
            (
                "./t.js",
                "export function then(a, b) { globalThis.calls.push(typeof a + ' ' + typeof b \
                 + ' ' + Object.prototype.toString.call(this)); a('first'); b('second'); \
                 a('third'); }",
            ),
            ("./bad.js", "export function then() { throw 9; }"),
        ],
    );
    let source = "var calls = []; var log = [];\
        import('./t.js').then(v => log.push('t ' + v), e => log.push('t error ' + e));\
        import('./bad.js').then(v => log.push('bad fulfilled'), e => log.push('bad ' + e));\
        String(calls.length)";
    assert_eq!(text(&mut agent, &realm, source), "0");
    checkpoint(&mut agent);
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "calls.join('|') + ';' + log.sort().join()"
        ),
        "function function [object Module];bad 9,t first"
    );
}

/// EvaluateImportCall, steps 8 to 11 with Proxies: the specifier's ToString, then `Get(options,
/// "with")` (the `get` trap), then EnumerableOwnProperties of the `with` object: `ownKeys`, and
/// for each String key `getOwnPropertyDescriptor` and, when enumerable, `get` (no trap for the
/// Symbol key, no `get` for the key that is not enumerable); then the unsupported keys reject
/// with a TypeError and no hook is called. A getter of the `with` object that throws rejects
/// with its value.
#[test]
fn proxies_as_options_and_with_object_see_the_draft_order() {
    let (mut agent, realm) = agent();
    let source = "var log = [];\
        var target = { b: 'x', a: 'y' };\
        Object.defineProperty(target, 'c', { value: 'v', enumerable: false });\
        target[Symbol('s')] = 'z';\
        var attrs = new Proxy(target, {\
            ownKeys(t) { log.push('ownKeys'); return Reflect.ownKeys(t); },\
            getOwnPropertyDescriptor(t, k) { log.push('gopd ' + String(k));\
                return Reflect.getOwnPropertyDescriptor(t, k); },\
            get(t, k, r) { log.push('get ' + String(k)); return Reflect.get(t, k, r); },\
        });\
        var options = new Proxy({ with: attrs }, {\
            get(t, k, r) { log.push('options get ' + String(k)); return Reflect.get(t, k, r); },\
            has(t, k) { log.push('options has ' + String(k)); return Reflect.has(t, k); },\
        });\
        var specifier = { toString() { log.push('toString'); return './p.js'; } };\
        import(specifier, options).then(() => log.push('fulfilled'), e => log.push(e.constructor.name));\
        import('./q.js', { with: { get type() { throw new SyntaxError('getter'); } } })\
            .then(() => log.push('q fulfilled'), e => log.push('q ' + e.message));\
        log.join()";
    assert_eq!(
        text(&mut agent, &realm, source),
        "toString,options get with,ownKeys,gopd b,get b,gopd a,get a,gopd c"
    );
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.slice(8).join()"),
        "TypeError,q getter"
    );
    assert!(specifiers(&mut agent).is_empty());
}

/// `import()` of a module from its own top level, without and with `await` (the second waits on
/// itself: both promises stay pending, nothing faults); of a module whose evaluation threw (the
/// same error object every time, a third `import()` of it later by the same script too: the
/// script keeps the module in its [[LoadedModules]], where a later script is another referrer,
/// which a host may give another module); of a module that does not link,
/// twice (each a SyntaxError); of a module whose static import is finished with a thrown value.
#[test]
fn imports_of_a_module_from_itself_and_of_one_that_threw() {
    let (mut agent, realm) = mapped_agent(
        limits(),
        &[
            (
                "./self.js",
                "globalThis.log.push('self'); export var x = 1;\
                 import('./self.js').then(ns => globalThis.log.push('again ' + ns.x));",
            ),
            (
                "./tla.js",
                "globalThis.log.push('tla'); await import('./tla.js'); globalThis.log.push('never');",
            ),
            ("./throws.js", "throw new RangeError('once');"),
            ("./badlink.js", "import { nope } from './empty.js';"),
            ("./empty.js", ""),
            ("./needs.js", "import './missing.js';"),
        ],
    );
    let source = "var log = []; var errors = [];\
        function again() { return import('./throws.js').catch(e => { errors.push(e); }); }\
        import('./self.js').then(ns => log.push('outer ' + ns.x));\
        import('./tla.js').then(() => log.push('tla fulfilled'), e => log.push('tla ' + e));\
        Promise.allSettled([import('./throws.js'), import('./throws.js')])\
            .then(rs => { errors.push(rs[0].reason, rs[1].reason); });\
        Promise.allSettled([import('./badlink.js'), import('./badlink.js')])\
            .then(rs => log.push(rs.map(r => r.status + ' ' + r.reason.name).join()));\
        import('./needs.js').then(() => log.push('needs fulfilled'), e => log.push('needs ' + e));\
        0";
    run(&mut agent, &realm, source);
    checkpoint(&mut agent);
    run(&mut agent, &realm, "again(); 0");
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.sort().join('|')"),
        "again 1|needs 13|outer 1|rejected SyntaxError,rejected SyntaxError|self|tla"
    );
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "String(errors.length === 3 && errors[0] === errors[1] && errors[1] === errors[2] \
             && errors[0] instanceof RangeError)"
        ),
        "true"
    );
    assert_eq!(
        (
            status_of(&mut agent, &realm, "./self.js"),
            status_of(&mut agent, &realm, "./tla.js")
        ),
        (
            Some(ModuleStatus::Evaluated),
            Some(ModuleStatus::EvaluatingAsync)
        )
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// An `import()` the test keeps only the promise of, and the host only the request of,
/// collected between the hook and the finish, fulfils; then the module only the
/// [[LoadedModules]] of a script hold outlives a collection: the script's next `import()` of
/// the specifier is finished with it (a module the collector freed would be stale here, and a
/// fresh one refused with `ModuleMismatch`).
#[test]
fn a_collection_between_the_hook_and_the_finish_keeps_what_the_import_needs() {
    let (mut agent, realm) = mapped_agent(limits(), &[("./a.js", "export var x = 'a';")]);
    mapped(&mut agent).keep_all = true;
    let pending = run(&mut agent, &realm, "import('./a.js')");
    run(
        &mut agent,
        &realm,
        "var log = []; function again() { return import('./a.js').then(ns => log.push(ns.x)); } \
         again(); 0",
    );
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    let [first, second] =
        <[LoadRequest; 2]>::try_from(std::mem::take(&mut mapped(&mut agent).kept))
            .ok()
            .unwrap();
    let loaded = module(&mut agent, &realm, "export var x = 'a';");
    let module_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&loaded))
        .unwrap()
        .unwrap();
    finish(&mut agent, first, &loaded);
    finish(&mut agent, second, &loaded);
    drop(loaded);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    checkpoint(&mut agent);
    assert!(
        promise(&mut agent, &realm, &pending).starts_with("Fulfilled("),
        "{}",
        promise(&mut agent, &realm, &pending)
    );
    drop(pending);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "a");
    let state = mapped(&mut agent);
    state.keep_all = false;
    state.modules.push(("./a.js".to_string(), module_ref));
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    run(&mut agent, &realm, "again(); 0");
    checkpoint(&mut agent);
    assert_eq!(mapped(&mut agent).notes, ["./a.js: ok"]);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "a,a");
}

/// A step budget that ends a run at each point of an `import()` of a module with one static
/// import, finished inside the hook: in the script's entry (`burn(n); f()`), and in the
/// checkpoint that links and evaluates it (a job before its jobs burns), each on a fresh agent.
/// Every run that ends, ends in `StepBudget` with the agent alive and every finish answered
/// `ok` or the termination; the next `import()` of the same request, with the budget whole,
/// fulfils, unless a terminated evaluation left a module `evaluating` (HOST-74). Stride 1 in the
/// default mode, 13 with a collection at every safe point.
#[test]
fn a_step_budget_ended_at_each_point_of_an_import_leaves_it_usable() {
    let stride = if cfg!(feature = "collect-every-safe-point") {
        13
    } else {
        1
    };
    for in_checkpoint in [false, true] {
        let mut ended = 0;
        let mut done = false;
        for left in (0..20_000u64).step_by(stride) {
            let context = format!("in checkpoint {in_checkpoint}, {left} steps left");
            let (mut agent, realm) = mapped_agent(
                Limits {
                    steps_per_entry: SWEEP_STEPS,
                    ..limits()
                },
                &SWEEP_SOURCES,
            );
            define(&mut agent, &realm, "burn", burn);
            run(
                &mut agent,
                &realm,
                "var got = []; function f() { return import('./a.js').then(ns => got.push(ns.x)); }",
            );
            let source = if in_checkpoint {
                format!("Promise.resolve().then(() => burn({left})); f(); 0")
            } else {
                format!("burn({left}); f(); 0")
            };
            let ran = script(&mut agent, &realm, &source);
            let answer = agent.evaluate_script(&ran).unwrap();
            let report = agent.perform_microtask_checkpoint().unwrap();
            let got = text(&mut agent, &realm, "got.join()");
            if matches!(answer, Outcome::Normal(_))
                && matches!(report, Outcome::Normal(_))
                && got == "1"
            {
                done = true;
                break;
            }
            assert!(
                matches!(
                    answer,
                    Outcome::Normal(_) | Outcome::Terminated(Termination::StepBudget)
                ),
                "{context}: {answer:?}"
            );
            assert!(
                matches!(
                    report,
                    Outcome::Normal(_) | Outcome::Terminated(Termination::StepBudget)
                ),
                "{context}: {report:?}"
            );
            assert_eq!(agent.state(), AgentState::Alive, "{context}");
            ended += 1;
            run(&mut agent, &realm, "f(); 0");
            checkpoint(&mut agent);
            let again = text(&mut agent, &realm, "got.join()");
            let notes = mapped(&mut agent).notes.clone();
            assert!(
                notes
                    .iter()
                    .all(|note| note.ends_with(": ok") || note.ends_with("Terminated(StepBudget)")),
                "{context}: {notes:?}"
            );
            assert!(
                again.contains('1') || evaluation_ended(&mut agent, &realm),
                "{context}: got {again:?}, a {:?}, b {:?}, notes {notes:?}",
                status_of(&mut agent, &realm, "./a.js"),
                status_of(&mut agent, &realm, "./b.js"),
            );
        }
        assert!(
            done && ended * stride > 10,
            "in checkpoint {in_checkpoint}: {ended} ended"
        );
    }
}

/// The memory budget at rooms over the whole `import()` of `SWEEP_SOURCES` (the script's
/// entry and the checkpoint), on one agent, at a stride of 127 bytes (1,021 with a collection at
/// every safe point): every run that ends, ends in `MemoryBudget` with the agent alive; the
/// first room at which both complete fulfils, unless a terminated evaluation left a module
/// `evaluating` (HOST-74); with the room back the next `import()` fulfils.
#[test]
fn the_memory_budget_at_each_room_of_an_import_ends_it_cleanly() {
    let stride = if cfg!(feature = "collect-every-safe-point") {
        1_021
    } else {
        127
    };
    let (mut agent, realm) = mapped_agent(limits(), &SWEEP_SOURCES);
    run(
        &mut agent,
        &realm,
        "var got = []; function f() { return import('./a.js').then(ns => got.push(ns.x)); }",
    );
    let mut ended = 0;
    let mut room = 0;
    loop {
        assert!(
            room < 1 << 20,
            "no room completed the import; {ended} ended"
        );
        let context = format!("{room} bytes of room");
        let ran = script(&mut agent, &realm, "f(); 0");
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.evaluate_script(&ran).unwrap();
        let report = agent.perform_microtask_checkpoint().unwrap();
        drop(eaten);
        // A dropped `HostBytes` is credited after the next sweep.
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert!(
            matches!(
                answer,
                Outcome::Normal(_) | Outcome::Terminated(Termination::MemoryBudget)
            ),
            "{context}: {answer:?}"
        );
        assert!(
            matches!(
                report,
                Outcome::Normal(_) | Outcome::Terminated(Termination::MemoryBudget)
            ),
            "{context}: {report:?}"
        );
        assert_eq!(agent.state(), AgentState::Alive, "{context}");
        let notes = mapped(&mut agent).notes.clone();
        assert!(
            notes
                .iter()
                .all(|note| note.ends_with(": ok") || note.contains("MemoryBudget")),
            "{context}: {notes:?}"
        );
        if matches!(answer, Outcome::Normal(_)) && matches!(report, Outcome::Normal(_)) {
            let got = text(&mut agent, &realm, "got.join()");
            if got.contains('1') || evaluation_ended(&mut agent, &realm) {
                break;
            }
        }
        ended += 1;
        room += stride;
    }
    run(&mut agent, &realm, "f(); 0");
    checkpoint(&mut agent);
    let got = text(&mut agent, &realm, "got.join()");
    assert!(
        got.contains('1') || evaluation_ended(&mut agent, &realm),
        "got {got:?} after {ended} ended"
    );
    assert!(ended > 3, "{ended} ended");
}

/// GetActiveScriptOrModule over frames of a script and of a module that call each other: a
/// script's function called from a module's body (the script); from a later script, a module's
/// arrow, a `Function` made in the module, the arrow called by `Array.prototype.map`, the
/// `Function` called by `JSON.stringify` as `toJSON`, a module's generator resumed by the
/// script, direct and indirect eval in the module's functions, and a module's async function
/// after an `await` (each the module). A request of a script finished with a module of another
/// realm fulfils with that module's namespace.
#[test]
fn the_referrer_follows_the_running_code_between_a_script_and_a_module() {
    let (mut agent, realm) = agent();
    let first: ScriptRef = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let source = "globalThis.fromScript = () => import('./s1.js');";
            let Parsed::Parsed(script) =
                cx.parse_script(realm, Source::Utf8(source), None).unwrap()
            else {
                panic!("the script did not parse");
            };
            cx.evaluate_script(script).unwrap().unwrap();
            script
        })
        .unwrap();
    let body = module(
        &mut agent,
        &realm,
        "globalThis.fromModule = () => import('./m1.js');\
         globalThis.made = Function(\"return import('./m2.js')\");\
         globalThis.gen = (function* () { yield 0; yield import('./g.js'); })();\
         globalThis.evalIn = s => eval(s);\
         globalThis.indirect = s => (0, eval)(s);\
         globalThis.later = async () => { await 0; return import('./a2.js'); };\
         fromScript();",
    );
    run_module(&mut agent, &realm, &body);
    let body_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&body))
        .unwrap()
        .unwrap();
    run(
        &mut agent,
        &realm,
        "fromModule(); made(); [0].map(fromModule); JSON.stringify({ toJSON: made });\
         gen.next(); gen.next(); evalIn(\"import('./e.js')\"); indirect(\"import('./i.js')\");\
         later(); 0",
    );
    checkpoint(&mut agent);
    let read: Vec<(String, Referrer)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    let script = Referrer::Script(first);
    let module_referrer = Referrer::Module(body_ref);
    let expected: Vec<(String, Referrer)> = [
        ("./s1.js", script),
        ("./m1.js", module_referrer),
        ("./m2.js", module_referrer),
        ("./m1.js", module_referrer),
        ("./m2.js", module_referrer),
        ("./g.js", module_referrer),
        ("./e.js", module_referrer),
        ("./i.js", module_referrer),
        ("./a2.js", module_referrer),
    ]
    .map(|(name, referrer)| (name.to_string(), referrer))
    .to_vec();
    assert_eq!(read, expected);
    loads(&mut agent);
    let other = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let pending = run(&mut agent, &realm, "import('./other.js')");
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let foreign = module(&mut agent, &other, "export var x = 'other realm';");
    finish(&mut agent, request, &foreign);
    checkpoint(&mut agent);
    let PromiseState::Fulfilled(namespace) = agent.promise_state(&pending).unwrap() else {
        panic!("{}", promise(&mut agent, &realm, &pending));
    };
    let x = agent
        .with_cx(&realm, |cx| {
            let Value::Object(namespace) = cx.get(&namespace).unwrap() else {
                panic!("the namespace is not an object");
            };
            let key = PropertyKey::String(cx.new_string("x").unwrap());
            match cx.get_property(namespace, key).unwrap().unwrap() {
                Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
                other => format!("{other:?}"),
            }
        })
        .unwrap();
    assert_eq!(x, "other realm");
}

/// The script a record of eval code keeps as `active` is kept with it: an arrow made by eval
/// code of a script that declares no function, the script then held by nothing but that
/// record, has the script as its referrer after a collection.
#[test]
fn the_script_eval_code_keeps_as_active_outlives_a_collection() {
    let (mut agent, realm) = agent();
    let handed: ScriptRef = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let source = "globalThis.later = eval(\"() => import('./x.js')\"); 0";
            let Parsed::Parsed(script) =
                cx.parse_script(realm, Source::Utf8(source), None).unwrap()
            else {
                panic!("the script did not parse");
            };
            cx.evaluate_script(script).unwrap().unwrap();
            script
        })
        .unwrap();
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    run(&mut agent, &realm, "later(); 0");
    let read: Vec<(String, Referrer)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    assert_eq!(read, [("./x.js".to_string(), Referrer::Script(handed))]);
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The module a closure of ContinueDynamicImport holds is kept by the closure: a module's
/// `import()` of its own static request, the module then held by nothing (its root dropped,
/// the promise kept on the global), collected between the linkAndEvaluate job and the
/// fulfilledClosure job (with a collection at every safe point), fulfils with the namespace.
#[test]
fn the_closure_keeps_its_module_when_the_referrer_is_gone() {
    let (mut agent, realm) = mapped_agent(limits(), &[("./dep.js", "export var d = 'dep';")]);
    let root = module(
        &mut agent,
        &realm,
        "import { d } from './dep.js'; globalThis.p = import('./dep.js');",
    );
    let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
        panic!("load_requested_modules did not answer Normal");
    };
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    drop(graph);
    assert!(matches!(agent.link(&root).unwrap(), Outcome::Normal(())));
    let evaluated = agent.evaluate_module(&root).unwrap();
    assert!(matches!(evaluated, Outcome::Normal(_)), "{evaluated:?}");
    drop(evaluated);
    drop(root);
    checkpoint(&mut agent);
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "var got; p.then(ns => { got = ns.d; }); 'x'"
        ),
        "x"
    );
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "got"), "dep");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The host function of `the_active_walk_spends_a_step_per_frame_passed`: with no
/// script or module on the stack, it makes `g` and `h` with the `Function` constructor (no
/// ScriptOrModule) and puts them on the global: `g(n)` calls itself `n` times and then
/// `import('./w.js')`, `h(n)` the same with `0` in place of the `import()`.
fn make_walkers(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let root = cx.host_mut().state_mut::<Importer>().global.take().unwrap();
    let global = cx.get(&root).unwrap();
    cx.host_mut().state_mut::<Importer>().global = Some(root);
    let Value::Object(global) = global else {
        panic!("the global object is {global:?}");
    };
    let name =
        |cx: &mut Cx<'_, Scripted>, text: &str| PropertyKey::String(cx.new_string(text).unwrap());
    let key = name(cx, "Function");
    let constructor = cx.get_property(global, key).unwrap()?;
    for (fname, body) in [
        ("g", "return n ? g(n - 1) : import('./w.js')"),
        ("h", "return n ? h(n - 1) : 0"),
    ] {
        let parameter = Value::String(cx.new_string("n").unwrap());
        let body = Value::String(cx.new_string(body).unwrap());
        let made = cx
            .construct(constructor, &[parameter, body], None)
            .unwrap()?;
        let key = name(cx, fname);
        cx.set(global, key, made, true).unwrap()?;
    }
    Ok(Value::Undefined)
}

/// GetActiveScriptOrModule spends a step per frame it passes over (the module documentation
/// of `module/dynamic.rs`, "The referrer"): `g`, made by the `Function` constructor with no
/// script or module on the stack, nested 20 deep before its `import()`, spends 20 steps more
/// than nested 0 deep, beyond what the same nesting costs `h`, which makes no `import()`; the
/// referrer is the script below them.
#[test]
fn the_active_walk_spends_a_step_per_frame_passed() {
    let (mut agent, realm) = agent();
    importer(&mut agent).drop_all = true;
    let global = agent.global_object(&realm).unwrap();
    importer(&mut agent).global = Some(global);
    let function = agent
        .with_cx(&realm, |cx| {
            let realm = cx.realm_ref(&realm).unwrap();
            let f = cx
                .new_host_function(realm, "make", 0, make_walkers, false, None)
                .unwrap()
                .unwrap();
            cx.root(Value::Object(f)).unwrap()
        })
        .unwrap();
    let undefined = agent
        .with_cx(&realm, |cx| cx.root(Value::Undefined).unwrap())
        .unwrap();
    let called = agent.call(&realm, &function, &undefined, &[]).unwrap();
    assert!(matches!(called, Outcome::Normal(_)), "{called:?}");
    // One script below every walk (so one entry of [[LoadedModules]], made by the first call).
    run(
        &mut agent,
        &realm,
        "function w(n) { return g(n); } function v(n) { return h(n); } w(0); 0",
    );
    let mut spent = Vec::new();
    for source in ["w(0); 0", "w(20); 0", "v(0); 0", "v(20); 0"] {
        run(&mut agent, &realm, source);
        spent.push(agent.last_entry_steps().unwrap());
    }
    let referrers: Vec<bool> = seen(&mut agent)
        .iter()
        .map(|seen| matches!(seen.referrer, Referrer::Script(_)))
        .collect();
    assert_eq!(referrers, [true, true, true]);
    assert_eq!(
        (spent[1] - spent[0]) - (spent[3] - spent[2]),
        20,
        "{spent:?}"
    );
}

/// The script `source`, parsed and evaluated in one `with_cx`: the `ScriptRef` it was handed
/// out as.
fn run_ref(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> ScriptRef {
    agent
        .with_cx(realm, |cx| {
            let realm = cx.realm_ref(realm).unwrap();
            let Parsed::Parsed(script) =
                cx.parse_script(realm, Source::Utf8(source), None).unwrap()
            else {
                panic!("{source:?} did not parse");
            };
            cx.evaluate_script(script).unwrap().unwrap();
            script
        })
        .unwrap()
}

/// `callIt(f)`: calls `f` with the text of an `import()`, from no frame.
fn call_it(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let function = call.args.first().copied().unwrap_or(Value::Undefined);
    let text = Value::String(cx.new_string("import('./c.js')").unwrap());
    cx.call(function, Value::Undefined, &[text]).unwrap()
}

/// `drain()`: a microtask checkpoint inside the running script.
fn drain(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    cx.perform_microtask_checkpoint()?;
    Ok(Value::Undefined)
}

/// The ScriptOrModule component of a promise job (HostEnqueuePromiseJob,
/// `#sec-hostenqueuepromisejob`) is GetActiveScriptOrModule at its enqueue, and the job makes it
/// active again: a job queued by a job that runs no frame (`then(String)` resolving the promise
/// `then(eval)` waits on) keeps the script that queued the first; a host function a job calls
/// (`callIt`) that calls `eval` sees the job's script; a host microtask has none, so its `eval`
/// has the realm; and a job run by a checkpoint a later script asks for inside its run
/// (`drain()`) has the script that queued it, not the one below the checkpoint.
#[test]
fn the_active_script_of_a_job_is_the_one_active_at_its_enqueue() {
    let (mut agent, realm) = agent();
    define(&mut agent, &realm, "callIt", call_it);
    define(&mut agent, &realm, "drain", drain);
    let first = run_ref(
        &mut agent,
        &realm,
        "Promise.resolve(\"import('./q.js')\").then(String).then(eval);\
         Promise.resolve(eval).then(callIt); 0",
    );
    checkpoint(&mut agent);
    let eval = run(&mut agent, &realm, "eval");
    agent
        .queue_microtask(
            &realm,
            Box::new(move |cx: &mut Cx<'_, Scripted>| {
                let function = cx.get(&eval).unwrap();
                let text = Value::String(cx.new_string("import('./h.js')").unwrap());
                cx.call(function, Value::Undefined, &[text])
                    .unwrap()
                    .unwrap();
            }),
        )
        .unwrap();
    checkpoint(&mut agent);
    let queued = run_ref(
        &mut agent,
        &realm,
        "Promise.resolve(\"import('./d.js')\").then(eval); 0",
    );
    run(&mut agent, &realm, "drain(); 0");
    let realm_ref = importer(&mut agent).realm.unwrap();
    let read: Vec<(String, Referrer)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    let expected: Vec<(String, Referrer)> = [
        ("./c.js", Referrer::Script(first)),
        ("./q.js", Referrer::Script(first)),
        ("./h.js", Referrer::Realm(realm_ref)),
        ("./d.js", Referrer::Script(queued)),
    ]
    .map(|(name, referrer)| (name.to_string(), referrer))
    .to_vec();
    assert_eq!(read, expected);
}

/// A script held by nothing but the request of its `import()` that the hook kept, and a module
/// likewise, outlive a collection made before the finish: the request keeps its referrer, so
/// the finish answers `Normal(())` and the promise fulfils with the namespace.
#[test]
fn a_referrer_held_only_by_its_pending_request_outlives_a_collection() {
    let (mut agent, realm) = agent();
    let from_script = run(&mut agent, &realm, "import('./s.js')");
    let body = module(&mut agent, &realm, "globalThis.p = import('./m.js');");
    run_module(&mut agent, &realm, &body);
    drop(body);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    let [script_request, module_request] = <[LoadRequest; 2]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    assert!(matches!(script_request.referrer(), Referrer::Script(_)));
    assert!(matches!(module_request.referrer(), Referrer::Module(_)));
    let s = module(&mut agent, &realm, "export var x = 's';");
    let m = module(&mut agent, &realm, "export var x = 'm';");
    finish(&mut agent, script_request, &s);
    finish(&mut agent, module_request, &m);
    drop((s, m));
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    checkpoint(&mut agent);
    assert!(
        promise(&mut agent, &realm, &from_script).starts_with("Fulfilled("),
        "{}",
        promise(&mut agent, &realm, &from_script)
    );
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "var got; p.then(ns => { got = ns.x; }); 'x'"
        ),
        "x"
    );
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "got"), "m");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A module that holds a function of the script that imported it reaches that script, whose
/// [[LoadedModules]] holds the module: once nothing else holds either, a collection frees both.
/// Twenty-two scripts each import `./m.js` and hand it an arrow of their own; the host's map
/// keeps a `ModuleRef`, which holds nothing, and parses the module again when the one it holds
/// is gone, so each script after a collection gets a fresh module.
#[test]
fn a_module_that_holds_a_function_of_its_importer_is_freed_with_it() {
    let (mut agent, realm) = mapped_agent(
        limits(),
        &[("./m.js", "var held; export function keep(f) { held = f; }")],
    );
    let mut bytes = Vec::new();
    for _ in 0..22 {
        run(
            &mut agent,
            &realm,
            "import('./m.js').then(ns => ns.keep(() => 0)); 0",
        );
        checkpoint(&mut agent);
        let collected = agent.collect().unwrap();
        assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
        bytes.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(mapped(&mut agent).modules.len(), 22);
    assert_eq!(bytes[21], bytes[1], "{bytes:?}");
}

/// The referrers the hook was handed, with their specifiers, sorted by specifier.
fn sorted_referrers(agent: &mut Agent<Scripted>) -> Vec<(String, Referrer)> {
    let mut read: Vec<(String, Referrer)> = seen(agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    read.sort_by(|a, b| a.0.cmp(&b.0));
    read
}

/// HostEnqueuePromiseJob keeps GetActiveScriptOrModule at the enqueue for jobs queued by a
/// module, by eval code of a script and of a module (whose ScriptOrModule is the code's that
/// ran `eval`), by an async function resumed after `await` (the function's script, not the one
/// that called `then`), by the thenable job of `Promise.resolve` and by `finally`.
#[test]
fn jobs_of_modules_eval_code_async_functions_thenables_and_finally() {
    let (mut agent, realm) = agent();
    let late = run_ref(
        &mut agent,
        &realm,
        "globalThis.late = async () => { await 0; return \"import('./async.js')\"; }; 0",
    );
    let queuing = run_ref(
        &mut agent,
        &realm,
        "late().then(eval);\
         Promise.resolve({ then: eval.bind(null, \"import('./thenable.js')\") });\
         Promise.resolve().finally(eval.bind(null, \"import('./finally.js')\"));\
         eval(\"Promise.resolve(\\\"import('./evalq.js')\\\").then(eval)\"); 0",
    );
    let body = module(
        &mut agent,
        &realm,
        "Promise.resolve(\"import('./modq.js')\").then(eval);\
         eval(\"Promise.resolve(\\\"import('./modeval.js')\\\").then(eval)\");",
    );
    run_module(&mut agent, &realm, &body);
    let body_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&body))
        .unwrap()
        .unwrap();
    checkpoint(&mut agent);
    let mut expected: Vec<(String, Referrer)> = [
        ("./async.js", Referrer::Script(late)),
        ("./thenable.js", Referrer::Script(queuing)),
        ("./finally.js", Referrer::Script(queuing)),
        ("./evalq.js", Referrer::Script(queuing)),
        ("./modq.js", Referrer::Module(body_ref)),
        ("./modeval.js", Referrer::Module(body_ref)),
    ]
    .map(|(name, referrer)| (name.to_string(), referrer))
    .to_vec();
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(sorted_referrers(&mut agent), expected);
}

/// A promise job a host microtask queues through `then` with no frame has no ScriptOrModule:
/// its `eval` imports with the realm as referrer, whether the microtask runs in a checkpoint
/// of its own or in one a script asks for (`drain()`), whose frames are not read.
#[test]
fn a_job_queued_by_a_host_microtask_has_no_script() {
    let (mut agent, realm) = agent();
    define(&mut agent, &realm, "drain", drain);
    for name in ["./hm.js", "./under.js"] {
        let then = run(&mut agent, &realm, "Promise.prototype.then");
        let text = format!("Promise.resolve(\"import('{name}')\")");
        let settled = run(&mut agent, &realm, &text);
        let eval = run(&mut agent, &realm, "eval");
        agent
            .queue_microtask(
                &realm,
                Box::new(move |cx: &mut Cx<'_, Scripted>| {
                    let then = cx.get(&then).unwrap();
                    let settled = cx.get(&settled).unwrap();
                    let eval = cx.get(&eval).unwrap();
                    cx.call(then, settled, &[eval]).unwrap().unwrap();
                }),
            )
            .unwrap();
        if name == "./hm.js" {
            checkpoint(&mut agent);
        } else {
            run(&mut agent, &realm, "drain(); 0");
        }
    }
    let realm_ref = Referrer::Realm(importer(&mut agent).realm.unwrap());
    assert_eq!(
        sorted_referrers(&mut agent),
        [
            ("./hm.js".to_string(), realm_ref),
            ("./under.js".to_string(), realm_ref)
        ]
    );
}

/// A script with no function, held by nothing but the job it queued, outlives a collection
/// made while the job is queued: the job imports with that script as referrer and the import
/// finishes.
#[test]
fn a_script_held_only_by_its_queued_job_outlives_a_collection() {
    let (mut agent, realm) = agent();
    let queued = run_ref(
        &mut agent,
        &realm,
        "Promise.resolve(\"import('./q.js')\").then(eval); 0",
    );
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    checkpoint(&mut agent);
    assert_eq!(
        sorted_referrers(&mut agent),
        [("./q.js".to_string(), Referrer::Script(queued))]
    );
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent))
        .ok()
        .unwrap();
    let kept = module(&mut agent, &realm, "export var x = 1;");
    finish(&mut agent, request, &kept);
    checkpoint(&mut agent);
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `exhaust()`: spend more steps than any entry has.
fn exhaust(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    cx.charge_steps(1 << 40)?;
    Ok(Value::Undefined)
}

/// A checkpoint the step budget ends leaves the jobs behind the one it ended queued with their
/// ScriptOrModule; a script run after it imports with itself as referrer (no job is left
/// running), and the next checkpoint runs the job left with the script that queued it.
#[test]
fn a_checkpoint_ended_by_the_step_budget_keeps_the_component_of_the_jobs_left() {
    let (mut agent, realm) = agent();
    define(&mut agent, &realm, "exhaust", exhaust);
    let queued = run_ref(
        &mut agent,
        &realm,
        "Promise.resolve().then(exhaust); Promise.resolve(\"import('./left.js')\").then(eval); 0",
    );
    let report = agent.perform_microtask_checkpoint().unwrap();
    assert!(
        matches!(report, Outcome::Terminated(Termination::StepBudget)),
        "{report:?}"
    );
    assert!(seen(&mut agent).is_empty());
    let top = run_ref(&mut agent, &realm, "import('./top.js'); 0");
    checkpoint(&mut agent);
    let read: Vec<(String, Referrer)> = seen(&mut agent)
        .into_iter()
        .map(|seen| (seen.specifier, seen.referrer))
        .collect();
    assert_eq!(
        read,
        [
            ("./top.js".to_string(), Referrer::Script(top)),
            ("./left.js".to_string(), Referrer::Script(queued))
        ]
    );
}

/// `finishKept()`: finish every request the host keeps, from a host function's `Cx`.
fn finish_kept(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let requests = std::mem::take(&mut cx.host_mut().state_mut::<Importer>().loads);
    let realm = cx.host().state::<Importer>().realm.unwrap();
    for request in requests {
        let source = Source::Utf8("export var x = 'u';");
        let Parsed::Parsed(module) = cx.parse_module(realm, source, None).unwrap() else {
            panic!("the module did not parse");
        };
        let finished = cx.finish_loading_imported_module(request, Ok(module));
        assert!(matches!(finished, Ok(Ok(()))), "{finished:?}");
    }
    Ok(Value::Undefined)
}

/// A script and a module held by nothing but the pending request of their `import()`, with a
/// collection before the finish: finished inside a later hook call, the two fulfil; a script
/// likewise finished from a host function's `Cx` fulfils too.
#[test]
fn a_referrer_collected_while_pending_is_finished_from_a_hook_and_a_cx() {
    let (mut agent, realm) = agent();
    define(&mut agent, &realm, "finishKept", finish_kept);
    {
        let state = importer(&mut agent);
        state.inside = true;
        state.keep = vec!["./s.js", "./t.js", "./u.js"];
        state.sources = vec![
            ("./s.js", "export var x = 's';"),
            ("./t.js", "export var x = 't';"),
            ("./later.js", "export var y = 0;"),
        ];
        state.drain_on = Some("./later.js");
    }
    run(&mut agent, &realm, "globalThis.p = import('./s.js'); 0");
    let body = module(&mut agent, &realm, "globalThis.q = import('./t.js');");
    run_module(&mut agent, &realm, &body);
    drop(body);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    run(&mut agent, &realm, "import('./later.js'); 0");
    run(&mut agent, &realm, "globalThis.r = import('./u.js'); 0");
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    run(&mut agent, &realm, "finishKept(); 0");
    checkpoint(&mut agent);
    run(
        &mut agent,
        &realm,
        "globalThis.got = [];\
         Promise.all([p, q, r]).then(all => { for (const ns of all) got.push(ns.x); }); 0",
    );
    checkpoint(&mut agent);
    assert_eq!(text(&mut agent, &realm, "got.join()"), "s,t,u");
    assert!(loads(&mut agent).is_empty());
    assert_eq!(agent.state(), AgentState::Alive);
}

/// While its script or module lives, an entry keeps its module across a collection: a second
/// `import()` from a function of the script, and of the module, answers the same module,
/// evaluated once.
#[test]
fn an_entry_is_kept_while_its_script_or_module_lives() {
    let (mut agent, realm) = mapped_agent(
        limits(),
        &[
            (
                "./m.js",
                "globalThis.cm = (globalThis.cm || 0) + 1; export var c = cm;",
            ),
            (
                "./mm.js",
                "globalThis.cmm = (globalThis.cmm || 0) + 1; export var c = cmm;",
            ),
        ],
    );
    run(
        &mut agent,
        &realm,
        "function again() { return import('./m.js'); }\
         again().then(ns => { globalThis.first = ns; }); 0",
    );
    let body = module(
        &mut agent,
        &realm,
        "globalThis.againM = () => import('./mm.js');\
         againM().then(ns => { globalThis.firstM = ns; });",
    );
    run_module(&mut agent, &realm, &body);
    drop(body);
    checkpoint(&mut agent);
    run(
        &mut agent,
        &realm,
        "globalThis.c1 = [first.c, firstM.c]; first = 0; firstM = 0; 0",
    );
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    run(
        &mut agent,
        &realm,
        "again().then(ns => { globalThis.c2 = ns.c; });\
         againM().then(ns => { globalThis.c3 = ns.c; }); 0",
    );
    checkpoint(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "'' + [c1, c2, c3, cm, cmm]"),
        "1,1,1,1,1,1"
    );
    assert_eq!(mapped(&mut agent).modules.len(), 2);
}

/// Cycles through [[LoadedModules]] are freed once nothing else holds them: a module that
/// imports itself, and two scripts each holding the module that holds a function of the
/// other. Eight rounds parse three fresh modules each and end on the bytes of the second.
#[test]
fn cycles_through_loaded_modules_are_freed() {
    let (mut agent, realm) = mapped_agent(
        limits(),
        &[
            ("./self.js", "export var me = import('./self.js');"),
            ("./ma.js", "var held; export function keep(f) { held = f; }"),
            ("./mb.js", "var held; export function keep(f) { held = f; }"),
        ],
    );
    let mut bytes = Vec::new();
    for _ in 0..8 {
        run(
            &mut agent,
            &realm,
            "import('./ma.js').then(ns => { globalThis.na = ns; globalThis.fa = () => 0; }); 0",
        );
        run(
            &mut agent,
            &realm,
            "import('./mb.js').then(ns => { globalThis.nb = ns; globalThis.fb = () => 0; }); 0",
        );
        run(
            &mut agent,
            &realm,
            "import('./self.js').then(ns => ns.me.then(again => { globalThis.same = again === ns; }));\
             0",
        );
        checkpoint(&mut agent);
        run(
            &mut agent,
            &realm,
            "nb.keep(fa); na.keep(fb); na = 0; nb = 0; fa = 0; fb = 0; 0",
        );
        let collected = agent.collect().unwrap();
        assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
        bytes.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(text(&mut agent, &realm, "'' + same"), "true");
    assert_eq!(mapped(&mut agent).modules.len(), 24);
    assert_eq!(bytes[7], bytes[1], "{bytes:?}");
}

/// The search for an entry reads the referrer's own list: a script's `import()` spends the same
/// steps whether or not another script made forty entries before it.
#[test]
fn the_search_of_a_script_reads_its_own_list_only() {
    let steps_after = |entries: bool| {
        let (mut agent, realm) = agent();
        importer(&mut agent).drop_all = true;
        if entries {
            run(
                &mut agent,
                &realm,
                "for (let i = 0; i < 40; i++) import('./' + i + '.js'); 0",
            );
        }
        run(&mut agent, &realm, "import('./z.js'); 0");
        agent.last_entry_steps().unwrap()
    };
    assert_eq!(steps_after(true), steps_after(false));
}

/// A realm's [[LoadedModules]] goes with the realm: twelve realms each made, used for an
/// `import()` with no script and dropped end on the bytes of the second.
#[test]
fn a_realm_dropped_gives_back_its_entries() {
    let (mut agent, realm) = agent();
    importer(&mut agent).drop_all = true;
    let mut bytes = Vec::new();
    for _ in 0..12 {
        let other = match support::host::create_realm(&mut agent, None, None).unwrap() {
            Outcome::Normal(other) => other,
            outcome => panic!("create_realm answered {outcome:?}"),
        };
        let eval = run(&mut agent, &other, "eval");
        agent
            .with_cx(&other, |cx| {
                let eval = cx.get(&eval).unwrap();
                let text = Value::String(cx.new_string("import('./r.js')").unwrap());
                cx.call(eval, Value::Undefined, &[text]).unwrap().unwrap();
            })
            .unwrap();
        drop((eval, other));
        let collected = agent.collect().unwrap();
        assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
        bytes.push(agent.heap_bytes().unwrap());
    }
    let read = seen(&mut agent);
    assert_eq!(read.len(), 12);
    assert!(
        read.iter()
            .all(|seen| matches!(seen.referrer, Referrer::Realm(_)))
    );
    assert_eq!(bytes[11], bytes[1], "{bytes:?}");
    drop(realm);
}
