//! JSON modules (`docs/design/host-interface.md`, section 9; ECMA-262 16.2.1.8,
//! `#sec-synthetic-module-records`, `#sec-parse-json-module`): `parse_json_module` of `Agent`,
//! `Cx` and `HookCx`, the synthetic record with its one export `default`, and HOST-64, the
//! refusal of a module of the source text kind for a request with the attribute
//! `type: "json"`. Written by `story:json-modules`. Run also with the feature
//! `collect-every-safe-point`.
//!
//! The host of these tests is a type of its own, marked `own-constant` (`host_types.rs`): a
//! request with an attribute reaches the hook only when the host lists its key in
//! `SUPPORTED_IMPORT_ATTRIBUTES` (HOST-58), and the scripted host lists none. The hook keeps
//! each request for the test, or, with `inside` set, finishes it inside: with the module of its
//! table for the specifier, else with a module it makes of the JSON text of its table through
//! `HookCx::parse_json_module`, or with what that parse threw. With `refuse_first` set it first
//! finishes the request with a module of the source text kind it parses, which HOST-64 refuses.
//! Module code reports through the global host function `note`.
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds};
use swell::{
    Abrupt, Agent, AgentState, Completion, Cx, FinishError, FinishErrorKind, HookCx, Host,
    HostCall, Job, Limits, LoadRequest, Module, ModuleStatus, ObjectRef, Outcome, Parsed,
    PromiseState, PropertyKey, Realm, Root, Source, Termination, Value,
};

/// The state of the host of these tests.
#[derive(Default)]
struct JsonLoader {
    /// The requests the hook kept, in order.
    loads: Vec<LoadRequest>,
    /// Finish each request inside the hook.
    inside: bool,
    /// Inside the hook, finish each request first with a module of the source text kind.
    refuse_first: bool,
    /// The module the hook finishes a specifier with.
    modules: Vec<(&'static str, Rc<Module>)>,
    /// The JSON text the hook parses for a specifier that has no module.
    texts: Vec<(&'static str, String)>,
    /// The realm the hook parses in.
    realm: Option<Rc<Realm>>,
    /// The realm the host function `parseIn` parses in.
    other: Option<Rc<Realm>>,
    /// What the hook and the host function `note` recorded, in order.
    notes: Vec<String>,
    /// The module the host function `linkOn` links.
    root: Option<Rc<Module>>,
}

/// The hook of the module documentation.
fn load_json(cx: &mut HookCx<'_, JsonLoader>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    if !cx.host().inside {
        cx.host_mut().loads.push(request);
        return;
    }
    let realm = Rc::clone(cx.host().realm.as_ref().unwrap());
    let realm = cx.realm_ref(&realm).unwrap();
    let request = if cx.host().refuse_first {
        let Parsed::Parsed(source) = cx
            .parse_module(realm, Source::Utf8("export default 0;"), None)
            .unwrap()
        else {
            panic!("the source text module did not parse");
        };
        match cx.finish_loading_imported_module(request, Ok(source)) {
            Err(FinishError { error, request }) => {
                cx.host_mut().notes.push(format!("{specifier}: {error:?}"));
                request
            }
            other => panic!("{specifier}: {other:?}"),
        }
    } else {
        request
    };
    let module = cx
        .host()
        .modules
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, module)| Rc::clone(module));
    let result = match module {
        Some(module) => Ok(cx.module_ref(&module).unwrap()),
        None => {
            let text = cx
                .host()
                .texts
                .iter()
                .find(|(name, _)| *name == specifier)
                .map(|(_, text)| text.clone())
                .unwrap_or_else(|| panic!("no source for {specifier}"));
            match cx.parse_json_module(realm, Source::Utf8(&text)).unwrap() {
                Ok(module) => Ok(module),
                Err(Abrupt::Throw(thrown)) => Err(thrown),
                Err(Abrupt::Terminated(termination)) => {
                    let note = format!("{specifier}: {termination:?}");
                    cx.host_mut().notes.push(note);
                    return;
                }
            }
        }
    };
    let finished = cx.finish_loading_imported_module(request, result);
    assert!(matches!(finished, Ok(Ok(()))), "{finished:?}");
    cx.host_mut().notes.push(format!("{specifier}: finished"));
}

// host-type: own-constant
impl Host for JsonLoader {
    const SUPPORTED_IMPORT_ATTRIBUTES: &'static [&'static str] = &["type"];

    fn host_enqueue_generic_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}

    fn host_enqueue_timeout_job(_cx: &mut HookCx<'_, Self>, _job: Job, _milliseconds: f64) {}

    fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}

    fn host_load_imported_module(cx: &mut HookCx<'_, Self>, request: LoadRequest) {
        load_json(cx, request);
    }

    fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Self>, _global: ObjectRef) -> i128 {
        0
    }
}

/// The host function `note`: records its first argument, a String, or its debug text.
fn note(cx: &mut Cx<'_, JsonLoader>, call: HostCall<'_>) -> Completion<Value> {
    let line = match call.args.first().copied() {
        Some(Value::String(string)) => cx.to_rust_string_lossy(string).unwrap(),
        other => format!("{other:?}"),
    };
    cx.host_mut().notes.push(line);
    Ok(Value::Undefined)
}

/// The host function `parseIn`: `Cx::parse_json_module` of its first argument, a String, in
/// the other realm; `true` for a module, else the value the parse threw.
fn parse_in(cx: &mut Cx<'_, JsonLoader>, call: HostCall<'_>) -> Completion<Value> {
    let text = match call.args.first().copied() {
        Some(Value::String(string)) => cx.to_rust_string_lossy(string).unwrap(),
        _ => String::new(),
    };
    let other = Rc::clone(cx.host().other.as_ref().unwrap());
    let other = cx.realm_ref(&other).unwrap();
    match cx.parse_json_module(other, Source::Utf8(&text)).unwrap() {
        Ok(_) => Ok(Value::Boolean(true)),
        Err(Abrupt::Throw(thrown)) => Ok(thrown),
        Err(abrupt) => Err(abrupt),
    }
}

/// A new realm of `agent`.
fn new_realm(agent: &mut Agent<JsonLoader>) -> Rc<Realm> {
    match support::host::create_realm(agent, None, None).unwrap() {
        Outcome::Normal(realm) => Rc::new(realm),
        other => panic!("create_realm answered {other:?}"),
    }
}

/// Set the global `name` of `realm` to the value `value` holds.
fn set_global(agent: &mut Agent<JsonLoader>, realm: &Realm, name: &str, value: &Root) {
    let global = agent.global_object(realm).unwrap();
    agent
        .with_cx(realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global is not an object");
            };
            let value = cx.get(value).unwrap();
            let key = PropertyKey::String(cx.new_string(name).unwrap());
            cx.set(global, key, value, true).unwrap().unwrap();
        })
        .unwrap();
}

/// Make a host function of `realm` with the steps `steps` its global `name`.
fn define(
    agent: &mut Agent<JsonLoader>,
    realm: &Realm,
    name: &str,
    steps: swell::HostFn<JsonLoader>,
) {
    let function = agent
        .with_cx(realm, |cx| {
            let home = cx.realm_ref(realm).unwrap();
            let function = cx
                .new_host_function(home, name, 1, steps, false, None)
                .unwrap()
                .unwrap();
            cx.root(Value::Object(function)).unwrap()
        })
        .unwrap();
    set_global(agent, realm, name, &function);
}

/// An agent of the host of these tests with `limits`, and its realm, which has `note`.
fn agent_with(limits: Limits) -> (Agent<JsonLoader>, Rc<Realm>) {
    let mut agent = Agent::new(JsonLoader::default(), limits, seeds()).unwrap();
    let realm = new_realm(&mut agent);
    agent.host_mut().realm = Some(Rc::clone(&realm));
    define(&mut agent, &realm, "note", note);
    (agent, realm)
}

fn agent() -> (Agent<JsonLoader>, Rc<Realm>) {
    agent_with(limits())
}

/// `parse_module` of `source`, which must parse.
fn module(agent: &mut Agent<JsonLoader>, realm: &Realm, source: &str) -> Module {
    match agent
        .parse_module(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// `parse_json_module` of `text`, which must answer `Normal`.
fn json(agent: &mut Agent<JsonLoader>, realm: &Realm, text: &str) -> Module {
    match agent.parse_json_module(realm, Source::Utf8(text)).unwrap() {
        Outcome::Normal(module) => module,
        other => panic!("{text:?} answered {other:?}"),
    }
}

/// `load_requested_modules` of `module`, which must answer `Normal` with the promise.
fn load(agent: &mut Agent<JsonLoader>, module: &Module) -> Root {
    match agent.load_requested_modules(module, None).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("load_requested_modules answered {other:?}"),
    }
}

/// `link` of `module`, which must answer `Normal(())`.
fn link(agent: &mut Agent<JsonLoader>, module: &Module) {
    let linked = agent.link(module).unwrap();
    assert!(matches!(linked, Outcome::Normal(())), "{linked:?}");
}

/// `evaluate_module` of `module`, which must answer `Normal`, and the state of its promise.
fn evaluate(agent: &mut Agent<JsonLoader>, module: &Module) -> String {
    match agent.evaluate_module(module).unwrap() {
        Outcome::Normal(promise) => settled(agent, &promise),
        other => panic!("evaluate_module answered {other:?}"),
    }
}

/// The state of the promise `promise` holds; a rejection with its error.
fn settled(agent: &mut Agent<JsonLoader>, promise: &Root) -> String {
    match agent.promise_state(promise).unwrap() {
        PromiseState::Pending => "Pending".to_string(),
        PromiseState::Fulfilled(_) => "Fulfilled".to_string(),
        PromiseState::Rejected(reason) => format!("Rejected({})", error(agent, &reason)),
    }
}

/// The kind and the message of the error `root` holds.
fn error(agent: &Agent<JsonLoader>, root: &Root) -> String {
    match agent.error_summary(root).unwrap() {
        Some(summary) => format!(
            "{:?}: {}",
            summary.kind,
            String::from_utf16_lossy(&summary.message.unwrap_or_default())
        ),
        None => "not an error".to_string(),
    }
}

fn status(agent: &Agent<JsonLoader>, module: &Module) -> ModuleStatus {
    agent.module_status(module).unwrap()
}

/// The requests the hook kept, taken from the host.
fn loads(agent: &mut Agent<JsonLoader>) -> Vec<LoadRequest> {
    std::mem::take(&mut agent.host_mut().loads)
}

/// What the hook and `note` recorded, taken from the host.
fn notes(agent: &mut Agent<JsonLoader>) -> Vec<String> {
    std::mem::take(&mut agent.host_mut().notes)
}

/// HOST-64 (`#sec-HostLoadImportedModule`): a request with the attribute `type: "json"`
/// finished with a module of `parse_module` answers `FinishError { error: NotJsonModule,
/// request }`, the token handed back and nothing changed, and with a module of
/// `parse_json_module` answers `Normal(())`. Outside a hook through `Agent` and through `Cx`;
/// inside the hook, under the walk, where the refused finish leaves the walk as it was and the
/// finish with a module of `HookCx::parse_json_module` goes on to the next request. A request
/// without the attribute takes a module of either kind.
#[test]
fn host_64_a_json_request_takes_only_a_json_module() {
    let (mut agent, realm) = agent();
    let root = module(
        &mut agent,
        &realm,
        "import v from './a.json' with { type: 'json' };",
    );
    let graph = load(&mut agent, &root);
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let source = module(&mut agent, &realm, "export default 1;");
    let request = match agent.finish_loading_imported_module(request, Ok(&source)) {
        Err(FinishError {
            error: FinishErrorKind::NotJsonModule,
            request,
        }) => request,
        other => panic!("Agent: {other:?}"),
    };
    let request = agent
        .with_cx(&realm, |cx| {
            let source = cx.module_ref(&source).unwrap();
            match cx.finish_loading_imported_module(request, Ok(source)) {
                Err(FinishError {
                    error: FinishErrorKind::NotJsonModule,
                    request,
                }) => request,
                other => panic!("Cx: {other:?}"),
            }
        })
        .unwrap();
    assert_eq!(settled(&mut agent, &graph), "Pending");
    assert_eq!(status(&agent, &root), ModuleStatus::New);
    assert_eq!(status(&agent, &source), ModuleStatus::New);
    let data = json(&mut agent, &realm, "[1]");
    let finished = agent.finish_loading_imported_module(request, Ok(&data));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    assert_eq!(status(&agent, &root), ModuleStatus::Unlinked);
    assert_eq!(status(&agent, &data), ModuleStatus::Unlinked);

    agent.host_mut().inside = true;
    agent.host_mut().refuse_first = true;
    agent.host_mut().texts = vec![
        ("./b.json", "{\"b\": true}".to_string()),
        ("./c.json", "2".to_string()),
    ];
    let second = module(
        &mut agent,
        &realm,
        "import b from './b.json' with { type: 'json' }; \
         import c from './c.json' with { type: 'json' };",
    );
    let graph = load(&mut agent, &second);
    assert_eq!(
        notes(&mut agent),
        [
            "./b.json: NotJsonModule",
            "./b.json: finished",
            "./c.json: NotJsonModule",
            "./c.json: finished",
        ]
    );
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    assert_eq!(status(&agent, &second), ModuleStatus::Unlinked);

    agent.host_mut().inside = false;
    let plain = module(&mut agent, &realm, "import './a.json'; import './s.js';");
    let graph = load(&mut agent, &plain);
    let [a, s] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    for (request, module) in [(a, &data), (s, &source)] {
        let finished = agent.finish_loading_imported_module(request, Ok(module));
        assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    }
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
}

/// HOST-64 through `import()` (`story:dynamic-import`), as for a static request: the request of
/// `import('./data.json', { with: { type: 'json' } })` has the attribute; finished with a
/// module of `parse_module` it answers `NotJsonModule` with the request handed back, and the
/// promise stays pending through a checkpoint; finished then with a module of
/// `parse_json_module` it fulfils with a namespace whose one export `default` is the value. An
/// `import()` without the attribute finished with a JSON module takes it, as the host answers.
#[test]
fn a_json_request_of_import_takes_only_a_json_module() {
    let (mut agent, realm) = agent();
    script(
        &mut agent,
        &realm,
        "import('./data.json', { with: { type: 'json' } })\
             .then(ns => note('json ' + JSON.stringify(ns.default) + ' ' + Object.keys(ns)),\
                   e => note('json error ' + e));\
         import('./plain.json')\
             .then(ns => note('plain ' + JSON.stringify(ns.default)), e => note('plain error ' + e));",
    );
    let [data_request, plain_request] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    assert!(data_request.is_dynamic() && plain_request.is_dynamic());
    assert_eq!(
        (
            data_request.attributes().len(),
            plain_request.attributes().len()
        ),
        (1, 0)
    );
    let source = module(&mut agent, &realm, "export default 1;");
    let data_request = match agent.finish_loading_imported_module(data_request, Ok(&source)) {
        Err(FinishError {
            error: FinishErrorKind::NotJsonModule,
            request,
        }) => request,
        other => panic!("{other:?}"),
    };
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert!(notes(&mut agent).is_empty());
    let data = json(&mut agent, &realm, "{\"a\": [1, 2]}");
    let plain = json(&mut agent, &realm, "3");
    for (request, module) in [(data_request, &data), (plain_request, &plain)] {
        let finished = agent.finish_loading_imported_module(request, Ok(module));
        assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    }
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    let mut seen = notes(&mut agent);
    seen.sort();
    assert_eq!(seen, ["json {\"a\":[1,2]} default", "plain 3"]);
}

/// `#sec-create-default-export-synthetic-module` and the methods of a Synthetic Module Record:
/// a JSON module is `New` with no request and no [[HostDefined]]; it is loaded, linked and
/// evaluated with its importer, and the importer reads through its default import the value
/// ParseJSON made of the text (ordinary objects and arrays of the realm, extensible, a number
/// as `JSON.parse` reads it; the module alone is
/// `a_json_module_alone_loads_links_and_evaluates`). A named import of it is a `SyntaxError` of
/// `link` (ResolveExport answers `null`
/// for any name but `default`), and the importer stays `Unlinked`.
#[test]
fn a_json_module_exports_its_value_as_default() {
    let (mut agent, realm) = agent();
    let data = Rc::new(json(
        &mut agent,
        &realm,
        "{\"list\": [1, \"x\", null], \"n\": -1234.500e-002, \"t\": true}",
    ));
    assert_eq!(status(&agent, &data), ModuleStatus::New);
    assert!(agent.module_host_defined(&data).unwrap().is_none());
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![("./a.json", Rc::clone(&data))];
    let root = module(
        &mut agent,
        &realm,
        "import v from './a.json' with { type: 'json' };\n\
         note([typeof v, Array.isArray(v.list), v.list.length, v.list[1], v.list[2], v.n, v.t,\n\
               Object.getPrototypeOf(v) === Object.prototype, Object.isExtensible(v.list)].join());",
    );
    let graph = load(&mut agent, &root);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    assert_eq!(status(&agent, &data), ModuleStatus::Unlinked);
    link(&mut agent, &root);
    assert_eq!(status(&agent, &data), ModuleStatus::Linked);
    assert_eq!(evaluate(&mut agent, &root), "Fulfilled");
    assert_eq!(status(&agent, &data), ModuleStatus::Evaluated);
    assert_eq!(
        notes(&mut agent),
        [
            "./a.json: finished",
            "object,true,3,x,,-12.345,true,true,true"
        ]
    );

    let named = module(
        &mut agent,
        &realm,
        "import { list } from './a.json' with { type: 'json' };",
    );
    let graph = load(&mut agent, &named);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    match agent.link(&named).unwrap() {
        Outcome::Throw(thrown) => assert_eq!(
            error(&agent, &thrown),
            "SyntaxError: the requested module has no export named list"
        ),
        other => panic!("link answered {other:?}"),
    }
    assert_eq!(status(&agent, &named), ModuleStatus::Unlinked);
}

/// `#sec-synthetic-module-records`: two importers of one JSON module read one value, so a
/// change one makes is seen by the other; a second `parse_json_module` of the same text is
/// another module with another value.
#[test]
fn two_imports_of_one_json_module_share_one_value() {
    let (mut agent, realm) = agent();
    let data = Rc::new(json(&mut agent, &realm, "{\"n\": 1}"));
    let again = Rc::new(json(&mut agent, &realm, "{\"n\": 1}"));
    let changes = Rc::new(module(
        &mut agent,
        &realm,
        "import v from './a.json' with { type: 'json' }; v.n = 2; export const seen = v;",
    ));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![
        ("./a.json", Rc::clone(&data)),
        ("./c.json", Rc::clone(&again)),
        ("./b.js", Rc::clone(&changes)),
    ];
    let root = module(
        &mut agent,
        &realm,
        "import v from './a.json' with { type: 'json' };\n\
         import c from './c.json' with { type: 'json' };\n\
         import { seen } from './b.js';\n\
         note([v === seen, v.n, c === v, c.n].join());",
    );
    let graph = load(&mut agent, &root);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    link(&mut agent, &root);
    assert_eq!(evaluate(&mut agent, &root), "Fulfilled");
    assert_eq!(
        notes(&mut agent),
        [
            "./a.json: finished",
            "./c.json: finished",
            "./b.js: finished",
            "./a.json: finished",
            "true,2,false,1",
        ]
    );
}

/// `#sec-parse-json-module`, step 1: ParseJSON of a text that is not JSON throws a
/// `SyntaxError` of the realm given. Through `Agent`, of UTF-8 and of UTF-16, `Throw` of it;
/// through `Cx` in a host function of one realm given another, the error of the other; inside
/// the hook, through `HookCx`, the thrown value the hook finishes the load with rejects the
/// graph.
#[test]
fn an_invalid_json_module_answers_a_syntax_error() {
    let (mut agent, realm) = agent();
    let text = "{ notJson: 0 }";
    let units: Vec<u16> = text.encode_utf16().collect();
    for source in [Source::Utf8(text), Source::Utf16(&units)] {
        match agent.parse_json_module(&realm, source).unwrap() {
            Outcome::Throw(thrown) => assert_eq!(
                error(&agent, &thrown),
                "SyntaxError: JSON module: the text is not JSON at code unit 2"
            ),
            other => panic!("{source:?} answered {other:?}"),
        }
    }
    assert_eq!(agent.state(), AgentState::Alive);

    let other = new_realm(&mut agent);
    agent.host_mut().other = Some(Rc::clone(&other));
    define(&mut agent, &realm, "parseIn", parse_in);
    let global = agent.global_object(&other).unwrap();
    set_global(&mut agent, &realm, "other", &global);
    script(
        &mut agent,
        &realm,
        "note(String(parseIn('[1]')));\n\
         const e = parseIn('{');\n\
         note([e instanceof other.SyntaxError, e instanceof SyntaxError].join());",
    );
    assert_eq!(notes(&mut agent), ["true", "true,false"]);

    agent.host_mut().inside = true;
    agent.host_mut().texts = vec![("./bad.json", text.to_string())];
    let root = module(
        &mut agent,
        &realm,
        "import v from './bad.json' with { type: 'json' };",
    );
    let graph = load(&mut agent, &root);
    assert_eq!(
        settled(&mut agent, &graph),
        "Rejected(SyntaxError: JSON module: the text is not JSON at code unit 2)"
    );
    assert_eq!(notes(&mut agent), ["./bad.json: finished"]);
    assert_eq!(status(&agent, &root), ModuleStatus::New);
}

/// Charge host bytes until `room` bytes of the budget are left, after a collection.
fn leave_room(agent: &mut Agent<JsonLoader>, realm: &Realm, room: u64) -> swell::HostBytes {
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let used = agent.heap_bytes().unwrap();
    let budget = limits().memory_bytes;
    agent
        .with_cx(realm, |cx| {
            cx.charge_host_bytes(budget - used - room).unwrap()
        })
        .unwrap()
}

/// `docs/design/engine.md`, decision 4, "Memory budget": every value ParseJSON makes is charged
/// to the memory budget, as `JSON.parse` charges it. The text of an array of 20,001 empty
/// objects needs more than 256 KiB: with that much of the budget left `parse_json_module`
/// answers `Terminated(MemoryBudget)` and the agent stays usable; inside the hook the
/// termination ends the walk, which leaves the graph's module `New` (HOST-76). With the room
/// given back the same text is a module.
#[test]
fn a_large_json_module_ends_in_memory_budget() {
    let (mut agent, realm) = agent();
    let text = format!("[{}{{}}]", "{},".repeat(20_000));
    agent.host_mut().inside = true;
    agent.host_mut().texts = vec![("./big.json", text.clone())];
    let root = module(
        &mut agent,
        &realm,
        "import v from './big.json' with { type: 'json' };",
    );
    let eaten = leave_room(&mut agent, &realm, 256 * 1024);
    let ended = agent
        .parse_json_module(&realm, Source::Utf8(&text))
        .unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
        "{ended:?}"
    );
    assert_eq!(agent.state(), AgentState::Alive);
    let ended = agent.load_requested_modules(&root, None).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
        "{ended:?}"
    );
    assert_eq!(notes(&mut agent), ["./big.json: MemoryBudget"]);
    assert_eq!(status(&agent, &root), ModuleStatus::New);
    drop(eaten);
    let big = json(&mut agent, &realm, &text);
    assert_eq!(status(&agent, &big), ModuleStatus::New);
}

// ---------------------------------------------------------------------------------------------
// The cases of the adversary's first pass (`story:json-modules`).
// ---------------------------------------------------------------------------------------------

/// A JavaScript string literal of the code units `units`, every unit outside printable ASCII
/// written as `\uXXXX`.
fn literal(units: &[u16]) -> String {
    let mut out = String::from("\"");
    for &unit in units {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from_u32(u32::from(unit)).unwrap()),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    out.push('"');
    out
}

/// Run the script `source` in `realm`; it must answer `Normal`.
fn script(agent: &mut Agent<JsonLoader>, realm: &Realm, source: &str) {
    let Parsed::Parsed(script) = agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    else {
        panic!("the script did not parse: {source}");
    };
    let ran = agent.evaluate_script(&script).unwrap();
    assert!(matches!(ran, Outcome::Normal(_)), "{ran:?}");
}

/// Load, link and evaluate `root`; the graph and the evaluation must be fulfilled.
fn run_graph(agent: &mut Agent<JsonLoader>, root: &Module) {
    let graph = load(agent, root);
    assert_eq!(settled(agent, &graph), "Fulfilled");
    link(agent, root);
    assert_eq!(evaluate(agent, root), "Fulfilled");
}

/// The notes that are not the hook's.
fn body_notes(agent: &mut Agent<JsonLoader>) -> Vec<String> {
    notes(agent)
        .into_iter()
        .filter(|note| !note.ends_with(": finished"))
        .collect()
}

const TEXTS: &[&str] = &[
    "{\"a\":[1,\"x\",null,true,false],\"b\":{\"c\":{}},\"d\":[]}",
    "\"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u0041\\u00e9\\ud83d\\ude00\"",
    "\"\\ud800\"",
    "\"\\udc00x\\ud800\"",
    "-0",
    "1e400",
    "-1e400",
    "1E-400",
    "123456789012345678901234567890",
    "0.1",
    "true",
    "false",
    "null",
    "{\"a\":1,\"a\":2}",
    "{\"__proto__\":[1]}",
    " \t\n\r[ 1 , 2 ]\r\n\t ",
    "{\"\":0}",
    "\u{feff}1",
    "\u{a0}1",
    "\u{2028}1",
    "\u{b}1",
    "",
    " ",
    "[1,]",
    "{\"a\":1,}",
    "/*c*/1",
    "1//c",
    "'a'",
    "01",
    "NaN",
    "+1",
    "[",
    "{\"a\" 1}",
    "\"\u{0}\"",
    "\"\\x41\"",
    "1 2",
];

/// The texts of the comparison with `JSON.parse`: `TEXTS`, with `deep` two arrays nested 1,000
/// and 1,001 times (both parse: the parser keeps its open entries on a stack of its own and
/// has no nesting limit), and two texts with a lone surrogate, read as UTF-16.
fn comparison_texts(deep: bool) -> Vec<Vec<u16>> {
    let mut texts: Vec<Vec<u16>> = TEXTS
        .iter()
        .map(|text| text.encode_utf16().collect())
        .collect();
    if deep {
        for depth in [1_000, 1_001] {
            let text = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
            texts.push(text.encode_utf16().collect());
        }
    }
    texts.push(vec![0x22, 0xd800, 0x61, 0xdc00, 0x22]);
    texts.push(vec![0x5b, 0xdc00, 0x5d]);
    texts
}

/// `parse_json_module` of each text, through UTF-8 and, for a text with a lone surrogate,
/// UTF-16: the module, or the message of the thrown error. With `keep` false no module is
/// kept.
fn parse_each(
    agent: &mut Agent<JsonLoader>,
    realm: &Realm,
    texts: &[Vec<u16>],
    keep: bool,
) -> Vec<Result<Option<Rc<Module>>, String>> {
    let mut answers = Vec::new();
    for units in texts {
        let utf8 = String::from_utf16(units).ok();
        let source = match &utf8 {
            Some(text) => Source::Utf8(text),
            None => Source::Utf16(units),
        };
        answers.push(match agent.parse_json_module(realm, source).unwrap() {
            Outcome::Normal(module) => Ok(keep.then(|| Rc::new(module))),
            Outcome::Throw(thrown) => Err(error(agent, &thrown)),
            other => panic!("{units:?} answered {other:?}"),
        });
    }
    answers
}

/// `parse_json_module` answers what `JSON.parse` answers for the same text
/// (`comparison_texts`, the deep ones included): a `Throw` of a `SyntaxError` exactly where
/// `JSON.parse` throws, whose message differs from `JSON.parse`'s in its first words only
/// (`JSON module` for `JSON.parse`), and otherwise a module. No module is kept, and the values
/// are compared in `parse_json_module_makes_the_values_of_json_parse`: a script loop that holds
/// a deep value collects it at every instruction in the mode `collect-every-safe-point`.
#[test]
fn parse_json_module_answers_as_json_parse() {
    let (mut agent, realm) = agent();
    let texts = comparison_texts(true);
    let answers = parse_each(&mut agent, &realm, &texts, false);
    let list: Vec<String> = texts.iter().map(|units| literal(units)).collect();
    script(
        &mut agent,
        &realm,
        &format!(
            "const T = [{}];\nfor (const t of T) {{ try {{ JSON.parse(t); note('ok'); }} \
             catch (e) {{ note(e.name + ': ' + e.message); }} }}",
            list.join(",\n")
        ),
    );
    let by_parse = notes(&mut agent);
    assert_eq!(by_parse.len(), texts.len());
    let mut wrong = Vec::new();
    for (i, (answer, parsed)) in answers.iter().zip(&by_parse).enumerate() {
        // The two messages differ in the name of the caller only.
        let same = match answer {
            Ok(_) => parsed == "ok",
            Err(message) => {
                let tail = message.strip_prefix("SyntaxError: JSON module: ");
                tail.is_some() && tail == parsed.strip_prefix("SyntaxError: JSON.parse: ")
            }
        };
        if !same {
            let module = answer.as_ref().map(|_| "a module");
            wrong.push(format!(
                "{i} {}: module {module:?}, JSON.parse {parsed}",
                list[i]
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The module `parse_json_module` makes of a text of `comparison_texts` (the deep ones left to
/// `parse_json_module_answers_as_json_parse`) has the value `JSON.parse` makes of it, imported
/// as its default: the same by `JSON.stringify` and `Object.is(-0)`, `-0` kept, and
/// `__proto__` an own data property.
#[test]
fn parse_json_module_makes_the_values_of_json_parse() {
    let (mut agent, realm) = agent();
    let texts = comparison_texts(false);
    let answers = parse_each(&mut agent, &realm, &texts, true);
    let list: Vec<String> = texts.iter().map(|units| literal(units)).collect();
    let made: Vec<(usize, Rc<Module>)> = answers
        .iter()
        .enumerate()
        .filter_map(|(i, answer)| match answer {
            Ok(Some(module)) => Some((i, Rc::clone(module))),
            _ => None,
        })
        .collect();
    agent.host_mut().inside = true;
    agent.host_mut().modules = made
        .iter()
        .map(|(i, module)| (&*format!("./v{i}.json").leak(), Rc::clone(module)))
        .collect();
    let imports: String = made
        .iter()
        .map(|(i, _)| format!("import v{i} from './v{i}.json' with {{ type: 'json' }};\n"))
        .collect();
    let literals: Vec<&str> = made.iter().map(|(i, _)| list[*i].as_str()).collect();
    let values: Vec<String> = made.iter().map(|(i, _)| format!("v{i}")).collect();
    let indices: Vec<String> = made.iter().map(|(i, _)| i.to_string()).collect();
    let proto = TEXTS
        .iter()
        .position(|text| text.contains("__proto__"))
        .unwrap();
    let root = module(
        &mut agent,
        &realm,
        &format!(
            "{imports}const T = [{}];\nconst V = [{}];\nconst I = [{}];\n\
             const s = x => JSON.stringify(x);\n\
             for (let k = 0; k < V.length; k++) {{ const p = JSON.parse(T[k]); \
             note(I[k] + ':' + s(V[k]) + '|' + s(p) + '|' + Object.is(V[k], -0) + '|' + \
             Object.is(p, -0)); }}\n\
             const d = Object.getOwnPropertyDescriptor(v{proto}, '__proto__');\n\
             note('proto ' + [Object.getPrototypeOf(v{proto}) === Object.prototype, \
             Array.isArray(d.value), d.writable && d.enumerable && d.configurable].join());",
            literals.join(", "),
            values.join(", "),
            indices.join(", "),
        ),
    );
    run_graph(&mut agent, &root);
    let body = body_notes(&mut agent);
    assert_eq!(body.len(), made.len() + 1, "{body:#?}");
    let mut wrong = Vec::new();
    for line in &body[..made.len()] {
        let (index, rest) = line.split_once(':').unwrap();
        let parts: Vec<&str> = rest.split('|').collect();
        if parts.len() != 4 || parts[0] != parts[1] || parts[2] != parts[3] {
            wrong.push(format!(
                "{index} {}: {rest}",
                list[index.parse::<usize>().unwrap()]
            ));
        }
    }
    assert_eq!(body[made.len()], "proto true,true,true");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(
        body.iter().any(|line| line.ends_with("|true|true")),
        "-0 kept: {body:#?}"
    );
}

/// ParseJSONModule runs no code: a patched `JSON.parse`, an `Object.prototype` setter
/// for `__proto__` and for `a`, an `Array.prototype[0]` setter and a patched
/// `Object.defineProperty` change nothing of the value and are not called.
#[test]
fn parse_json_module_runs_no_script_code() {
    let (mut agent, realm) = agent();
    script(
        &mut agent,
        &realm,
        "JSON.parse = function () { note('JSON.parse ran'); return 42; };\n\
         Object.defineProperty(Object.prototype, '__proto__', { set(v) { note('__proto__ setter ran'); }, \
         get() { return 'patched'; }, configurable: true });\n\
         Object.defineProperty(Array.prototype, '0', { set(v) { note('Array.prototype[0] setter ran'); }, \
         configurable: true });\n\
         Object.defineProperty(Object.prototype, 'a', { set(v) { note('Object.prototype.a setter ran'); }, \
         configurable: true });\n\
         Object.defineProperty = function () { note('defineProperty ran'); };",
    );
    let data = Rc::new(json(
        &mut agent,
        &realm,
        "{\"__proto__\":{\"x\":1},\"a\":[5],\"b\":[[6]]}",
    ));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![("./p.json", Rc::clone(&data))];
    let root = module(
        &mut agent,
        &realm,
        "import v from './p.json' with { type: 'json' };\n\
         const own = Object.prototype.hasOwnProperty;\n\
         const d = Object.getOwnPropertyDescriptor(v, '__proto__');\n\
         note([Object.getPrototypeOf(Object.getOwnPropertyDescriptor(v, 'b').value) === Array.prototype, \
         d !== undefined && d.value.x === 1, d.writable && d.enumerable && d.configurable, \
         Object.getOwnPropertyDescriptor(v, 'a').value[0] === 5, own.call(v.a, '0'), \
         own.call(v.b[0], '0'), v.b[0][0] === 6].join());",
    );
    run_graph(&mut agent, &root);
    assert_eq!(
        body_notes(&mut agent),
        ["true,true,true,true,true,true,true"]
    );
}

/// The value is of the realm given, not of the importer's: its prototypes are that
/// realm's `%Object.prototype%` and `%Array.prototype%`, ordinary and extensible; the
/// `SyntaxError` of `Agent::parse_json_module` is of the realm given, and the agent runs its next
/// entry after it.
#[test]
fn a_json_module_is_of_the_realm_given() {
    let (mut agent, realm) = agent();
    let other = new_realm(&mut agent);
    let global = agent.global_object(&other).unwrap();
    set_global(&mut agent, &realm, "other", &global);
    let data = Rc::new(json(&mut agent, &other, "{\"o\":{},\"l\":[]}"));
    let thrown = match agent.parse_json_module(&other, Source::Utf8("[")).unwrap() {
        Outcome::Throw(thrown) => thrown,
        answer => panic!("{answer:?}"),
    };
    set_global(&mut agent, &realm, "thrown", &thrown);
    script(
        &mut agent,
        &realm,
        "note([thrown instanceof other.SyntaxError, thrown instanceof SyntaxError].join());",
    );
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![("./o.json", Rc::clone(&data))];
    let root = module(
        &mut agent,
        &realm,
        "import v from './o.json' with { type: 'json' };\n\
         note([Object.getPrototypeOf(v) === other.Object.prototype, \
         Object.getPrototypeOf(v.o) === other.Object.prototype, \
         Object.getPrototypeOf(v.l) === other.Array.prototype, \
         Object.getPrototypeOf(v) === Object.prototype, Object.isExtensible(v), \
         Object.isExtensible(v.l), other.Array.isArray(v.l)].join());",
    );
    run_graph(&mut agent, &root);
    assert_eq!(
        body_notes(&mut agent),
        ["true,false", "true,true,true,false,true,true,true"]
    );
}

/// Every byte a parse charges is released: after texts that are not JSON (one open
/// nesting deep), texts that are, through UTF-8 and UTF-16, each module dropped, and a parse that
/// ends in `MemoryBudget`, the charged bytes after a collection are those before.
#[test]
fn parse_json_module_leaves_no_charge_behind() {
    let (mut agent, realm) = agent();
    let big = format!("[{}{{}}]", "{},".repeat(20_000));
    let texts = [
        "[[[[{\"a\":[1,2",
        "{\"k\":[1,2,{\"z\":\"s\"}],\"m\":\"x\"}",
        "{ notJson",
        "",
        big.as_str(),
    ];
    let units: Vec<Vec<u16>> = texts.iter().map(|t| t.encode_utf16().collect()).collect();
    let round = |agent: &mut Agent<JsonLoader>| {
        for (text, units) in texts.iter().zip(&units) {
            for source in [Source::Utf8(text), Source::Utf16(units)] {
                let answer = agent.parse_json_module(&realm, source).unwrap();
                assert!(
                    matches!(answer, Outcome::Normal(_) | Outcome::Throw(_)),
                    "{answer:?}"
                );
            }
        }
    };
    round(&mut agent);
    let settle = |agent: &mut Agent<JsonLoader>| {
        for _ in 0..2 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        }
        agent.heap_bytes().unwrap()
    };
    let before = settle(&mut agent);
    for _ in 0..3 {
        round(&mut agent);
    }
    assert_eq!(settle(&mut agent), before, "after the rounds");
    let eaten = leave_room(&mut agent, &realm, 64 * 1024);
    for source in [Source::Utf8(&big), Source::Utf16(&units[4])] {
        let ended = agent.parse_json_module(&realm, source).unwrap();
        assert!(
            matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
            "{ended:?}"
        );
    }
    drop(eaten);
    assert_eq!(settle(&mut agent), before, "after MemoryBudget");
}

/// The least room of the memory budget, after a collection, in which `parse_json_module` of
/// `text` makes the module, each probe on a fresh agent.
fn least_room(text: &str, utf16: bool) -> u64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let made = |room: u64| -> bool {
        let (mut agent, realm) = agent();
        let eaten = leave_room(&mut agent, &realm, room);
        let source = if utf16 {
            Source::Utf16(&units)
        } else {
            Source::Utf8(text)
        };
        let answer = agent.parse_json_module(&realm, source).unwrap();
        drop(eaten);
        match answer {
            Outcome::Normal(_) => true,
            Outcome::Terminated(Termination::MemoryBudget) => false,
            other => panic!("{room}: {other:?}"),
        }
    };
    let (mut low, mut high) = (0u64, 1u64 << 20);
    assert!(made(high));
    while low + 1 < high {
        let middle = (low + high) / 2;
        if made(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// The copy of a UTF-8 source into code units is charged to the memory budget while
/// the parse reads it: the least room for a text of 50,002 code units read as UTF-8 holds the
/// copy's 100,004 bytes beside the String's 50,000, and is at least 90,000 bytes over the least
/// room read as UTF-16 (no copy; measured: 150,004 and 53,840, the record's room is charged
/// after the copy is credited). One byte short of the least room ends in `MemoryBudget`, and a
/// later call of the same agent with the room makes the module.
#[test]
fn the_utf8_copy_is_charged() {
    let text = format!("\"{}\"", "a".repeat(50_000));
    let utf8 = least_room(&text, false);
    let utf16 = least_room(&text, true);
    assert!(
        utf8 >= 150_004 && utf8 >= utf16 + 90_000 && utf8 <= utf16 + 2 * 100_004,
        "UTF-8 {utf8}, UTF-16 {utf16}"
    );
    let (mut agent, realm) = agent();
    let eaten = leave_room(&mut agent, &realm, utf8 - 1);
    let ended = agent
        .parse_json_module(&realm, Source::Utf8(&text))
        .unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::MemoryBudget)),
        "{ended:?}"
    );
    drop(eaten);
    let made = json(&mut agent, &realm, &text);
    assert_eq!(status(&agent, &made), ModuleStatus::New);
}

/// GetExportedNames and ResolveExport of the synthetic record through other modules:
/// `import d, { default as e }` are the one value; `export { default as j } from` a JSON module,
/// read by a third module, is that value; `export * from` a JSON module re-exports no name, so
/// neither `default` nor a key of the value resolves through it (link `SyntaxError`).
#[test]
fn a_json_module_through_export_star_and_a_reexport() {
    let (mut agent, realm) = agent();
    let data = Rc::new(json(&mut agent, &realm, "{\"k\":1}"));
    let star = Rc::new(module(
        &mut agent,
        &realm,
        "export * from './a.json' with { type: 'json' };",
    ));
    let re = Rc::new(module(
        &mut agent,
        &realm,
        "export { default as j } from './a.json' with { type: 'json' };",
    ));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![
        ("./a.json", Rc::clone(&data)),
        ("./star.js", Rc::clone(&star)),
        ("./re.js", Rc::clone(&re)),
    ];
    let root = module(
        &mut agent,
        &realm,
        "import d, { default as e } from './a.json' with { type: 'json' };\n\
         import { j } from './re.js';\nimport './star.js';\n\
         note([d === e, d === j, d.k].join());",
    );
    run_graph(&mut agent, &root);
    assert_eq!(body_notes(&mut agent), ["true,true,1"]);
    for (name, source) in [
        ("default", "import { default as x } from './star.js';"),
        ("k", "import { k } from './star.js';"),
    ] {
        let importer = module(&mut agent, &realm, source);
        let graph = load(&mut agent, &importer);
        assert_eq!(settled(&mut agent, &graph), "Fulfilled");
        match agent.link(&importer).unwrap() {
            Outcome::Throw(thrown) => assert_eq!(
                error(&agent, &thrown),
                format!("SyntaxError: the requested module has no export named {name}")
            ),
            other => panic!("{source}: link answered {other:?}"),
        }
    }
}

/// A JSON module alone: `link` and `evaluate_module` refuse it while `New`;
/// `load_requested_modules` calls no hook and makes it `Unlinked`; `evaluate_module` refuses it
/// `Unlinked`; `link` makes it `Linked` (twice); `evaluate_module` makes it `Evaluated` with a
/// promise fulfilled with `undefined`, the same promise on a second call; no evaluation error,
/// not terminated, no request. Its `link` and its evaluation spend no more steps than those of a
/// source text module with no request.
#[test]
fn a_json_module_alone_loads_links_and_evaluates() {
    let (mut agent, realm) = agent();
    let data = json(&mut agent, &realm, "[1]");
    let refused = agent.link(&data);
    assert!(
        matches!(
            refused,
            Err(swell::HostError::ModuleStatus {
                found: ModuleStatus::New
            })
        ),
        "{refused:?}"
    );
    let refused = agent.evaluate_module(&data);
    assert!(
        matches!(
            refused,
            Err(swell::HostError::ModuleStatus {
                found: ModuleStatus::New
            })
        ),
        "{refused:?}"
    );
    let graph = load(&mut agent, &data);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    assert!(loads(&mut agent).is_empty());
    assert_eq!(status(&agent, &data), ModuleStatus::Unlinked);
    let refused = agent.evaluate_module(&data);
    assert!(
        matches!(
            refused,
            Err(swell::HostError::ModuleStatus {
                found: ModuleStatus::Unlinked
            })
        ),
        "{refused:?}"
    );
    link(&mut agent, &data);
    let link_steps = agent.last_entry_steps().unwrap();
    assert_eq!(status(&agent, &data), ModuleStatus::Linked);
    link(&mut agent, &data);
    assert_eq!(status(&agent, &data), ModuleStatus::Linked);
    let first = match agent.evaluate_module(&data).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("{other:?}"),
    };
    let evaluation_steps = agent.last_entry_steps().unwrap();
    let second = match agent.evaluate_module(&data).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("{other:?}"),
    };
    let fulfilled = match agent.promise_state(&first).unwrap() {
        PromiseState::Fulfilled(value) => value,
        other => panic!("{other:?}"),
    };
    let (value, same) = agent
        .with_cx(&realm, |cx| {
            (
                cx.get(&fulfilled).unwrap(),
                cx.get(&first).unwrap() == cx.get(&second).unwrap(),
            )
        })
        .unwrap();
    assert_eq!(value, Value::Undefined);
    assert!(same, "a second evaluate_module answers another promise");
    assert_eq!(status(&agent, &data), ModuleStatus::Evaluated);
    assert!(agent.module_evaluation_error(&data).unwrap().is_none());
    assert!(!agent.module_terminated(&data).unwrap());
    assert!(agent.requested_modules(&data).unwrap().is_empty());

    let source = module(&mut agent, &realm, "export default 1;");
    let graph = load(&mut agent, &source);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    link(&mut agent, &source);
    let source_link_steps = agent.last_entry_steps().unwrap();
    assert_eq!(evaluate(&mut agent, &source), "Fulfilled");
    let source_evaluation_steps = agent.last_entry_steps().unwrap();
    assert!(
        (1..=source_link_steps).contains(&link_steps)
            && (1..=source_evaluation_steps).contains(&evaluation_steps),
        "json link {link_steps} evaluation {evaluation_steps}; source text link \
         {source_link_steps} evaluation {source_evaluation_steps}"
    );
}

/// HOST-75: a `link` that ends in `Terminated` leaves
/// every module of the graph that was `Unlinked` before the call `Unlinked`, the JSON module
/// too. The failure message records what `evaluate_module` of the JSON module and a second
/// `link` of the root answer in the state the terminated link left.
#[test]
fn host_75_a_terminated_link_leaves_a_json_module_unlinked() {
    let mut seen = Vec::new();
    let mut linked = false;
    for steps in 1..=300 {
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: steps,
            ..limits()
        });
        let Outcome::Normal(data) = agent.parse_json_module(&realm, Source::Utf8("1")).unwrap()
        else {
            continue;
        };
        let data = Rc::new(data);
        let other = Rc::new(module(&mut agent, &realm, "export const x = 1;"));
        agent.host_mut().inside = true;
        agent.host_mut().modules = vec![
            ("./a.json", Rc::clone(&data)),
            ("./m.js", Rc::clone(&other)),
        ];
        let root = module(
            &mut agent,
            &realm,
            "import v from './a.json' with { type: 'json' }; import { x } from './m.js';",
        );
        let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
            continue;
        };
        if settled(&mut agent, &graph) != "Fulfilled" {
            continue;
        }
        match agent.link(&root).unwrap() {
            Outcome::Terminated(Termination::StepBudget) => {
                let left = status(&agent, &data);
                if left != ModuleStatus::Unlinked {
                    let (root_left, other_left) = (status(&agent, &root), status(&agent, &other));
                    let evaluated = match agent.evaluate_module(&data) {
                        Ok(Outcome::Normal(promise)) => settled(&mut agent, &promise),
                        other => format!("{other:?}"),
                    };
                    let after = status(&agent, &data);
                    let again = agent.link(&root);
                    seen.push(format!(
                        "{steps} steps: json {left:?}, root {root_left:?}, m.js {other_left:?}; \
                         evaluate_module(json) {evaluated}, json then {after:?}; \
                         link(root) again {again:?}"
                    ));
                }
            }
            Outcome::Normal(()) => {
                linked = true;
                break;
            }
            other => panic!("{steps} steps: {other:?}"),
        }
    }
    assert!(linked);
    assert!(seen.is_empty(), "HOST-75: {seen:#?}");
}

/// The steps per entry of the agents of the sweeps of `link`.
const SWEEP_STEPS: u64 = 100_000;

/// The host function `linkOn(left)`: it spends the steps of the entry but `left`, then calls
/// `cx.link` of the module `root` names, on the steps of the running script, and notes
/// `linked` when that linked it.
fn link_on(cx: &mut Cx<'_, JsonLoader>, call: HostCall<'_>) -> Completion<Value> {
    let left = match call.args.first().copied() {
        Some(Value::Number(n)) => n as u64,
        _ => 0,
    };
    let root = Rc::clone(cx.host().root.as_ref().unwrap());
    let root = cx.module_ref(&root).unwrap();
    cx.charge_steps(SWEEP_STEPS - left)?;
    match cx.link(root).unwrap() {
        Ok(()) => {
            cx.host_mut().notes.push("linked".to_string());
            Ok(Value::Undefined)
        }
        Err(abrupt) => Err(abrupt),
    }
}

/// The graph of the sweeps of `link`, loaded on `agent`: a root that imports a JSON module and
/// a source text module, the JSON import first or second; answers the root, the source text
/// module and the JSON module.
fn sweep_graph(
    agent: &mut Agent<JsonLoader>,
    realm: &Realm,
    json_first: bool,
) -> (Rc<Module>, Rc<Module>, Rc<Module>) {
    let data = Rc::new(json(agent, realm, "{\"k\": [1]}"));
    let other = Rc::new(module(agent, realm, "export const x = 1;"));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![
        ("./a.json", Rc::clone(&data)),
        ("./m.js", Rc::clone(&other)),
    ];
    let (json_import, source_import) = (
        "import v from './a.json' with { type: 'json' };",
        "import { x } from './m.js';",
    );
    let source = if json_first {
        format!("{json_import} {source_import}")
    } else {
        format!("{source_import} {json_import}")
    };
    let root = Rc::new(module(agent, realm, &source));
    let graph = load(agent, &root);
    assert_eq!(settled(agent, &graph), "Fulfilled");
    notes(agent);
    agent.host_mut().root = Some(Rc::clone(&root));
    (root, other, data)
}

/// After a `link` of the sweep graph that a budget ended: the three modules read `Unlinked`,
/// and `evaluate_module` of the JSON module answers `ModuleStatus { found: Unlinked }` and
/// leaves it so.
fn assert_unlinked(agent: &mut Agent<JsonLoader>, modules: [&Module; 3], context: &str) {
    let statuses: Vec<ModuleStatus> = modules.iter().map(|m| status(agent, m)).collect();
    assert_eq!(statuses, [ModuleStatus::Unlinked; 3], "{context}");
    let refused = agent.evaluate_module(modules[2]).map(|_| ());
    assert_eq!(
        refused,
        Err(swell::HostError::ModuleStatus {
            found: ModuleStatus::Unlinked
        }),
        "{context}"
    );
    assert_eq!(
        status(agent, modules[2]),
        ModuleStatus::Unlinked,
        "{context}"
    );
}

/// HOST-75 and `docs/design/engine.md`, decision 3, "Modules", item 2: for every step budget
/// left to a `link` of a root, a source text module and a JSON module, from none up to the
/// least that links them, in both orders of the two imports, each on a fresh agent (the link is
/// `cx.link` in a host function, on the steps of the script that calls it): after a link a
/// budget ended all three read `Unlinked`, and `evaluate_module` of the JSON module refuses it
/// and evaluates nothing; at the least budget that links, all three read `Linked`. The same
/// over the memory budget: `sweep_rooms`.
#[test]
fn host_75_a_link_ended_at_each_step_budget_leaves_the_json_module_unlinked() {
    for json_first in [true, false] {
        let mut ended = 0;
        let mut linked = false;
        for left in 0..400u64 {
            let context = format!("json first {json_first}, {left} steps left");
            let (mut agent, realm) = agent_with(Limits {
                steps_per_entry: SWEEP_STEPS,
                ..limits()
            });
            define(&mut agent, &realm, "linkOn", link_on);
            let (root, other, data) = sweep_graph(&mut agent, &realm, json_first);
            let Parsed::Parsed(run) = agent
                .parse_script(&realm, Source::Utf8(&format!("linkOn({left});")), None)
                .unwrap()
            else {
                panic!("{context}: the script did not parse");
            };
            let answer = agent.evaluate_script(&run).unwrap();
            if notes(&mut agent) == ["linked"] {
                let statuses: Vec<ModuleStatus> = [&root, &other, &data]
                    .iter()
                    .map(|m| status(&agent, m))
                    .collect();
                assert_eq!(statuses, [ModuleStatus::Linked; 3], "{context}");
                linked = true;
                break;
            }
            assert!(
                matches!(answer, Outcome::Terminated(Termination::StepBudget)),
                "{context}: {answer:?}"
            );
            assert_unlinked(&mut agent, [&root, &other, &data], &context);
            ended += 1;
        }
        assert!(
            linked && ended > 5,
            "json first {json_first}: {ended} ended"
        );
    }
}

/// The rooms of a part of a sweep of the memory budget: the parts start at 0, `ROOM_PART` and
/// twice `ROOM_PART`, each sweep its own test, so that together they read every room once at a
/// stride of one byte and each test stays under its CPU bound (one collection per room). The
/// graphs of the sweeps link at 892 and 1,064 bytes of room, both in the last part.
const ROOM_PART: u64 = 360;

/// The rooms of the part that starts at `from`, and whether it is the last: the last runs until
/// a room links the graph.
fn room_part(from: u64) -> (std::ops::Range<u64>, bool) {
    if from >= 2 * ROOM_PART {
        (from..1 << 16, true)
    } else {
        (from..from + ROOM_PART, false)
    }
}

/// HOST-75 over the memory budget, the graph of `sweep_graph` (JSON import first or second),
/// every room of the part that starts at `from` (`room_part`) at a stride of one byte, on one
/// agent, through `Agent::link`: each terminated link leaves the three `Unlinked` and the JSON
/// module refuses `evaluate_module` (the JSON module keeps the environment an earlier link
/// made, and the next link finds it). In a part before the last every room ends the link; in
/// the last the least room that links makes all three `Linked`.
fn sweep_rooms(json_first: bool, from: u64) {
    let (rooms, last) = room_part(from);
    let (mut agent, realm) = agent();
    let (root, other, data) = sweep_graph(&mut agent, &realm, json_first);
    for room in rooms {
        let context = format!("json first {json_first}, {room} bytes of room");
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.link(&root).unwrap();
        drop(eaten);
        match answer {
            Outcome::Normal(()) => {
                assert!(last, "{context}: linked before the last part");
                let statuses: Vec<ModuleStatus> = [&root, &other, &data]
                    .iter()
                    .map(|m| status(&agent, m))
                    .collect();
                assert_eq!(statuses, [ModuleStatus::Linked; 3], "{context}");
                return;
            }
            Outcome::Terminated(Termination::MemoryBudget) => {
                assert_unlinked(&mut agent, [&root, &other, &data], &context);
            }
            answer => panic!("{context}: {answer:?}"),
        }
    }
    assert!(!last, "json first {json_first}: no room linked the graph");
}

/// `sweep_rooms`, the JSON import first, the rooms from 0.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_first_from_0() {
    sweep_rooms(true, 0);
}

/// `sweep_rooms`, the JSON import first, the rooms from `ROOM_PART`.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_first_from_360() {
    sweep_rooms(true, ROOM_PART);
}

/// `sweep_rooms`, the JSON import first, the rooms from twice `ROOM_PART` until one links.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_first_from_720() {
    sweep_rooms(true, 2 * ROOM_PART);
}

/// `sweep_rooms`, the JSON import second, the rooms from 0.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_second_from_0() {
    sweep_rooms(false, 0);
}

/// `sweep_rooms`, the JSON import second, the rooms from `ROOM_PART`.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_second_from_360() {
    sweep_rooms(false, ROOM_PART);
}

/// `sweep_rooms`, the JSON import second, the rooms from twice `ROOM_PART` until one links.
#[test]
fn host_75_a_link_ended_at_each_room_leaves_the_json_module_unlinked_json_second_from_720() {
    sweep_rooms(false, 2 * ROOM_PART);
}

/// One specifier requested with and without `type: "json"` from one module is two
/// requests ([[LoadedModules]] keyed by specifier and attributes): two hook calls, two modules,
/// the JSON request refusing the source text module the other takes. `type` written twice is a
/// parse error; `type: "css"` reaches the hook and takes any module; an attribute key the host
/// does not support rejects the graph with a `SyntaxError` and calls no hook (HOST-58).
#[test]
fn one_specifier_with_and_without_type_json_is_two_requests() {
    let (mut agent, realm) = agent();
    let root = module(
        &mut agent,
        &realm,
        "import v from './x.json' with { type: 'json' };\nimport './x.json';\n\
         note(JSON.stringify(v));",
    );
    assert_eq!(agent.requested_modules(&root).unwrap().len(), 2);
    let graph = load(&mut agent, &root);
    let [first, second] = <[LoadRequest; 2]>::try_from(loads(&mut agent)).unwrap();
    assert_eq!(first.attributes().len(), 1);
    assert!(second.attributes().is_empty());
    let data = json(&mut agent, &realm, "[2]");
    let source = module(&mut agent, &realm, "[2];");
    let first = match agent.finish_loading_imported_module(first, Ok(&source)) {
        Err(FinishError {
            error: FinishErrorKind::NotJsonModule,
            request,
        }) => request,
        other => panic!("{other:?}"),
    };
    let finished = agent.finish_loading_imported_module(second, Ok(&source));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    let finished = agent.finish_loading_imported_module(first, Ok(&data));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    link(&mut agent, &root);
    assert_eq!(evaluate(&mut agent, &root), "Fulfilled");
    assert_eq!(notes(&mut agent), ["[2]"]);

    let twice = agent
        .parse_module(
            &realm,
            Source::Utf8("import v from './x.json' with { type: 'json', type: 'json' };"),
            None,
        )
        .unwrap();
    assert!(matches!(twice, Parsed::Errors(_)), "{twice:?}");

    let css = module(
        &mut agent,
        &realm,
        "import v from './x.css' with { type: 'css' };",
    );
    let graph = load(&mut agent, &css);
    let [request] = <[LoadRequest; 1]>::try_from(loads(&mut agent)).unwrap();
    let css_module = module(&mut agent, &realm, "export default 1;");
    let finished = agent.finish_loading_imported_module(request, Ok(&css_module));
    assert!(matches!(finished, Ok(Outcome::Normal(()))), "{finished:?}");
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");

    let unsupported = module(
        &mut agent,
        &realm,
        "import v from './y.json' with { type: 'json', kind: 'x' };",
    );
    let graph = load(&mut agent, &unsupported);
    assert!(loads(&mut agent).is_empty());
    let answer = settled(&mut agent, &graph);
    assert!(answer.starts_with("Rejected(SyntaxError"), "{answer}");
}

/// The environment of a JSON module is made once (the module documentation of
/// `module/json.rs`): an importer linked before another graph links and evaluates the same JSON
/// module reads the value when it is evaluated after that graph (the draft's indirect binding
/// reads the module's current environment, so it reads the value too).
#[test]
fn an_importer_linked_before_a_relink_reads_the_value() {
    let (mut agent, realm) = agent();
    let data = Rc::new(json(&mut agent, &realm, "{\"n\": 3}"));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![("./a.json", Rc::clone(&data))];
    let first = module(
        &mut agent,
        &realm,
        "import v from './a.json' with { type: 'json' }; note('first ' + JSON.stringify(v));",
    );
    let graph = load(&mut agent, &first);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    link(&mut agent, &first);
    let second = module(
        &mut agent,
        &realm,
        "import w from './a.json' with { type: 'json' }; note('second ' + JSON.stringify(w));",
    );
    run_graph(&mut agent, &second);
    assert_eq!(evaluate(&mut agent, &first), "Fulfilled");
    assert_eq!(
        body_notes(&mut agent),
        ["second {\"n\":3}", "first {\"n\":3}"]
    );
}

// ---------------------------------------------------------------------------------------------
// The cases of the adversary's second pass (`story:json-modules`, correction 2).
// ---------------------------------------------------------------------------------------------

/// The graph of the second pass, loaded on `agent`: a root that imports the JSON module
/// `./a.json`, the source text module `./m.js` and `./r.js`, which re-exports the JSON module's
/// default as `j`, in the order of `order` (`j` the JSON import, `m`, `r`), so that the walk
/// reaches the JSON module twice. With `before`, a module that imports the JSON module is loaded
/// and linked first, so the JSON module is `Linked` before the root's link. Answers the root and
/// `[m.js, r.js, a.json]`; the root notes the value, `x` and whether `j` is the value.
fn twice_graph(
    agent: &mut Agent<JsonLoader>,
    realm: &Realm,
    order: &str,
    before: bool,
) -> (Rc<Module>, [Rc<Module>; 3]) {
    let data = Rc::new(json(agent, realm, "{\"k\": [1]}"));
    let other = Rc::new(module(agent, realm, "export const x = 1;"));
    let re = Rc::new(module(
        agent,
        realm,
        "export { default as j } from './a.json' with { type: 'json' };",
    ));
    agent.host_mut().inside = true;
    agent.host_mut().modules = vec![
        ("./a.json", Rc::clone(&data)),
        ("./m.js", Rc::clone(&other)),
        ("./r.js", Rc::clone(&re)),
    ];
    if before {
        let first = module(
            agent,
            realm,
            "import v from './a.json' with { type: 'json' };",
        );
        let graph = load(agent, &first);
        assert_eq!(settled(agent, &graph), "Fulfilled");
        link(agent, &first);
        assert_eq!(status(agent, &data), ModuleStatus::Linked);
    }
    let mut source = String::new();
    for c in order.chars() {
        source.push_str(match c {
            'j' => "import v from './a.json' with { type: 'json' };\n",
            'm' => "import { x } from './m.js';\n",
            _ => "import { j } from './r.js';\n",
        });
    }
    source.push_str("note([JSON.stringify(v), x, j === v].join());");
    let root = Rc::new(module(agent, realm, &source));
    let graph = load(agent, &root);
    assert_eq!(settled(agent, &graph), "Fulfilled");
    notes(agent);
    agent.host_mut().root = Some(Rc::clone(&root));
    (root, [other, re, data])
}

/// The statuses of `root` and `modules` after a `link` that ended: every one `Unlinked` but the
/// JSON module (`modules[2]`) when it was linked `before`, which reads `Linked`; an `Unlinked`
/// JSON module refuses `evaluate_module`.
fn assert_twice_ended(
    agent: &mut Agent<JsonLoader>,
    root: &Module,
    modules: &[Rc<Module>; 3],
    before: bool,
    context: &str,
) {
    let read: Vec<ModuleStatus> = [root, &modules[0], &modules[1], &modules[2]]
        .iter()
        .map(|m| status(agent, m))
        .collect();
    let json = if before {
        ModuleStatus::Linked
    } else {
        ModuleStatus::Unlinked
    };
    let want = [
        ModuleStatus::Unlinked,
        ModuleStatus::Unlinked,
        ModuleStatus::Unlinked,
        json,
    ];
    assert_eq!(read, want, "{context}");
    if !before {
        let refused = agent.evaluate_module(&modules[2]).map(|_| ());
        assert_eq!(
            refused,
            Err(swell::HostError::ModuleStatus {
                found: ModuleStatus::Unlinked
            }),
            "{context}"
        );
    }
}

/// After the link that linked the graph: all four `Linked`, and the root evaluated reads the
/// value through its default import and through the re-export.
fn assert_twice_linked(
    agent: &mut Agent<JsonLoader>,
    root: &Module,
    modules: &[Rc<Module>; 3],
    context: &str,
) {
    let read: Vec<ModuleStatus> = [root, &modules[0], &modules[1], &modules[2]]
        .iter()
        .map(|m| status(agent, m))
        .collect();
    assert_eq!(read, [ModuleStatus::Linked; 4], "{context}");
    assert_eq!(evaluate(agent, root), "Fulfilled", "{context}");
    assert_eq!(body_notes(agent), ["{\"k\":[1]},1,true"], "{context}");
}

/// Every step budget left to `cx.link` of the graph of `order`, a fresh agent each, until it
/// links; answers the number of links the budget ended.
fn twice_by_steps(order: &str, before: bool) -> u64 {
    for left in 0..600u64 {
        let context = format!("{order}, before {before}, {left} steps left");
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: SWEEP_STEPS,
            ..limits()
        });
        define(&mut agent, &realm, "linkOn", link_on);
        let (root, modules) = twice_graph(&mut agent, &realm, order, before);
        let Parsed::Parsed(run) = agent
            .parse_script(&realm, Source::Utf8(&format!("linkOn({left});")), None)
            .unwrap()
        else {
            panic!("{context}: the script did not parse");
        };
        let answer = agent.evaluate_script(&run).unwrap();
        if notes(&mut agent) == ["linked"] {
            assert_twice_linked(&mut agent, &root, &modules, &context);
            return left;
        }
        assert!(
            matches!(answer, Outcome::Terminated(Termination::StepBudget)),
            "{context}: {answer:?}"
        );
        assert_twice_ended(&mut agent, &root, &modules, before, &context);
    }
    panic!("{order}, before {before}: no step budget linked the graph");
}

/// Every room of the part that starts at `from` (`room_part`), one byte at a time, for
/// `Agent::link` of the graph of `order` on one agent: each ended link as `assert_twice_ended`
/// reads it; in a part before the last every room ends the link, in the last the least room
/// that links leaves the graph as `assert_twice_linked` reads it.
fn twice_by_room(order: &str, before: bool, from: u64) {
    let (rooms, last) = room_part(from);
    let (mut agent, realm) = agent();
    let (root, modules) = twice_graph(&mut agent, &realm, order, before);
    for room in rooms {
        let context = format!("{order}, before {before}, {room} bytes of room");
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.link(&root).unwrap();
        drop(eaten);
        match answer {
            Outcome::Normal(()) => {
                assert!(last, "{context}: linked before the last part");
                // A dropped `HostBytes` is credited after the next sweep (its documentation).
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
                assert_twice_linked(&mut agent, &root, &modules, &context);
                return;
            }
            Outcome::Terminated(Termination::MemoryBudget) => {
                assert_twice_ended(&mut agent, &root, &modules, before, &context);
            }
            answer => panic!("{context}: {answer:?}"),
        }
    }
    assert!(!last, "{order}, before {before}: no room linked the graph");
}

/// HOST-75: a graph that reaches the JSON module twice (a default import and a re-export, the
/// re-export first), every step budget: each ended link leaves all four `Unlinked`, the JSON
/// module refuses `evaluate_module`, and the link with enough links all four, and the root
/// evaluated reads the value.
#[test]
fn host_75_a_json_module_reached_twice_by_steps() {
    assert!(twice_by_steps("rjm", false) > 5);
}

/// HOST-75: the graph of `twice_graph`, the JSON import first, every room from 0 to
/// `ROOM_PART` at a stride of one byte: as `host_75_a_json_module_reached_twice_by_steps`.
#[test]
fn host_75_a_json_module_reached_twice_by_room_json_first_from_0() {
    twice_by_room("jmr", false, 0);
}

/// As `host_75_a_json_module_reached_twice_by_room_json_first_from_0`, the rooms from
/// `ROOM_PART`.
#[test]
fn host_75_a_json_module_reached_twice_by_room_json_first_from_360() {
    twice_by_room("jmr", false, ROOM_PART);
}

/// As `host_75_a_json_module_reached_twice_by_room_json_first_from_0`, the rooms from twice
/// `ROOM_PART` until one links.
#[test]
fn host_75_a_json_module_reached_twice_by_room_json_first_from_720() {
    twice_by_room("jmr", false, 2 * ROOM_PART);
}

/// HOST-75: the graph of `twice_graph`, the re-export first, every room from 0 to `ROOM_PART`
/// at a stride of one byte: as `host_75_a_json_module_reached_twice_by_steps`.
#[test]
fn host_75_a_json_module_reached_twice_by_room_reexport_first_from_0() {
    twice_by_room("rjm", false, 0);
}

/// As `host_75_a_json_module_reached_twice_by_room_reexport_first_from_0`, the rooms from
/// `ROOM_PART`.
#[test]
fn host_75_a_json_module_reached_twice_by_room_reexport_first_from_360() {
    twice_by_room("rjm", false, ROOM_PART);
}

/// As `host_75_a_json_module_reached_twice_by_room_reexport_first_from_0`, the rooms from
/// twice `ROOM_PART` until one links.
#[test]
fn host_75_a_json_module_reached_twice_by_room_reexport_first_from_720() {
    twice_by_room("rjm", false, 2 * ROOM_PART);
}

/// HOST-75: a JSON module that another graph linked before stays `Linked` through every link
/// of a graph that reaches it twice (the JSON import first) that a step budget ended, the rest
/// of that graph `Unlinked`; the link with enough links all and the root reads the value.
#[test]
fn a_json_module_linked_before_stays_linked_by_steps() {
    assert!(twice_by_steps("jmr", true) > 5);
}

/// HOST-75: as `a_json_module_linked_before_stays_linked_by_steps`, the re-export first, over
/// every room from 0 to `ROOM_PART` at a stride of one byte.
#[test]
fn a_json_module_linked_before_stays_linked_by_room_from_0() {
    twice_by_room("rjm", true, 0);
}

/// As `a_json_module_linked_before_stays_linked_by_room_from_0`, the rooms from `ROOM_PART`.
#[test]
fn a_json_module_linked_before_stays_linked_by_room_from_360() {
    twice_by_room("rjm", true, ROOM_PART);
}

/// As `a_json_module_linked_before_stays_linked_by_room_from_0`, the rooms from twice
/// `ROOM_PART` until one links.
#[test]
fn a_json_module_linked_before_stays_linked_by_room_from_720() {
    twice_by_room("rjm", true, 2 * ROOM_PART);
}

/// HOST-75, a termination inside the JSON module's own Link (`SyntheticState::link`, the
/// charge of its environment): `link` of a loaded JSON module alone, every room from none, one
/// byte at a time: each ended link leaves it `Unlinked` with the charged bytes after a
/// collection those before the call; the first rooms end in the reserve on `changed`, the last
/// 16 in the environment's charge (with the reserve removed, 16 rooms end the link, so more than
/// 16 here). The link with enough makes it `Linked`. An interrupt set
/// before `link` ends it before anything changes, and the next link links.
#[test]
fn a_link_ended_inside_the_json_module_leaves_nothing() {
    let (mut agent, realm) = agent();
    let data = json(&mut agent, &realm, "[1]");
    let graph = load(&mut agent, &data);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let before = agent.heap_bytes().unwrap();
    let mut ended = 0u64;
    for room in 0..1u64 << 16 {
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.link(&data).unwrap();
        drop(eaten);
        match answer {
            Outcome::Normal(()) => break,
            Outcome::Terminated(Termination::MemoryBudget) => {
                assert_eq!(status(&agent, &data), ModuleStatus::Unlinked, "{room}");
                // A dropped `HostBytes` is credited after the next sweep (its documentation).
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
                assert_eq!(agent.heap_bytes().unwrap(), before, "{room} bytes of room");
                ended += 1;
            }
            answer => panic!("{room}: {answer:?}"),
        }
    }
    assert_eq!(status(&agent, &data), ModuleStatus::Linked);
    assert!(ended > 16, "{ended} rooms ended the link");
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    let again = json(&mut agent, &realm, "[2]");
    let graph = load(&mut agent, &again);
    assert_eq!(settled(&mut agent, &graph), "Fulfilled");
    agent.interrupt_handle().interrupt();
    let answer = agent.link(&again).unwrap();
    assert!(
        matches!(answer, Outcome::Terminated(Termination::Interrupted)),
        "{answer:?}"
    );
    assert_eq!(status(&agent, &again), ModuleStatus::Unlinked);
    link(&mut agent, &again);
    assert_eq!(status(&agent, &again), ModuleStatus::Linked);
}

/// A link error is no termination: a missing export of the JSON module, imported by the root
/// (JSON import first or second) or by the source text module, throws a `SyntaxError`; the
/// modules of the stack go back to `Unlinked` (Link step 4), a module whose component was
/// linked and the JSON module stay `Linked`. A second `link` throws the same error and leaves
/// the same statuses, and the JSON module evaluates.
#[test]
fn a_link_error_leaves_the_json_module_linked() {
    let missing = "import { nope } from './a.json' with { type: 'json' };";
    let cases = [
        (
            format!("{missing} import {{ y }} from './m.js';"),
            "export const y = 1;",
            true,
        ),
        (
            format!("import {{ y }} from './m.js'; {missing}"),
            "export const y = 1;",
            true,
        ),
        (
            "import { y } from './m.js';".to_string(),
            "import { nope } from './a.json' with { type: 'json' }; export const y = 1;",
            false,
        ),
    ];
    for (root_source, other_source, other_linked) in cases {
        let (mut agent, realm) = agent();
        let data = Rc::new(json(&mut agent, &realm, "{\"k\": 1}"));
        let other = Rc::new(module(&mut agent, &realm, other_source));
        agent.host_mut().inside = true;
        agent.host_mut().modules = vec![
            ("./a.json", Rc::clone(&data)),
            ("./m.js", Rc::clone(&other)),
        ];
        let root = module(&mut agent, &realm, &root_source);
        let graph = load(&mut agent, &root);
        assert_eq!(settled(&mut agent, &graph), "Fulfilled");
        let other_status = if other_linked {
            ModuleStatus::Linked
        } else {
            ModuleStatus::Unlinked
        };
        for round in 0..2 {
            let context = format!("{root_source} / {other_source}, link {round}");
            match agent.link(&root).unwrap() {
                Outcome::Throw(thrown) => assert_eq!(
                    error(&agent, &thrown),
                    "SyntaxError: the requested module has no export named nope",
                    "{context}"
                ),
                answer => panic!("{context}: {answer:?}"),
            }
            assert_eq!(
                [
                    status(&agent, &root),
                    status(&agent, &other),
                    status(&agent, &data)
                ],
                [ModuleStatus::Unlinked, other_status, ModuleStatus::Linked],
                "{context}"
            );
        }
        assert_eq!(evaluate(&mut agent, &data), "Fulfilled");
    }
}

/// The position of the message is the same for both callers on texts with a BOM,
/// with surrogate pairs written raw, with a lone surrogate, and on the empty text and white
/// space only; through UTF-8 and UTF-16 the module's message is `JSON.parse`'s with `JSON
/// module` for `JSON.parse`, and the position counts code units.
#[test]
fn the_position_is_the_same_for_both_callers() {
    let (mut agent, realm) = agent();
    let mut texts: Vec<Vec<u16>> = [
        "\u{feff}",
        "1\u{feff}",
        "[1,\u{feff}2]",
        "\"\u{feff}\"x",
        "\"\u{1f600}\"x",
        "[\"\u{1f600}\u{1f600}\",\u{1f600}]",
        "\u{1f600}",
        "\"\u{1f600}",
        "{\"\u{1f600}\":1,}",
        "\"\u{1f600}\u{1f600}\" \u{2028}",
        "",
        "   ",
        "\t\r\n",
    ]
    .iter()
    .map(|text| text.encode_utf16().collect())
    .collect();
    texts.push(vec![0x22, 0xd800, 0x22, 0x78]);
    texts.push(vec![0x5b, 0x22, 0xdc00, 0xd800, 0x22, 0x2c, 0x5d]);
    let mut answers = Vec::new();
    for units in &texts {
        let mut got = Vec::new();
        let utf8 = String::from_utf16(units).ok();
        if let Some(text) = &utf8 {
            got.push(agent.parse_json_module(&realm, Source::Utf8(text)).unwrap());
        }
        got.push(
            agent
                .parse_json_module(&realm, Source::Utf16(units))
                .unwrap(),
        );
        let messages: Vec<String> = got
            .iter()
            .map(|answer| match answer {
                Outcome::Throw(thrown) => error(&agent, thrown),
                other => panic!("{units:?} answered {other:?}"),
            })
            .collect();
        answers.push(messages);
    }
    let list: Vec<String> = texts.iter().map(|units| literal(units)).collect();
    script(
        &mut agent,
        &realm,
        &format!(
            "const T = [{}];\nfor (const t of T) {{ try {{ JSON.parse(t); note('ok'); }} \
             catch (e) {{ note(e.name + ': ' + e.message); }} }}",
            list.join(",\n")
        ),
    );
    let by_parse = notes(&mut agent);
    let mut wrong = Vec::new();
    for ((messages, parsed), text) in answers.iter().zip(&by_parse).zip(&list) {
        let want = parsed.replacen("SyntaxError: JSON.parse: ", "SyntaxError: JSON module: ", 1);
        if !parsed.starts_with("SyntaxError: JSON.parse: ") || messages.iter().any(|m| *m != want) {
            wrong.push(format!("{text}: module {messages:?}, JSON.parse {parsed}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(
        answers[4],
        [
            "SyntaxError: JSON module: the text is not JSON at code unit 4",
            "SyntaxError: JSON module: the text is not JSON at code unit 4"
        ]
    );
    assert_eq!(
        answers[10][0],
        "SyntaxError: JSON module: the text ends before its JSON value"
    );
}
