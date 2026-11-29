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
    Agent, AgentState, Completion, Cx, FinishErrorKind, HookCx, HostCall, HostData, HostDefined,
    Limits, LoadRequest, Module, ModuleRef, ModuleStatus, Outcome, Parsed, PromiseState,
    PropertyKey, Realm, RealmRef, Referrer, Root, Script, ScriptRef, Source, Tracer, Value,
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
