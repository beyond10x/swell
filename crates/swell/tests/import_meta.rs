//! `import.meta` (ECMA-262 13.3.12.1, `#sec-meta-properties-runtime-semantics-evaluation`;
//! `docs/design/host-interface.md`, section 9, HOST-68 and HOST-224): the first evaluation of
//! `import.meta` in a module makes an object with a null prototype, charges a step and calls
//! `host_get_import_meta_properties` with the module (`#sec-hostgetimportmetaproperties`),
//! defines each property it answers, charges a step and calls `host_finalize_import_meta`
//! (`#sec-hostfinalizeimportmeta`), and keeps the object in the module record; every later
//! evaluation in that module, at the top level, in a function, an arrow, a class field
//! initializer or a job, answers the kept object and calls no hook. A handle of the hook's
//! answer that is stale or of another agent faults the agent (decision 6). Written by
//! `story:import-meta`. Run also with the feature `collect-every-safe-point`.
//!
//! The modules of these tests import nothing, so `load_requested_modules` calls no hook and
//! fulfils at once; a module is parsed, loaded, linked and evaluated by [`evaluated`].
#![cfg(test)]

use crate::support;

use support::host::{create_realm, limits, seeds};
use support::scripted::{Hooks, Scripted};
use swell::{
    Abrupt, Agent, AgentState, Brand, Completion, HookCx, HostObjectSpec, Job, Limits, LoadRequest,
    Module, ModuleRef, ObjectRef, Outcome, Parsed, PromiseState, PropertyKey, Prototype, Realm,
    Root, Source, StringRef, Value,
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
    /// One property whose key is this String, released before the call, with the Number 1.
    StaleKey(StringRef),
    /// One property `k` whose value is this object of another agent.
    ForeignValue(ObjectRef),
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
}

fn host_get_import_meta_properties(
    cx: &mut HookCx<'_, Scripted>,
    module: ModuleRef,
) -> Completion<Vec<(PropertyKey, Value)>> {
    let state = cx.host_mut().state_mut::<Meta>();
    state.calls.push("properties".to_string());
    state.modules.push(module);
    let answer = state.answer;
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
        Answer::StaleKey(stale) => Ok(vec![(PropertyKey::String(stale), Value::Number(1.0))]),
        Answer::ForeignValue(object) => Ok(vec![(named(cx, "k")?, Value::Object(object))]),
    }
}

fn host_finalize_import_meta(cx: &mut HookCx<'_, Scripted>, object: ObjectRef, module: ModuleRef) {
    let root = cx.root(Value::Object(object)).unwrap();
    let state = cx.host_mut().state_mut::<Meta>();
    state.calls.push("finalize".to_string());
    state.modules.push(module);
    state.finalized = Some(root);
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
const HOOKS: Hooks = Hooks {
    host_get_import_meta_properties,
    host_finalize_import_meta,
    host_enqueue_generic_job,
    host_enqueue_timeout_job,
    host_enqueue_finalization_registry_cleanup_job,
    host_load_imported_module,
    host_system_utc_epoch_nanoseconds,
    ..Hooks::PROVIDED
};

/// An agent of the host of these tests with `limits`, and a realm.
fn meta_agent(limits: Limits) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Meta::default(), HOOKS), limits, seeds()).unwrap();
    let realm = match create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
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

/// `module` loaded (no hook call: it imports nothing), linked and evaluated: `Fulfilled`, or
/// `Rejected <value>` with the value as ToString writes it, or the termination.
fn evaluated(agent: &mut Agent<Scripted>, realm: &Realm, module: &Module) -> String {
    let loaded = agent.load_requested_modules(module, None).unwrap();
    assert!(matches!(loaded, Outcome::Normal(_)), "{loaded:?}");
    let linked = agent.link(module).unwrap();
    assert!(matches!(linked, Outcome::Normal(())), "{linked:?}");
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
    let loaded = agent.load_requested_modules(&source, None).unwrap();
    assert!(matches!(loaded, Outcome::Normal(_)), "{loaded:?}");
    let linked = agent.link(&source).unwrap();
    assert!(matches!(linked, Outcome::Normal(())), "{linked:?}");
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

/// HOST-224 (decision 6): a key of the `Ok` vector of `host_get_import_meta_properties` that
/// is a released String, and a value that is an object of another agent, alive there, each end
/// the evaluation of `import.meta` with `Terminated(EngineFault)` before
/// `host_finalize_import_meta` is called; `state()` then reads `Faulted`, and nothing panics.
#[test]
fn host_224_a_stale_or_foreign_handle_from_import_meta_properties_faults_the_agent() {
    let (agent, answered, calls) = faulted_by(|agent, realm| {
        let stale = agent
            .with_cx(realm, |cx| cx.new_string("released").unwrap())
            .unwrap();
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        Answer::StaleKey(stale)
    });
    assert_eq!(
        (answered.as_str(), calls),
        ("EngineFault", vec!["properties".to_string()])
    );
    assert_eq!(agent.state(), AgentState::Faulted);

    let (mut other, other_realm) = meta_agent(limits());
    let (foreign, _kept) = other
        .with_cx(&other_realm, |cx| {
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
            (object, cx.root(Value::Object(object)).unwrap())
        })
        .unwrap();
    let (agent, answered, calls) = faulted_by(|_, _| Answer::ForeignValue(foreign));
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
/// instructions). With the budget at the step before the second hook the evaluation ends in
/// `Terminated(StepBudget)` after the first hook and before the second; one step lower, before
/// either.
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
    let (_, answered, called) = budget(at_instruction + 1);
    assert_eq!(
        (answered.as_str(), called),
        ("StepBudget", vec!["properties".to_string()])
    );
    let (_, answered, called) = budget(at_instruction);
    assert_eq!((answered.as_str(), called.len()), ("StepBudget", 0));
}
