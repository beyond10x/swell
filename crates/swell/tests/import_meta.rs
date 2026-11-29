//! `import.meta` (ECMA-262 13.3.12.1, `#sec-meta-properties-runtime-semantics-evaluation`;
//! `docs/design/host-interface.md`, section 9, HOST-68 and HOST-224): the first evaluation of
//! `import.meta` in a module makes an object with a null prototype, charges a step and calls
//! `host_get_import_meta_properties` with the module (`#sec-hostgetimportmetaproperties`),
//! defines each property it answers, charges a step and calls `host_finalize_import_meta`
//! (`#sec-hostfinalizeimportmeta`), and keeps the object in the module record; every later
//! evaluation in that module, at the top level, in a function, an arrow, a class field
//! initializer or a job, answers the kept object and calls no hook. A handle of the hook's
//! answer that is stale or of another agent faults the agent (decision 6). A termination known
//! when either hook returns, an interrupt set inside it included, keeps no object. Written by
//! `story:import-meta`, with the cases of its adversary's two passes. Run also with the feature
//! `collect-every-safe-point`.
//!
//! The modules of these tests import nothing, so `load_requested_modules` calls no hook and
//! fulfils at once; a module is parsed, loaded, linked and evaluated by [`evaluated`].
#![cfg(test)]

use crate::support;

use support::host::{create_realm, limits, seeds};
use support::scripted::{Hooks, Scripted};
use swell::{
    Abrupt, Agent, AgentState, Brand, Completion, HookCx, HostError, HostObjectSpec,
    InterruptHandle, Job, Limits, LoadRequest, Module, ModuleRef, ObjectRef, Outcome, Parsed,
    PromiseState, PropertyKey, Prototype, Realm, RealmRef, Root, Source, StringRef, Value,
    WellKnownSymbol,
};

/// What `host_get_import_meta_properties` answers.
#[derive(Clone, Copy, Debug, Default)]
enum Answer {
    /// `Ok(vec![])`, the default's answer.
    #[default]
    Nothing,
    /// One property, `answer` with the Number 42.
    One,
    /// Three properties, `a`, `b` and `c` with the Numbers 1, 2 and 3.
    Three,
    /// `Err(Abrupt::Throw)` of a String `refused` the hook makes.
    Throw,
    /// `a` 1, `b` 2 and `c` 3, the pair at `at` replaced by `key` (`None`: a String `bad` the
    /// hook makes) with `value`.
    Bad {
        at: usize,
        key: Option<PropertyKey>,
        value: Value,
    },
    /// `b` 1, `"0"` 2, `"__proto__"` 3, `%Symbol.toStringTag%` "Meta", `b` 5, `a` 6.
    Ordered,
    /// One pair for each String of [`Meta::keys`], each with the Number 1.
    Many,
}

/// The state of the host of these tests.
#[derive(Default)]
struct Meta {
    /// One line per hook call, in order: `properties` or `finalize`.
    calls: Vec<String>,
    /// The module each hook call was given, in order.
    modules: Vec<ModuleRef>,
    /// The object `host_finalize_import_meta` was given at its last call, rooted.
    finalized: Option<Root>,
    /// What `host_get_import_meta_properties` answers.
    answer: Answer,
    /// The agent's own interrupt handle.
    interrupt: Option<InterruptHandle>,
    /// The hook that sets the interrupt before it answers: `properties`, `finalize` or none.
    interrupt_in: &'static str,
    /// The hook whose `charge_host_bytes` passes the memory budget, a termination the hook then
    /// ignores: `properties`, `finalize` or none.
    terminate_in: &'static str,
    /// The keys of [`Answer::Many`], kept alive by `kept`.
    keys: Vec<StringRef>,
    /// The roots of `keys`.
    kept: Vec<Root>,
    /// The realm a hook's `parse_module` parses in.
    realm: Option<RealmRef>,
    /// The hook that sets the interrupt and then calls `parse_module`, which reads and clears
    /// the flag: `properties`, `finalize` or none.
    parse_in: &'static str,
    /// What each such `parse_module` answered.
    parsed: Vec<String>,
}

impl Meta {
    /// What a hook named `hook` does before it answers, as the test asked: set the interrupt,
    /// pass the memory budget, set the interrupt and call `parse_module`.
    fn act(cx: &mut HookCx<'_, Scripted>, hook: &str) {
        let state = cx.host_mut().state_mut::<Meta>();
        if state.interrupt_in == hook {
            state.interrupt.as_ref().unwrap().interrupt();
        }
        let terminate = state.terminate_in == hook;
        let parse = (state.parse_in == hook).then(|| state.realm.unwrap());
        if terminate {
            let charged = cx.charge_host_bytes(u64::MAX / 4);
            assert!(charged.is_err());
        }
        if let Some(realm) = parse {
            let state = cx.host_mut().state_mut::<Meta>();
            state.interrupt.as_ref().unwrap().interrupt();
            let parsed = match cx.parse_module(realm, Source::Utf8("0;"), None).unwrap() {
                Parsed::Terminated(termination) => format!("{termination:?}"),
                _ => "parsed".to_string(),
            };
            cx.host_mut().state_mut::<Meta>().parsed.push(parsed);
        }
    }
}

fn host_get_import_meta_properties(
    cx: &mut HookCx<'_, Scripted>,
    module: ModuleRef,
) -> Completion<Vec<(PropertyKey, Value)>> {
    let state = cx.host_mut().state_mut::<Meta>();
    state.calls.push("properties".to_string());
    state.modules.push(module);
    let answer = state.answer;
    let keys = match answer {
        Answer::Many => state.keys.clone(),
        _ => Vec::new(),
    };
    Meta::act(cx, "properties");
    let named = |cx: &mut HookCx<'_, Scripted>, name: &str| -> Completion<PropertyKey> {
        Ok(PropertyKey::String(cx.new_string(name)?))
    };
    match answer {
        Answer::Nothing => Ok(Vec::new()),
        Answer::One => Ok(vec![(named(cx, "answer")?, Value::Number(42.0))]),
        Answer::Three => Ok(vec![
            (named(cx, "a")?, Value::Number(1.0)),
            (named(cx, "b")?, Value::Number(2.0)),
            (named(cx, "c")?, Value::Number(3.0)),
        ]),
        Answer::Throw => Err(Abrupt::Throw(Value::String(cx.new_string("refused")?))),
        Answer::Bad { at, key, value } => {
            let mut pairs = vec![
                (named(cx, "a")?, Value::Number(1.0)),
                (named(cx, "b")?, Value::Number(2.0)),
                (named(cx, "c")?, Value::Number(3.0)),
            ];
            let key = match key {
                Some(key) => key,
                None => named(cx, "bad")?,
            };
            pairs[at] = (key, value);
            Ok(pairs)
        }
        Answer::Ordered => {
            let tag = cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap();
            Ok(vec![
                (named(cx, "b")?, Value::Number(1.0)),
                (named(cx, "0")?, Value::Number(2.0)),
                (named(cx, "__proto__")?, Value::Number(3.0)),
                (
                    PropertyKey::Symbol(tag),
                    Value::String(cx.new_string("Meta")?),
                ),
                (named(cx, "b")?, Value::Number(5.0)),
                (named(cx, "a")?, Value::Number(6.0)),
            ])
        }
        Answer::Many => Ok(keys
            .into_iter()
            .map(|key| (PropertyKey::String(key), Value::Number(1.0)))
            .collect()),
    }
}

fn host_finalize_import_meta(cx: &mut HookCx<'_, Scripted>, object: ObjectRef, module: ModuleRef) {
    let root = cx.root(Value::Object(object)).unwrap();
    let state = cx.host_mut().state_mut::<Meta>();
    state.calls.push("finalize".to_string());
    state.modules.push(module);
    state.finalized = Some(root);
    Meta::act(cx, "finalize");
}

fn host_enqueue_generic_job(_cx: &mut HookCx<'_, Scripted>, _job: Job) {}

fn host_enqueue_timeout_job(_cx: &mut HookCx<'_, Scripted>, _job: Job, _milliseconds: f64) {}

fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Scripted>, _job: Job) {}

fn host_load_imported_module(_cx: &mut HookCx<'_, Scripted>, _request: LoadRequest) {}

fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Scripted>, _global: ObjectRef) -> i128 {
    0
}

/// The hooks of the tests of this module, given to the scripted host with the state [`Meta`]
/// (`support/scripted.rs`).
const META_HOOKS: Hooks = Hooks {
    host_get_import_meta_properties,
    host_finalize_import_meta,
    host_enqueue_generic_job,
    host_enqueue_timeout_job,
    host_enqueue_finalization_registry_cleanup_job,
    host_load_imported_module,
    host_system_utc_epoch_nanoseconds,
    ..Hooks::PROVIDED
};

/// An agent of the host of these tests with `limits`, its interrupt handle in the host, and a
/// realm.
fn meta_agent(limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent =
        Agent::new(Scripted::new(Meta::default(), META_HOOKS), limits, seeds()).unwrap();
    let realm = match create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let handle = agent.interrupt_handle();
    meta(&mut agent).interrupt = Some(handle);
    (agent, realm)
}

fn meta(agent: &mut Agent<Scripted>) -> &mut Meta {
    agent.host_mut().state_mut::<Meta>()
}

/// The hook calls so far, taken from the host.
fn calls(agent: &mut Agent<Scripted>) -> Vec<String> {
    std::mem::take(&mut meta(agent).calls)
}

/// The modules the hook calls were given so far, taken from the host.
fn modules(agent: &mut Agent<Scripted>) -> Vec<ModuleRef> {
    std::mem::take(&mut meta(agent).modules)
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

/// The scoped handle of `module`.
fn module_ref(agent: &mut Agent<Scripted>, realm: &Realm, module: &Module) -> ModuleRef {
    agent
        .with_cx(realm, |cx| cx.module_ref(module))
        .unwrap()
        .unwrap()
}

/// `value` as ToString writes it.
fn text(agent: &mut Agent<Scripted>, realm: &Realm, root: &Root) -> String {
    agent
        .with_cx(realm, |cx| {
            let value = cx.get(root).unwrap();
            let string = cx.to_string(value).unwrap().unwrap();
            cx.to_rust_string_lossy(string).unwrap()
        })
        .unwrap()
}

/// `module` loaded (no hook call: it imports nothing) and linked.
fn linked(agent: &mut Agent<Scripted>, module: &Module) {
    let loaded = agent.load_requested_modules(module, None).unwrap();
    assert!(matches!(loaded, Outcome::Normal(_)), "{loaded:?}");
    let linked = agent.link(module).unwrap();
    assert!(matches!(linked, Outcome::Normal(())), "{linked:?}");
}

/// The linked `module` evaluated: `Fulfilled`, or `Rejected <value>` with the value as
/// ToString writes it, or the termination.
fn evaluated_linked(agent: &mut Agent<Scripted>, realm: &Realm, module: &Module) -> String {
    let promise = match agent.evaluate_module(module).unwrap() {
        Outcome::Normal(promise) => promise,
        Outcome::Terminated(termination) => return format!("{termination:?}"),
        other => panic!("evaluate_module answered {other:?}"),
    };
    match agent.promise_state(&promise).unwrap() {
        PromiseState::Pending => "Pending".to_string(),
        PromiseState::Fulfilled(_) => "Fulfilled".to_string(),
        PromiseState::Rejected(value) => format!("Rejected {}", text(agent, realm, &value)),
    }
}

/// `module` loaded, linked and evaluated, as [`evaluated_linked`] answers.
fn evaluated(agent: &mut Agent<Scripted>, realm: &Realm, module: &Module) -> String {
    linked(agent, module);
    evaluated_linked(agent, realm, module)
}

/// The outcome of the script `source`: `normal` or `throw` with the value as ToString writes
/// it, or the termination.
fn outcome(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> String {
    let script = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} answered {other:?}"),
    };
    let (kind, root) = match agent.evaluate_script(&script).unwrap() {
        Outcome::Normal(root) => ("normal", root),
        Outcome::Throw(root) => ("throw", root),
        Outcome::Terminated(termination) => return format!("{termination:?}"),
    };
    format!("{kind} {}", text(agent, realm, &root))
}

/// Make the object `host_finalize_import_meta` was given the global `finalized`.
fn define_finalized(agent: &mut Agent<Scripted>, realm: &Realm) {
    let finalized = meta(agent).finalized.take().unwrap();
    let global = agent.global_object(realm).unwrap();
    agent
        .with_cx(realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global object");
            };
            let value = cx.get(&finalized).unwrap();
            let key = PropertyKey::String(cx.new_string("finalized").unwrap());
            cx.set(global, key, value, true).unwrap().unwrap();
        })
        .unwrap();
}

/// The module of HOST-68: `import.meta` at the top level, in a function declaration, an arrow,
/// a class field initializer and a job (a `then` callback made in the module), and the function
/// kept for a call after the evaluation ended.
const SOURCE_68: &str = "var top = import.meta;
function f() { return import.meta; }
var arrow = () => import.meta;
class C { field = import.meta; }
globalThis.top = top;
globalThis.later = f;
globalThis.inModule = [top.answer, Object.getPrototypeOf(top) === null,
  Reflect.ownKeys(top).join(), import.meta === top, f() === top, arrow() === top,
  new C().field === top].join();
Promise.resolve().then(() => { globalThis.inJob = import.meta === top; });";

/// HOST-68: the first evaluation of `import.meta` in a module calls
/// `host_get_import_meta_properties` once with that module and then `host_finalize_import_meta`
/// once with the object and the module; the object has a null prototype and the returned
/// property, defined as CreateDataPropertyOrThrow defines it; a second evaluation calls
/// neither, from a function, an arrow and a class field initializer of the module, from a job
/// the module queued and from the function called after the evaluation ended, each reading
/// the same object.
#[test]
fn host_68_the_first_import_meta_calls_both_hooks_once() {
    let (mut agent, realm) = meta_agent(limits());
    meta(&mut agent).answer = Answer::One;
    let source = module(&mut agent, &realm, SOURCE_68);
    assert_eq!(evaluated(&mut agent, &realm, &source), "Fulfilled");
    assert_eq!(calls(&mut agent), ["properties", "finalize"]);
    let expected = module_ref(&mut agent, &realm, &source);
    assert_eq!(modules(&mut agent), [expected, expected]);
    define_finalized(&mut agent, &realm);
    assert_eq!(
        outcome(&mut agent, &realm, "inModule"),
        "normal 42,true,answer,true,true,true,true"
    );
    assert_eq!(
        outcome(
            &mut agent,
            &realm,
            "JSON.stringify(Object.getOwnPropertyDescriptor(top, 'answer'))"
        ),
        "normal {\"value\":42,\"writable\":true,\"enumerable\":true,\"configurable\":true}"
    );
    assert_eq!(
        outcome(&mut agent, &realm, "typeof inJob"),
        "normal undefined"
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        outcome(
            &mut agent,
            &realm,
            "[inJob, later() === top, top === finalized].join()"
        ),
        "normal true,true,true"
    );
    assert_eq!(calls(&mut agent), Vec::<String>::new());
}

/// Parse, load and link `import.meta;`, then evaluate it with the hook answering `answer`,
/// made by `make` after the link: the agent, the outcome of the evaluation and the hook calls.
fn faulted_by(
    make: impl FnOnce(&mut Agent<Scripted>, &Realm) -> Answer,
) -> (Agent<Scripted>, String, Vec<String>) {
    let (mut agent, realm) = meta_agent(limits());
    let source = module(&mut agent, &realm, "import.meta;");
    linked(&mut agent, &source);
    let answer = make(&mut agent, &realm);
    meta(&mut agent).answer = answer;
    let answered = match agent.evaluate_module(&source) {
        Ok(Outcome::Terminated(termination)) => format!("{termination:?}"),
        Ok(Outcome::Normal(_)) => "Normal".to_string(),
        Ok(Outcome::Throw(_)) => "Throw".to_string(),
        Err(error) => format!("Err({error:?})"),
    };
    let calls = calls(&mut agent);
    (agent, answered, calls)
}

/// A String of `agent`, released by a collection before it is answered: a stale handle.
fn released_string(agent: &mut Agent<Scripted>, realm: &Realm) -> StringRef {
    let stale = agent
        .with_cx(realm, |cx| cx.new_string("released").unwrap())
        .unwrap();
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    stale
}

/// HOST-224 (decision 6): a key or a value of the `Ok` vector of
/// `host_get_import_meta_properties` that is a released String (stale) or a handle of another
/// agent, alive there (foreign: a String key, an object value), first, in the middle or last of
/// three pairs, ends the evaluation of `import.meta` with `Terminated(EngineFault)` before
/// `host_finalize_import_meta` is called; `state()` then reads `Faulted`, the other agent stays
/// `Alive`, and nothing panics.
#[test]
fn host_224_a_stale_or_foreign_handle_from_import_meta_properties_faults_the_agent() {
    let (mut other, other_realm) = meta_agent(limits());
    let (foreign_key, foreign_object, _kept) = other
        .with_cx(&other_realm, |cx| {
            let key = cx.new_string("foreign").unwrap();
            let object = cx
                .new_host_object(HostObjectSpec {
                    prototype: Prototype::Null,
                    brand: Brand(1),
                    data: None,
                    error_kind: None,
                    overrides: None,
                })
                .unwrap()
                .unwrap();
            let kept = [
                cx.root(Value::String(key)).unwrap(),
                cx.root(Value::Object(object)).unwrap(),
            ];
            (key, object, kept)
        })
        .unwrap();
    for at in 0..3 {
        for kind in ["stale key", "stale value", "foreign key", "foreign value"] {
            let (agent, answered, calls) = faulted_by(|agent, realm| {
                let (key, value) = match kind {
                    "stale key" => (
                        Some(PropertyKey::String(released_string(agent, realm))),
                        Value::Number(2.0),
                    ),
                    "stale value" => (None, Value::String(released_string(agent, realm))),
                    "foreign key" => (Some(PropertyKey::String(foreign_key)), Value::Number(2.0)),
                    _ => (None, Value::Object(foreign_object)),
                };
                Answer::Bad { at, key, value }
            });
            assert_eq!(
                (kind, at, answered.as_str(), calls, agent.state()),
                (
                    kind,
                    at,
                    "EngineFault",
                    vec!["properties".to_string()],
                    AgentState::Faulted
                )
            );
        }
    }
    assert_eq!(other.state(), AgentState::Alive);
}

/// HOST-224 for a Symbol key, the one key whose handle `key_of` does not read: a released
/// Symbol and a Symbol of another agent, each the second of three keys, fault the agent before
/// `host_finalize_import_meta`. A released String key faults at the define even without the
/// key check.
#[test]
fn a_stale_or_foreign_symbol_key_faults_the_agent() {
    let symbol_at_1 = |key| Answer::Bad {
        at: 1,
        key: Some(key),
        value: Value::Number(2.0),
    };
    let (agent, answered, calls) = faulted_by(|agent, realm| {
        let script = match agent
            .parse_script(realm, Source::Utf8("Symbol('gone')"), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let root = match agent.evaluate_script(&script).unwrap() {
            Outcome::Normal(root) => root,
            other => panic!("{other:?}"),
        };
        let symbol = agent
            .with_cx(realm, |cx| match cx.get(&root).unwrap() {
                Value::Symbol(symbol) => symbol,
                other => panic!("{other:?}"),
            })
            .unwrap();
        drop(root);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let checked = agent
            .with_cx(realm, |cx| cx.root(Value::Symbol(symbol)).map(|_| ()))
            .unwrap();
        assert_eq!(checked, Err(HostError::StaleHandle));
        symbol_at_1(PropertyKey::Symbol(symbol))
    });
    assert_eq!(
        (answered.as_str(), calls),
        ("EngineFault", vec!["properties".to_string()])
    );
    assert_eq!(agent.state(), AgentState::Faulted);

    let (mut other, other_realm) = meta_agent(limits());
    let foreign = other
        .with_cx(&other_realm, |cx| {
            cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap()
        })
        .unwrap();
    let (agent, answered, calls) = faulted_by(|_, _| symbol_at_1(PropertyKey::Symbol(foreign)));
    assert_eq!(
        (answered.as_str(), calls),
        ("EngineFault", vec!["properties".to_string()])
    );
    assert_eq!(agent.state(), AgentState::Faulted);
    assert_eq!(other.state(), AgentState::Alive);
}

/// A `Throw` from `host_get_import_meta_properties` is thrown by `import.meta` (the draft's
/// HostGetImportMetaProperties answers a List; the hook's `Completion` is propagated as `?`):
/// a `catch` of the module gets the value and `host_finalize_import_meta` is not called. No
/// object is kept, so the next evaluation in that module calls the hook again; uncaught, the
/// throw rejects the module's promise with the value.
#[test]
fn a_throw_from_import_meta_properties_is_thrown_by_import_meta() {
    let (mut agent, realm) = meta_agent(limits());
    meta(&mut agent).answer = Answer::Throw;
    let source = module(
        &mut agent,
        &realm,
        "try { import.meta; globalThis.reached = true; } catch (e) { globalThis.caught = e; }
         globalThis.again = () => import.meta;",
    );
    assert_eq!(evaluated(&mut agent, &realm, &source), "Fulfilled");
    assert_eq!(calls(&mut agent), ["properties"]);
    assert_eq!(
        outcome(&mut agent, &realm, "typeof reached + ' ' + caught"),
        "normal undefined refused"
    );
    meta(&mut agent).answer = Answer::One;
    assert_eq!(
        outcome(
            &mut agent,
            &realm,
            "[again().answer, again() === again()].join()"
        ),
        "normal 42,true"
    );
    assert_eq!(calls(&mut agent), ["properties", "finalize"]);

    meta(&mut agent).answer = Answer::Throw;
    let uncaught = module(&mut agent, &realm, "import.meta; globalThis.after = true;");
    assert_eq!(evaluated(&mut agent, &realm, &uncaught), "Rejected refused");
    assert_eq!(calls(&mut agent), ["properties"]);
    assert_eq!(
        outcome(&mut agent, &realm, "typeof after"),
        "normal undefined"
    );
}

/// Each module has an `import.meta` object of its own, made at its first evaluation in that
/// module with the hooks given that module; the object lives with the module record: after a
/// collection, the arrow a module left reads its object, which nothing but the record holds, as
/// it was, and no hook is called again.
#[test]
fn each_module_has_its_own_import_meta() {
    let (mut agent, realm) = meta_agent(limits());
    let first = module(
        &mut agent,
        &realm,
        "globalThis.a = import.meta; globalThis.af = () => import.meta;",
    );
    let second = module(
        &mut agent,
        &realm,
        "import.meta.tag = 'b'; globalThis.bf = () => import.meta;",
    );
    assert_eq!(evaluated(&mut agent, &realm, &first), "Fulfilled");
    assert_eq!(evaluated(&mut agent, &realm, &second), "Fulfilled");
    assert_eq!(
        calls(&mut agent),
        ["properties", "finalize", "properties", "finalize"]
    );
    let (a, b) = (
        module_ref(&mut agent, &realm, &first),
        module_ref(&mut agent, &realm, &second),
    );
    assert_ne!(a, b);
    assert_eq!(modules(&mut agent), [a, a, b, b]);
    assert_eq!(
        outcome(
            &mut agent,
            &realm,
            "[a === af(), a !== bf(), bf().tag, 'tag' in a].join()"
        ),
        "normal true,true,b,false"
    );
    // The root the finalize hook took of the second object goes, so only the record holds it.
    meta(&mut agent).finalized = None;
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        outcome(&mut agent, &realm, "[bf().tag, af() === a].join()"),
        "normal b,true"
    );
    assert_eq!(calls(&mut agent), Vec::<String>::new());
}

/// Each pair is defined by CreateDataPropertyOrThrow in the vector's order on an ordinary
/// object: an index key first in `Reflect.ownKeys`, a key given twice keeps its first place and
/// the second value, `__proto__` is an own data property and sets no prototype, a Symbol key
/// last; a script then adds, deletes and freezes, and the next `import.meta` answers that same
/// object.
#[test]
fn properties_are_defined_in_order_on_an_ordinary_object() {
    let (mut agent, realm) = meta_agent(limits());
    meta(&mut agent).answer = Answer::Ordered;
    let source = module(
        &mut agent,
        &realm,
        "var m = import.meta;
         globalThis.r = [Reflect.ownKeys(m).map(String).join(), m.b, m.__proto__,
           Object.getPrototypeOf(m) === null, Object.prototype.toString.call(m),
           Object.isExtensible(m)].join();
         m.x = 1; delete m.a; Object.freeze(m);
         globalThis.s = [import.meta === m, import.meta.x, 'a' in import.meta,
           Object.isFrozen(import.meta)].join();",
    );
    assert_eq!(evaluated(&mut agent, &realm, &source), "Fulfilled");
    assert_eq!(
        outcome(&mut agent, &realm, "r + ' ' + s"),
        "normal 0,b,__proto__,a,Symbol(Symbol.toStringTag),5,3,true,[object Meta],true \
         true,1,false,true"
    );
    assert_eq!(calls(&mut agent), ["properties", "finalize"]);
}

/// The module of the termination tests: it keeps a reader of `import.meta`, evaluates it, and
/// marks that the statement after it ran.
const SOURCE_AFTER: &str =
    "globalThis.f = () => import.meta; import.meta; globalThis.after = true;";

/// An interrupt that `host_finalize_import_meta` sets ends the run at the check after the hook
/// returns, as every other hook site of the engine reads the flag after its hook
/// (`object/private_names.rs`, `object/host_overrides.rs`; HOST-96, HOST-168): the statement
/// after `import.meta` does not run, no object is kept (the draft stores it after the hook,
/// step 4.e), and the next read calls both hooks again.
#[test]
fn an_interrupt_set_in_host_finalize_import_meta_ends_the_run() {
    let (mut agent, realm) = meta_agent(limits());
    meta(&mut agent).interrupt_in = "finalize";
    meta(&mut agent).answer = Answer::One;
    let source = module(&mut agent, &realm, SOURCE_AFTER);
    let answered = evaluated(&mut agent, &realm, &source);
    let calls_first = calls(&mut agent);
    let pending = agent.interrupt_handle().is_set();
    agent.interrupt_handle().clear();
    meta(&mut agent).interrupt_in = "";
    let after = outcome(&mut agent, &realm, "typeof after");
    let again = outcome(&mut agent, &realm, "f().answer");
    let calls_again = calls(&mut agent);
    assert_eq!(
        (
            answered.as_str(),
            calls_first,
            pending,
            after.as_str(),
            again.as_str(),
            calls_again
        ),
        (
            "Interrupted",
            vec!["properties".to_string(), "finalize".to_string()],
            false,
            "normal undefined",
            "normal 42",
            vec!["properties".to_string(), "finalize".to_string()]
        )
    );
}

/// An interrupt that `host_get_import_meta_properties` sets before it answers a `Throw` ends
/// the run: the thrown value reaches no `catch` (HOST-216 and HOST-221 for a host function,
/// `ensure_can_add_private_element` for a hook: the flag is read after the hook, a throw
/// included), and the flag is clear after. The run ends at the read after the hook, so it
/// spends the steps of a run whose hook answers an empty list: the `catch` block spends none.
#[test]
fn an_interrupt_set_in_a_throwing_properties_hook_reaches_no_catch() {
    let mut steps = Vec::new();
    for answer in [Answer::Throw, Answer::Nothing] {
        let (mut agent, realm) = meta_agent(limits());
        meta(&mut agent).interrupt_in = "properties";
        meta(&mut agent).answer = answer;
        let source = module(
            &mut agent,
            &realm,
            "try { import.meta; } catch (e) { globalThis.caught = e; } globalThis.after = true;",
        );
        let answered = evaluated(&mut agent, &realm, &source);
        steps.push(agent.last_entry_steps().unwrap());
        let calls = calls(&mut agent);
        let pending = agent.interrupt_handle().is_set();
        agent.interrupt_handle().clear();
        let read = outcome(&mut agent, &realm, "typeof caught + ' ' + typeof after");
        assert_eq!(
            (
                format!("{answer:?}"),
                answered.as_str(),
                calls,
                pending,
                read.as_str()
            ),
            (
                format!("{answer:?}"),
                "Interrupted",
                vec!["properties".to_string()],
                false,
                "normal undefined undefined"
            )
        );
    }
    assert_eq!(steps[0], steps[1], "{steps:?}");
}

/// An interrupt that `host_get_import_meta_properties` sets before it answers `Ok`, a list of
/// one pair or an empty one, ends the run at the read of the flag after the hook, as for a
/// `Throw`: no property is defined, no object is kept, `host_finalize_import_meta` is not
/// called, the flag is clear after, and the next read calls both hooks.
#[test]
fn an_interrupt_set_in_the_properties_hook_keeps_no_object() {
    for answer in [Answer::One, Answer::Nothing] {
        let (mut agent, realm) = meta_agent(limits());
        meta(&mut agent).interrupt_in = "properties";
        meta(&mut agent).answer = answer;
        let source = module(&mut agent, &realm, SOURCE_AFTER);
        let answered = evaluated(&mut agent, &realm, &source);
        let calls_first = calls(&mut agent);
        let pending = agent.interrupt_handle().is_set();
        meta(&mut agent).interrupt_in = "";
        meta(&mut agent).answer = Answer::One;
        let after = outcome(&mut agent, &realm, "typeof after");
        let again = outcome(&mut agent, &realm, "[f().answer, f() === f()].join()");
        assert_eq!(
            (
                format!("{answer:?}"),
                answered.as_str(),
                calls_first,
                pending,
                after.as_str(),
                again.as_str()
            ),
            (
                format!("{answer:?}"),
                "Interrupted",
                vec!["properties".to_string()],
                false,
                "normal undefined",
                "normal 42,true"
            )
        );
        assert_eq!(calls(&mut agent), ["properties", "finalize"]);
    }
}

/// A termination inside either hook (its own `charge_host_bytes` passes the memory budget,
/// and the hook ignores that and returns) ends the run with `Terminated(MemoryBudget)`: the
/// statement after `import.meta` does not run, nothing is kept, and the next read calls both
/// hooks again (decision 10: a terminated run ignores what the hook answered). A properties
/// hook that answers an empty list after the termination still ends the run before
/// `host_finalize_import_meta`.
#[test]
fn a_termination_inside_either_hook_keeps_no_object() {
    for (hook, answer, expected_calls) in [
        ("properties", Answer::One, 1),
        ("properties", Answer::Nothing, 1),
        ("finalize", Answer::One, 2),
    ] {
        let (mut agent, realm) = meta_agent(limits());
        meta(&mut agent).terminate_in = hook;
        meta(&mut agent).answer = answer;
        let source = module(&mut agent, &realm, SOURCE_AFTER);
        let answered = evaluated(&mut agent, &realm, &source);
        let calls_first = calls(&mut agent).len();
        meta(&mut agent).terminate_in = "";
        meta(&mut agent).answer = Answer::One;
        let after = outcome(&mut agent, &realm, "typeof after");
        let again = outcome(&mut agent, &realm, "[f().answer, f() === f()].join()");
        let calls_again = calls(&mut agent);
        assert_eq!(
            (
                hook,
                format!("{answer:?}"),
                answered.as_str(),
                calls_first,
                after.as_str(),
                again.as_str(),
                calls_again
            ),
            (
                hook,
                format!("{answer:?}"),
                "MemoryBudget",
                expected_calls,
                "normal undefined",
                "normal 42,true",
                vec!["properties".to_string(), "finalize".to_string()]
            )
        );
    }
}

/// The number of pairs of [`a_properties_list_over_the_memory_budget_keeps_no_object`].
const MANY: usize = 10_000;

/// An agent with `memory_bytes`, its hook answering [`MANY`] pairs of Strings `k0`, `k1`, …
/// made and rooted here, the module [`SOURCE_AFTER`] (to warm the arenas up and leave a reader
/// of its `import.meta`) and the module `import.meta; globalThis.after = true;`, which makes
/// nothing before `import.meta`, both linked, after a collection.
fn many_agent(memory_bytes: u64) -> (Agent<Scripted>, Realm, Module, Module) {
    let (mut agent, realm) = meta_agent(Limits {
        memory_bytes,
        ..limits()
    });
    let (keys, kept): (Vec<StringRef>, Vec<Root>) = agent
        .with_cx(&realm, |cx| {
            (0..MANY)
                .map(|index| {
                    let key = cx.new_string(&format!("k{index}")).unwrap();
                    (key, cx.root(Value::String(key)).unwrap())
                })
                .unzip()
        })
        .unwrap();
    let state = meta(&mut agent);
    state.answer = Answer::Many;
    state.keys = keys;
    state.kept = kept;
    let warm = module(&mut agent, &realm, SOURCE_AFTER);
    let target = module(&mut agent, &realm, "import.meta; globalThis.after = true;");
    linked(&mut agent, &warm);
    linked(&mut agent, &target);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    (agent, realm, warm, target)
}

/// A properties hook that answers [`MANY`] pairs against a memory budget that cannot hold their
/// properties ends the evaluation in `Terminated(MemoryBudget)` before
/// `host_finalize_import_meta`; the module keeps no object, so after a collection the heap is
/// charged the bytes it was before the evaluation, the statement after `import.meta` did not
/// run, and the next read calls both hooks. The budget lies halfway between the bytes before an
/// evaluation and after one that defined all the pairs, read in an agent with room; a first
/// evaluation in another module, ended by the same budget, grows the arenas to what such a run
/// takes and leaves the reader `f` of its own `import.meta`, so that the two readings compare
/// the records alone.
#[test]
fn a_properties_list_over_the_memory_budget_keeps_no_object() {
    let (mut room, realm, warm, _) = many_agent(limits().memory_bytes);
    let start = room.heap_bytes().unwrap();
    assert_eq!(evaluated_linked(&mut room, &realm, &warm), "Fulfilled");
    let full = room.heap_bytes().unwrap();
    assert!(full > start, "{start} {full}");
    let budget = start + (full - start) / 2;

    let (mut agent, realm, warm, target) = many_agent(budget);
    assert_eq!(evaluated_linked(&mut agent, &realm, &warm), "MemoryBudget");
    assert_eq!(calls(&mut agent), ["properties"]);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        evaluated_linked(&mut agent, &realm, &target),
        "MemoryBudget"
    );
    assert_eq!(calls(&mut agent), ["properties"]);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(agent.heap_bytes().unwrap(), before);
    meta(&mut agent).answer = Answer::One;
    assert_eq!(
        outcome(&mut agent, &realm, "typeof after + ' ' + f().answer"),
        "normal undefined 42"
    );
    assert_eq!(calls(&mut agent), ["properties", "finalize"]);
}

/// The steps of the evaluation of the module `source` with the hook answering `answer`, under
/// `steps_per_entry` (`None`: the shared limits), as `last_entry_steps()` reads them, with the
/// evaluation's outcome and the hook calls.
fn steps_of(
    source: &str,
    answer: Answer,
    steps_per_entry: Option<u64>,
) -> (u64, String, Vec<String>) {
    let limits = match steps_per_entry {
        Some(steps_per_entry) => Limits {
            steps_per_entry,
            ..limits()
        },
        None => limits(),
    };
    let (mut agent, realm) = meta_agent(limits);
    meta(&mut agent).answer = answer;
    let source = module(&mut agent, &realm, source);
    let answered = evaluated(&mut agent, &realm, &source);
    let steps = agent.last_entry_steps().unwrap();
    (steps, answered, calls(&mut agent))
}

/// HOST-211's rule for the two hooks: the first evaluation of `import.meta` charges one step
/// before `host_get_import_meta_properties`, one for each property it defines and one before
/// `host_finalize_import_meta` (`this;` and `import.meta;` compile to the same number of
/// instructions). With the budget one step short of the evaluation's, it ends in
/// `Terminated(StepBudget)` after both hooks; at the step of the instruction itself, before
/// either (between the hooks: [`a_budget_at_the_step_before_the_finalize_hook_ends_before_it`]
/// with no property, [`a_step_budget_between_the_hooks_keeps_no_object`] with one).
#[test]
fn import_meta_charges_a_step_for_each_hook_call() {
    let (plain, answered, called) = steps_of("this;", Answer::Nothing, None);
    assert_eq!((answered.as_str(), called.len()), ("Fulfilled", 0));
    let (meta_steps, answered, called) = steps_of("import.meta;", Answer::Nothing, None);
    assert_eq!(answered, "Fulfilled");
    assert_eq!(called, ["properties", "finalize"]);
    assert_eq!(meta_steps, plain + 2);
    let (three, answered, _) = steps_of("import.meta;", Answer::Three, None);
    assert_eq!(answered, "Fulfilled");
    assert_eq!(three, plain + 5);

    // Three instructions follow `ImportMeta` (and `Undefined` in `this;`): `Pop`, then the
    // body's `Undefined` and `Return`; so the step of `ImportMeta` itself is step `plain - 3`.
    let at_instruction = plain - 3;
    let budget = |steps| steps_of("import.meta;", Answer::Nothing, Some(steps));
    let (_, answered, called) = budget(plain + 2);
    assert_eq!((answered.as_str(), called.len()), ("Fulfilled", 2));
    let (_, answered, called) = budget(plain + 1);
    assert_eq!((answered.as_str(), called.len()), ("StepBudget", 2));
    let (_, answered, called) = budget(at_instruction);
    assert_eq!((answered.as_str(), called.len()), ("StepBudget", 0));
}

/// HOST-211 between the hooks: with the budget at the step of the first hook, the entry ends in
/// `StepBudget` after `host_get_import_meta_properties` and before the property and the second
/// hook; nothing is kept, and the next entry calls the first hook again and keeps the object.
#[test]
fn a_step_budget_between_the_hooks_keeps_no_object() {
    let pad = "void 0;".repeat(20);
    let (plain, answered, _) = steps_of(
        &format!("{pad} globalThis.g = () => import.meta; this;"),
        Answer::One,
        None,
    );
    assert_eq!(answered, "Fulfilled");
    let at_instruction = plain - 3;
    let (mut agent, realm) = meta_agent(Limits {
        steps_per_entry: at_instruction + 1,
        ..limits()
    });
    meta(&mut agent).answer = Answer::One;
    let source = module(
        &mut agent,
        &realm,
        &format!("{pad} globalThis.g = () => import.meta; import.meta;"),
    );
    let answered = evaluated(&mut agent, &realm, &source);
    let calls_first = calls(&mut agent);
    let again = outcome(&mut agent, &realm, "[g().answer, g() === g()].join()");
    assert_eq!(
        (answered.as_str(), calls_first, again.as_str()),
        (
            "StepBudget",
            vec!["properties".to_string()],
            "normal 42,true"
        )
    );
    assert_eq!(calls(&mut agent), ["properties", "finalize"]);
}

/// HOST-211 at the step charged before `host_finalize_import_meta`, with no property between
/// the hooks: with `steps_per_entry` at that step the run ends in `StepBudget` after the first
/// hook and before the second is called, so the step is charged before the call.
#[test]
fn a_budget_at_the_step_before_the_finalize_hook_ends_before_it() {
    let (plain, answered, _) = steps_of("this;", Answer::Nothing, None);
    assert_eq!(answered, "Fulfilled");
    let at_instruction = plain - 3;
    let (_, answered, called) = steps_of("import.meta;", Answer::Nothing, Some(at_instruction + 1));
    assert_eq!(
        (answered.as_str(), called),
        ("StepBudget", vec!["properties".to_string()])
    );
}

/// A hook that sets the interrupt and then makes an agent call that reads the flag
/// (`parse_module` answers `Terminated(Interrupted)` and clears it) leaves the termination
/// sticky: the run ends with `Interrupted` before `host_finalize_import_meta` (properties
/// hook, which then answers an empty list) or before step 4.e (finalize hook), no script code
/// runs after it, the flag is clear, and the next entry calls both hooks and keeps the object,
/// which a third read answers with no hook call.
#[test]
fn an_interrupt_an_agent_call_in_a_hook_consumed_ends_the_run() {
    for (hook, answer, first) in [
        (
            "properties",
            Answer::Nothing,
            vec!["properties".to_string()],
        ),
        (
            "finalize",
            Answer::One,
            vec!["properties".to_string(), "finalize".to_string()],
        ),
    ] {
        let (mut agent, realm) = meta_agent(limits());
        let realm_ref = agent
            .with_cx(&realm, |cx| cx.realm_ref(&realm))
            .unwrap()
            .unwrap();
        let state = meta(&mut agent);
        state.realm = Some(realm_ref);
        state.parse_in = hook;
        state.answer = answer;
        let source = module(&mut agent, &realm, SOURCE_AFTER);
        let answered = evaluated(&mut agent, &realm, &source);
        let pending = agent.interrupt_handle().is_set();
        let calls_first = calls(&mut agent);
        let state = meta(&mut agent);
        let parsed = std::mem::take(&mut state.parsed);
        state.parse_in = "";
        state.answer = Answer::One;
        let after = outcome(&mut agent, &realm, "typeof after");
        let again = outcome(&mut agent, &realm, "[f().answer, f() === f()].join()");
        let calls_again = calls(&mut agent);
        let third = outcome(&mut agent, &realm, "f().answer");
        let calls_third = calls(&mut agent);
        assert_eq!(
            (
                hook,
                answered.as_str(),
                calls_first,
                parsed,
                pending,
                after.as_str(),
                again.as_str(),
                calls_again,
                third.as_str(),
                calls_third
            ),
            (
                hook,
                "Interrupted",
                first,
                vec!["Interrupted".to_string()],
                false,
                "normal undefined",
                "normal 42,true",
                vec!["properties".to_string(), "finalize".to_string()],
                "normal 42",
                Vec::<String>::new()
            )
        );
    }
}
