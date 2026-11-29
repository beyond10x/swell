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

/// `#sec-create-default-export-synthetic-module` and the methods of a Synthetic Module Record:
/// a JSON module is `New` with no request and no [[HostDefined]]; it is loaded, linked and
/// evaluated with its importer, and the importer reads through its default import the value
/// ParseJSON made of the text (ordinary objects and arrays of the realm, extensible, a number
/// as `JSON.parse` reads it). `evaluate_module` of the JSON module itself answers a fulfilled
/// promise. A named import of it is a `SyntaxError` of `link` (ResolveExport answers `null`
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
    assert!(agent.requested_modules(&data).unwrap().is_empty());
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
    assert_eq!(evaluate(&mut agent, &data), "Fulfilled");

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
                "SyntaxError: JSON.parse: the text is not JSON at code unit 2"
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
    let script = match agent
        .parse_script(
            &realm,
            Source::Utf8(
                "note(String(parseIn('[1]')));\n\
                 const e = parseIn('{');\n\
                 note([e instanceof other.SyntaxError, e instanceof SyntaxError].join());",
            ),
            None,
        )
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("the script answered {other:?}"),
    };
    let ran = agent.evaluate_script(&script).unwrap();
    assert!(matches!(ran, Outcome::Normal(_)), "{ran:?}");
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
        "Rejected(SyntaxError: JSON.parse: the text is not JSON at code unit 2)"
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
