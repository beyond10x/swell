//! Host objects: brand, host data and `trace` (`docs/design/host-interface.md`, decision 15),
//! and a handle the host keeps without a root (decision 4, HOST-178). Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use support::host::TestHost;
use support::script::{Outcome as Shown, define_function, eval_text, nothing};
use swell::{
    Abrupt, Agent, AgentState, Brand, Completion, Cx, GlobalObjects, HookCx, HostCall, HostData,
    HostError, HostIntrinsic, HostObjectSpec, ObjectRef, Outcome, Parsed, PropertyDescriptor,
    PropertyKey, Prototype, Realm, RealmRef, Root, Source, SymbolRef, Termination, Tracer, Value,
    WellKnownSymbol,
};
use swell::{
    BINDINGS_REALM_LIVE_BYTES, HOST_FUNCTION_LIVE_BYTES, HOST_OBJECT_LIVE_BYTES,
    PROPERTY_LIVE_BYTES,
};

const NODE: Brand = Brand(1);
const OTHER: Brand = Brand(2);

struct Node {
    id: u32,
}

impl HostData for Node {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

struct Text;

impl HostData for Text {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// Host data that holds two objects and lists only the first in its trace.
struct Holder {
    listed: Option<ObjectRef>,
    _unlisted: Option<ObjectRef>,
}

impl HostData for Holder {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if let Some(object) = self.listed {
            tracer.value(Value::Object(object));
        }
    }
}

/// Host data that counts its drops.
struct Counted {
    drops: Rc<Cell<u32>>,
}

impl HostData for Counted {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

fn spec(brand: Brand, data: Option<Box<dyn HostData>>) -> HostObjectSpec<TestHost> {
    HostObjectSpec {
        prototype: Prototype::Null,
        brand,
        data,
        error_kind: None,
        overrides: None,
    }
}

/// HOST-108: `host_data::<T>` with the object's own brand and type returns `Some`, and with
/// another brand, another type, or an object that carries no such data, `Ok(None)`.
#[test]
fn host_108_host_data_checks_brand_and_type() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    agent
        .with_cx(&realm, |cx| {
            let node = cx
                .new_host_object(spec(NODE, Some(Box::new(Node { id: 7 }))))
                .unwrap()
                .unwrap();
            let bare = cx.new_host_object(spec(NODE, None)).unwrap().unwrap();

            assert_eq!(cx.brand(node), Ok(Some(NODE)));
            assert_eq!(
                cx.host_data::<Node>(node, NODE).unwrap().map(|n| n.id),
                Some(7)
            );
            assert!(cx.host_data::<Node>(node, OTHER).unwrap().is_none());
            assert!(cx.host_data::<Text>(node, NODE).unwrap().is_none());
            assert!(cx.host_data::<Node>(bare, NODE).unwrap().is_none());

            cx.host_data_mut::<Node>(node, NODE).unwrap().unwrap().id = 8;
            assert!(cx.host_data_mut::<Node>(node, OTHER).unwrap().is_none());
            assert!(cx.host_data_mut::<Text>(node, NODE).unwrap().is_none());
            assert_eq!(
                cx.host_data::<Node>(node, NODE).unwrap().map(|n| n.id),
                Some(8)
            );
        })
        .unwrap();

    // A handle of another agent is refused, not read.
    let mut other = support::host::agent().unwrap();
    let other_realm = support::host::realm(&mut other);
    let node = agent
        .with_cx(&realm, |cx| {
            cx.new_host_object(spec(NODE, Some(Box::new(Node { id: 1 }))))
                .unwrap()
                .unwrap()
        })
        .unwrap();
    other
        .with_cx(&other_realm, |cx| {
            assert_eq!(cx.brand(node), Err(HostError::ForeignHandle));
            assert!(matches!(
                cx.host_data::<Node>(node, NODE),
                Err(HostError::ForeignHandle)
            ));
        })
        .unwrap();
}

/// HOST-109: an object reachable only through a value that a host object's `trace` lists
/// survives `collect`; the same kind of object held but not listed is freed by it.
#[test]
fn host_109_trace_keeps_listed_values() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let (_root, listed, unlisted) = agent
        .with_cx(&realm, |cx| {
            let listed = cx.new_host_object(spec(NODE, None)).unwrap().unwrap();
            let unlisted = cx.new_host_object(spec(NODE, None)).unwrap().unwrap();
            let holder = cx
                .new_host_object(spec(
                    OTHER,
                    Some(Box::new(Holder {
                        listed: Some(listed),
                        _unlisted: Some(unlisted),
                    })),
                ))
                .unwrap()
                .unwrap();
            (cx.root(Value::Object(holder)).unwrap(), listed, unlisted)
        })
        .unwrap();

    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    agent
        .with_cx(&realm, |cx| {
            assert_eq!(cx.brand(listed), Ok(Some(NODE)));
            assert_eq!(cx.brand(unlisted), Err(HostError::StaleHandle));
        })
        .unwrap();
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Host data that holds a String and a Symbol it lists in its trace, and a String it does not.
struct Keeper {
    string: Value,
    symbol: Value,
    _unlisted: Value,
}

impl HostData for Keeper {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        tracer.value(self.string);
        tracer.value(self.symbol);
    }
}

/// The host function `get`: the Symbol the `Keeper` of the host's first kept object holds.
fn kept_symbol(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    let holder = cx.host().kept.first().copied().flatten().unwrap();
    Ok(cx
        .host_data::<Keeper>(holder, OTHER)
        .unwrap()
        .unwrap()
        .symbol)
}

/// HOST-218: a String with a lone surrogate and a Symbol, each kept only in a host object's
/// data and listed by its `trace` with `Tracer::value`, survive `collect`; a String kept the
/// same way but not listed is freed by it.
#[test]
fn host_218_trace_keeps_a_listed_string_and_symbol() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_function(&mut agent, &realm, "get", 0, kept_symbol, false);
    let made: Vec<Root> = [
        "String.fromCharCode(0x61, 0xD800)",
        "Symbol(\"d\")",
        "String.fromCharCode(0x62, 0xD800)",
    ]
    .iter()
    .map(
        |source| match support::script::eval(&mut agent, &realm, source) {
            Outcome::Normal(root) => root,
            other => panic!("{source:?} answered {other:?}"),
        },
    )
    .collect();
    let (_root, string, unlisted) = agent
        .with_cx(&realm, |cx| {
            let values: Vec<Value> = made.iter().map(|root| cx.get(root).unwrap()).collect();
            let (Value::String(string), Value::Symbol(_), Value::String(unlisted)) =
                (values[0], values[1], values[2])
            else {
                panic!("the scripts made {values:?}");
            };
            let holder = cx
                .new_host_object(spec(
                    OTHER,
                    Some(Box::new(Keeper {
                        string: values[0],
                        symbol: values[1],
                        _unlisted: values[2],
                    })),
                ))
                .unwrap()
                .unwrap();
            cx.host_mut().kept = vec![Some(holder)];
            (cx.root(Value::Object(holder)).unwrap(), string, unlisted)
        })
        .unwrap();
    drop(made);

    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    agent
        .with_cx(&realm, |cx| {
            assert_eq!(cx.to_utf16(string), Ok(vec![0x61, 0xD800]));
            assert_eq!(cx.to_utf16(unlisted), Err(HostError::StaleHandle));
        })
        .unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "get().description"),
        Shown::Normal("\"d\"".to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// HOST-110: a `trace` that lists a stale handle makes `collect` answer
/// `Terminated(EngineFault)`, and the agent is faulted after it.
#[test]
fn host_110_trace_of_a_stale_handle_faults_collect() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let freed = agent
        .with_cx(&realm, |cx| {
            cx.new_host_object(spec(NODE, None)).unwrap().unwrap()
        })
        .unwrap();
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        agent.with_cx(&realm, |cx| cx.brand(freed)).unwrap(),
        Err(HostError::StaleHandle)
    );

    let _root = agent
        .with_cx(&realm, |cx| {
            let holder = cx
                .new_host_object(spec(
                    OTHER,
                    Some(Box::new(Holder {
                        listed: Some(freed),
                        _unlisted: None,
                    })),
                ))
                .unwrap()
                .unwrap();
            cx.root(Value::Object(holder)).unwrap()
        })
        .unwrap();

    assert!(matches!(
        agent.collect(),
        Ok(Outcome::Terminated(Termination::EngineFault))
    ));
    assert_eq!(agent.state(), AgentState::Faulted);
    assert!(matches!(agent.collect(), Err(HostError::Faulted)));
    assert!(matches!(
        agent.with_cx(&realm, |_| ()),
        Err(HostError::Faulted)
    ));
    assert_eq!(agent.heap_bytes(), Err(HostError::Faulted));
}

/// HOST-111: the host data of a freed host object is dropped by the `collect` that frees the
/// object, and not before.
#[test]
fn host_111_host_data_is_dropped_with_its_object() {
    let drops = Rc::new(Cell::new(0));
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let root = agent
        .with_cx(&realm, |cx| {
            let kept = cx
                .new_host_object(spec(
                    NODE,
                    Some(Box::new(Counted {
                        drops: drops.clone(),
                    })),
                ))
                .unwrap()
                .unwrap();
            cx.new_host_object(spec(
                NODE,
                Some(Box::new(Counted {
                    drops: drops.clone(),
                })),
            ))
            .unwrap()
            .unwrap();
            cx.root(Value::Object(kept)).unwrap()
        })
        .unwrap();
    assert_eq!(
        drops.get(),
        0,
        "no host data is dropped before a collection"
    );

    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        drops.get(),
        1,
        "the collection drops the data of the object it frees"
    );

    drop(root);
    assert_eq!(drops.get(), 1, "dropping a root frees nothing by itself");
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(drops.get(), 2);
    assert_eq!(
        agent.host().calls,
        Vec::<String>::new(),
        "collect called no hook"
    );
}

/// A host object's prototype is traced: an object reachable only as the prototype of a rooted
/// host object survives `collect`.
#[test]
fn a_prototype_is_kept_by_its_object() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let (_root, prototype) = agent
        .with_cx(&realm, |cx| {
            let prototype = cx.new_host_object(spec(OTHER, None)).unwrap().unwrap();
            let object = cx
                .new_host_object(HostObjectSpec {
                    prototype: Prototype::Object(prototype),
                    brand: NODE,
                    data: None,
                    error_kind: None,
                    overrides: None,
                })
                .unwrap()
                .unwrap();
            (cx.root(Value::Object(object)).unwrap(), prototype)
        })
        .unwrap();
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        agent.with_cx(&realm, |cx| cx.brand(prototype)).unwrap(),
        Ok(Some(OTHER))
    );
}

/// The new host objects of HOST-178, made after the kept one was freed.
const NEW_OBJECTS: u32 = 1_000;

/// The value of the script `source`, parsed and evaluated inside the running `with_cx` of
/// `realm`.
fn evaluate(cx: &mut Cx<'_, TestHost>, realm: &swell::Realm, source: &str) -> Value {
    let realm = cx.realm_ref(realm).unwrap();
    match cx.parse_script(realm, Source::Utf8(source), None).unwrap() {
        Parsed::Parsed(script) => cx.evaluate_script(script).unwrap().unwrap(),
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// The slot index of `object`, read from its `Debug` text (`index: <n>,`), so that a test tells
/// that a new object took the slot of a freed one.
fn slot_of(object: ObjectRef) -> Option<String> {
    let text = format!("{object:?}");
    let (_, rest) = text.split_once("index: ")?;
    rest.split_once(',').map(|(index, _)| index.to_string())
}

/// HOST-178: a host object made in one `with_cx` and kept by the host as an `ObjectRef` with no
/// root, stored by a script in a global, answers its brand in a later `with_cx` and after
/// `collect`; once the script deleted the global and `collect` ran, `brand` of the kept handle
/// answers `Err(HostError::StaleHandle)`, also after 1,000 new host objects were made in the
/// freed slots, and `state()` reads `Alive`. In the collect mode the object is freed at the
/// first safe point after the global is deleted. A guard: the generation check of the arenas
/// holds it.
#[test]
fn host_178_a_kept_handle_is_weak() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    agent
        .with_cx(&realm, |cx| {
            let node = cx
                .new_host_object(spec(NODE, Some(Box::new(Node { id: 0 }))))
                .unwrap()
                .unwrap();
            cx.host_mut().kept.push(Some(node));
            let store = evaluate(cx, &realm, "(function (o) { globalThis.g = o; })");
            cx.call(store, Value::Undefined, &[Value::Object(node)])
                .unwrap()
                .unwrap();
        })
        .unwrap();
    let kept = agent.host().kept[0].unwrap();
    let brand = |agent: &mut Agent<TestHost>| agent.with_cx(&realm, |cx| cx.brand(kept)).unwrap();

    assert_eq!(brand(&mut agent), Ok(Some(NODE)), "in a later with_cx");
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        brand(&mut agent),
        Ok(Some(NODE)),
        "after collect, held by the global"
    );

    assert_eq!(
        eval_text(&mut agent, &realm, "delete globalThis.g"),
        Shown::Normal("true".to_string())
    );
    if cfg!(feature = "collect-every-safe-point") {
        assert_eq!(
            brand(&mut agent),
            Err(HostError::StaleHandle),
            "freed at the first safe point after the delete"
        );
    }
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(brand(&mut agent), Err(HostError::StaleHandle));

    let freed_slot = slot_of(kept);
    assert!(freed_slot.is_some(), "the slot of {kept:?}");
    let reused = agent
        .with_cx(&realm, |cx| {
            let mut reused = 0;
            for id in 1..=NEW_OBJECTS {
                let made = cx
                    .new_host_object(spec(NODE, Some(Box::new(Node { id }))))
                    .unwrap()
                    .unwrap();
                if slot_of(made) == freed_slot {
                    reused += 1;
                }
            }
            assert_eq!(cx.brand(kept), Err(HostError::StaleHandle));
            assert!(matches!(
                cx.host_data::<Node>(kept, NODE),
                Err(HostError::StaleHandle)
            ));
            reused
        })
        .unwrap();
    assert_eq!(reused, 1, "one new object took the freed slot");
    assert_eq!(brand(&mut agent), Err(HostError::StaleHandle));
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The steps of the host function `node(n)`: the host object the host keeps for node `n` when
/// `brand` finds it live, else a new one, which the host keeps in its place and counts in
/// `TestHost::count`. A host that keeps a handle without a root checks it before it returns it
/// (HOST-178, HOST-160).
fn node(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let number = match call.args.first() {
        Some(Value::Number(number)) => *number as usize,
        _ => 0,
    };
    if let Some(&Some(kept)) = cx.host().kept.get(number) {
        match cx.brand(kept) {
            Ok(Some(NODE)) => return Ok(Value::Object(kept)),
            Err(HostError::StaleHandle) => {}
            other => panic!("node {number}: brand answered {other:?}"),
        }
    }
    let id = u32::try_from(number).unwrap();
    let made = cx
        .new_host_object(spec(NODE, Some(Box::new(Node { id }))))
        .unwrap()?;
    let host = cx.host_mut();
    if host.kept.len() <= number {
        host.kept.resize(number + 1, None);
    }
    host.kept[number] = Some(made);
    host.count += 1;
    Ok(Value::Object(made))
}

/// A guard of HOST-178: a kept handle of a live object is that object. A script stores what the
/// host function `node(0)` made in a global; after `collect` the host's `with_cx` gets the kept
/// handle back through `node(0)`, and the script reads it as the object of its global
/// (`o === g`). Once the global is deleted and `collect` ran, `node(0)` finds the kept handle
/// stale and makes a new object.
#[test]
fn a_kept_handle_of_a_live_object_is_the_same_object() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_function(&mut agent, &realm, "node", 1, node, false);
    let global = support::host::global(&mut agent, &realm);

    assert_eq!(
        eval_text(&mut agent, &realm, "globalThis.g = node(0); typeof g"),
        Shown::Normal("\"object\"".to_string())
    );
    assert_eq!(agent.host().count, 1);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    let same = agent
        .with_cx(&realm, |cx| {
            let global = support::host::object(cx, &global);
            let key = PropertyKey::String(cx.new_string("node").unwrap());
            let function = cx.get_property(global, key).unwrap().unwrap();
            let o = cx
                .call(function, Value::Undefined, &[Value::Number(0.0)])
                .unwrap()
                .unwrap();
            let compare = evaluate(cx, &realm, "(function (o) { return o === g; })");
            cx.call(compare, Value::Undefined, &[o]).unwrap().unwrap()
        })
        .unwrap();
    assert_eq!(same, Value::Boolean(true));
    assert_eq!(
        eval_text(&mut agent, &realm, "node(0) === g"),
        Shown::Normal("true".to_string())
    );
    assert_eq!(agent.host().count, 1, "node(0) returned the kept handle");

    assert_eq!(
        eval_text(&mut agent, &realm, "delete globalThis.g"),
        Shown::Normal("true".to_string())
    );
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert_eq!(
        eval_text(&mut agent, &realm, "globalThis.g = node(0); node(0) === g"),
        Shown::Normal("true".to_string())
    );
    assert_eq!(agent.host().count, 2, "node(0) replaced the stale handle");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The three intrinsics of the closed list (`docs/design/host-interface.md`, decision 7), each
/// with the script that reads it in a realm whose globals are the originals.
const INTRINSICS: [(HostIntrinsic, &str); 3] = [
    (HostIntrinsic::FunctionPrototype, "Function.prototype"),
    (HostIntrinsic::ErrorPrototype, "Error.prototype"),
    (HostIntrinsic::ObjectPrototype, "Object.prototype"),
];

/// Set the global property `name` of the global object `global` to `value`.
fn bind(cx: &mut Cx<'_, TestHost>, global: ObjectRef, name: &str, value: Value) {
    let key = support::host::key(cx, name);
    cx.set(global, key, value, true).unwrap().unwrap();
}

/// Define the own data property `key` of `object` as `value`: writable, configurable, not
/// enumerable.
fn define(cx: &mut Cx<'_, TestHost>, object: ObjectRef, key: PropertyKey, value: Value) {
    let descriptor = support::host::data(value, true, false, true);
    cx.define_property_or_throw(object, key, descriptor)
        .unwrap()
        .unwrap();
}

/// A host object of `brand` whose prototype is `prototype`, with no data.
fn on(prototype: Prototype, brand: Brand) -> HostObjectSpec<TestHost> {
    HostObjectSpec {
        prototype,
        brand,
        data: None,
        error_kind: None,
        overrides: None,
    }
}

/// HOST-183 (`webidl:interface-object`, `webidl:interface-prototype-object`): in the setup
/// closure and in `with_cx`, `intrinsic(realm, FunctionPrototype)`, `ErrorPrototype` and
/// `ObjectPrototype` answer the objects the scripts `Function.prototype`, `Error.prototype` and
/// `Object.prototype` read in that realm, also after a script set the globals `Function`,
/// `Error` and `Object` to `null`; a second realm's answers differ from the first's; a realm
/// `create_realm` did not make, and one a collection freed, answer `Err(StaleHandle)`. The
/// reads are reads: after a `collect`, `heap_bytes()` and `live_bytes()` read the same before
/// and after a `with_cx` of 3,000 of them, and no hook is called.
#[test]
fn host_183_the_host_names_three_intrinsics() {
    let mut agent = support::host::agent().unwrap();
    // The setup closure roots the three, and makes the global on the `%Object.prototype%` it
    // names.
    let mut in_setup: Vec<Root> = Vec::new();
    let mut setup = |cx: &mut HookCx<'_, TestHost>, realm: RealmRef| -> Completion<GlobalObjects> {
        for (which, _) in INTRINSICS {
            let named = cx.intrinsic(realm, which).unwrap();
            in_setup.push(cx.root(Value::Object(named)).unwrap());
        }
        let object_prototype = cx.intrinsic(realm, HostIntrinsic::ObjectPrototype).unwrap();
        let global = cx
            .new_host_object(on(Prototype::Object(object_prototype), OTHER))
            .unwrap()?;
        Ok(GlobalObjects { global, this: None })
    };
    let Outcome::Normal(realm) =
        support::host::create_realm(&mut agent, Some(&mut setup), None).unwrap()
    else {
        panic!("create_realm did not answer Normal");
    };
    assert_eq!(in_setup.len(), INTRINSICS.len());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Object.getPrototypeOf(this) === Object.prototype"
        ),
        Shown::Normal("true".to_string()),
        "the global is on the named %Object.prototype%"
    );

    let first = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let mut first = Vec::new();
            for ((which, source), from_setup) in INTRINSICS.into_iter().zip(&in_setup) {
                let read = evaluate(cx, &realm, source);
                let named = Value::Object(cx.intrinsic(realm_ref, which).unwrap());
                assert_eq!(named, read, "{which:?} is what {source} reads");
                assert_eq!(
                    cx.get(from_setup).unwrap(),
                    read,
                    "{which:?} in the setup closure"
                );
                first.push(cx.root(read).unwrap());
            }
            first
        })
        .unwrap();

    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Function = null; Error = null; Object = null; \
             Function === null && Error === null && Object === null"
        ),
        Shown::Normal("true".to_string())
    );
    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            for ((which, source), first) in INTRINSICS.into_iter().zip(&first) {
                let named = Value::Object(cx.intrinsic(realm_ref, which).unwrap());
                assert_eq!(
                    named,
                    cx.get(first).unwrap(),
                    "{which:?} after the script set the global of {source} to null"
                );
            }
        })
        .unwrap();

    let second = support::host::realm(&mut agent);
    let second_ref = agent
        .with_cx(&second, |cx| {
            let second_ref = cx.realm_ref(&second).unwrap();
            for ((which, source), first) in INTRINSICS.into_iter().zip(&first) {
                let named = Value::Object(cx.intrinsic(second_ref, which).unwrap());
                assert_eq!(named, evaluate(cx, &second, source), "{which:?}");
                assert_ne!(
                    named,
                    cx.get(first).unwrap(),
                    "{which:?} of the second realm is its own"
                );
            }
            second_ref
        })
        .unwrap();

    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let before = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            for _ in 0..1_000 {
                for (which, _) in INTRINSICS {
                    cx.intrinsic(realm_ref, which).unwrap();
                }
            }
        })
        .unwrap();
    assert_eq!(
        (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap()),
        before,
        "(heap_bytes, live_bytes) after 3,000 reads"
    );

    // A realm a collection freed, and one `create_realm` did not make.
    drop(second);
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let mut unmade = None;
    let mut throws =
        |_cx: &mut HookCx<'_, TestHost>, made: RealmRef| -> Completion<GlobalObjects> {
            unmade = Some(made);
            Err(Abrupt::Throw(Value::Number(1.0)))
        };
    let created = agent.create_realm(Some(&mut throws), None).unwrap();
    assert!(matches!(created, Outcome::Throw(_)), "{created:?}");
    let unmade = unmade.unwrap();
    agent
        .with_cx(&realm, |cx| {
            for (which, _) in INTRINSICS {
                assert_eq!(
                    cx.intrinsic(second_ref, which),
                    Err(HostError::StaleHandle),
                    "{which:?} of a freed realm"
                );
                assert_eq!(
                    cx.intrinsic(unmade, which),
                    Err(HostError::StaleHandle),
                    "{which:?} of a realm create_realm did not make"
                );
            }
        })
        .unwrap();
    assert_eq!(
        agent.host().calls,
        Vec::<String>::new(),
        "no hook was called"
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// HOST-184 (`webidl:dfn-class-string`, `webidl:interface-prototype-object`): a host object `n`
/// whose own `@@toStringTag` data property, defined with `well_known_symbol(ToStringTag)`, is
/// `"Node"` makes the script `Object.prototype.toString.call(n)` answer `"[object Node]"`; with
/// an own `@@unscopables` object whose `before` is `true`, `with (n) { before }` reads the outer
/// binding and not `n`'s own `before`, which a host object without it gives. The symbols are
/// the same in two realms of the agent: those `with_cx` of the first realm and the setup closure
/// of the second name are equal, and a script of the second realm reads the first realm's `n`
/// as the first realm's script does.
#[test]
fn host_184_the_host_names_two_symbols() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let global_root = support::host::global(&mut agent, &realm);
    let (n_root, symbols) = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let tag = cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap();
            let unscopables = cx.well_known_symbol(WellKnownSymbol::Unscopables).unwrap();
            let on_object_prototype = || on(Prototype::ObjectPrototypeOf(realm_ref), NODE);
            let blocked = cx.new_host_object(on_object_prototype()).unwrap().unwrap();
            let before = support::host::key(cx, "before");
            define(cx, blocked, before, Value::Boolean(true));

            let n = cx.new_host_object(on_object_prototype()).unwrap().unwrap();
            let node = support::host::string(cx, "Node");
            define(cx, n, PropertyKey::Symbol(tag), node);
            define(
                cx,
                n,
                PropertyKey::Symbol(unscopables),
                Value::Object(blocked),
            );
            let inner = support::host::string(cx, "inner");
            define(cx, n, before, inner);

            let m = cx.new_host_object(on_object_prototype()).unwrap().unwrap();
            define(cx, m, before, inner);

            let global = support::host::object(cx, &global_root);
            bind(cx, global, "n", Value::Object(n));
            bind(cx, global, "m", Value::Object(m));
            (cx.root(Value::Object(n)).unwrap(), [tag, unscopables])
        })
        .unwrap();

    let shown = |text: &str| Shown::Normal(format!("\"{text}\""));
    assert_eq!(
        eval_text(&mut agent, &realm, "Object.prototype.toString.call(n)"),
        shown("[object Node]")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var before = \"outer\"; with (n) { before }"
        ),
        shown("outer")
    );
    assert_eq!(eval_text(&mut agent, &realm, "n.before"), shown("inner"));
    assert_eq!(
        eval_text(&mut agent, &realm, "with (m) { before }"),
        shown("inner"),
        "without @@unscopables the with statement reads the object's own property"
    );

    let mut in_setup: Vec<SymbolRef> = Vec::new();
    let mut setup = |cx: &mut HookCx<'_, TestHost>, realm: RealmRef| -> Completion<GlobalObjects> {
        in_setup.push(cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap());
        in_setup.push(cx.well_known_symbol(WellKnownSymbol::Unscopables).unwrap());
        let global = cx
            .new_host_object(on(Prototype::ObjectPrototypeOf(realm), OTHER))
            .unwrap()?;
        Ok(GlobalObjects { global, this: None })
    };
    let Outcome::Normal(second) =
        support::host::create_realm(&mut agent, Some(&mut setup), None).unwrap()
    else {
        panic!("create_realm did not answer Normal");
    };
    assert_eq!(in_setup, symbols, "the setup closure of the second realm");

    let (named, read) = agent
        .with_cx(&second, |cx| {
            let named = [
                cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap(),
                cx.well_known_symbol(WellKnownSymbol::Unscopables).unwrap(),
            ];
            let n = support::host::object(cx, &n_root);
            let probe = evaluate(
                cx,
                &second,
                "(function (n) { var before = \"outer\"; \
                 with (n) { return Object.prototype.toString.call(n) + \" \" + before; } })",
            );
            let answer = cx
                .call(probe, Value::Undefined, &[Value::Object(n)])
                .unwrap()
                .unwrap();
            (named, support::host::text(cx, answer))
        })
        .unwrap();
    assert_eq!(named, symbols, "with_cx of the second realm");
    assert_eq!(read, "[object Node] outer", "the second realm's script");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A `DOMException` reaches `%Error.prototype%` (`webidl:interface-prototype-object`:
/// "Otherwise, if interface is the DOMException interface, then set proto to
/// realm.[[Intrinsics]].[[%Error.prototype%]]."): a host object `e` whose prototype is a host
/// object whose prototype is `intrinsic(realm, ErrorPrototype)` makes `e instanceof Error`
/// answer `true`. Whether `e` has [[ErrorData]] is not asserted here.
#[test]
fn a_dom_exception_reaches_error_prototype() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let global_root = support::host::global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let error_prototype = cx
                .intrinsic(realm_ref, HostIntrinsic::ErrorPrototype)
                .unwrap();
            let interface_prototype = cx
                .new_host_object(on(Prototype::Object(error_prototype), OTHER))
                .unwrap()
                .unwrap();
            let e = cx
                .new_host_object(on(Prototype::Object(interface_prototype), NODE))
                .unwrap()
                .unwrap();
            let global = support::host::object(cx, &global_root);
            bind(cx, global, "e", Value::Object(e));
        })
        .unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "e instanceof Error"),
        Shown::Normal("true".to_string())
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Object.getPrototypeOf(Object.getPrototypeOf(e)) === Error.prototype \
             && !(e instanceof TypeError)"
        ),
        Shown::Normal("true".to_string())
    );
}

/// The bytes of the host data of HOST-186.
const PAGE: usize = 4_096;

/// Host data of 4,096 bytes.
struct Page {
    _bytes: [u8; PAGE],
}

impl HostData for Page {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// The names of the members of a realm of bindings, of 4 to 32 code units: the name at index `i`
/// has `4 + i`.
const NAMES: [&str; 29] = [
    "item",
    "focus",
    "append",
    "replace",
    "contains",
    "normalize",
    "appendData",
    "insertAfter",
    "getAttribute",
    "querySelector",
    "hasAttributeNS",
    "removeAttribute",
    "addEventListener",
    "getAttributeNames",
    "isDefaultNamespace",
    "removeEventListener",
    "getElementsByTagName",
    "getBoundingClientRect",
    "getElementsByClassName",
    "compareDocumentPosition",
    "requestFullscreenOptions",
    "dispatchEventToListeners2",
    "createDocumentFragmentNode",
    "insertAdjacentElementBefore",
    "insertAdjacentElementsBefore",
    "requestPointerLockWithOptions",
    "createProcessingInstructionNow",
    "lookupNamespaceURIForPrefixNode",
    "requestAnimationFrameCallbackIds",
];

/// The definitions of new properties on one host object that HOST-186 amortizes a definition
/// over.
const DEFINITIONS: u64 = 300;

/// A name as long as `NAMES[i % 29]`, its last two code units the decimal of `i / 29`: a
/// different name for every `i` below 2,900.
fn numbered_name(i: usize) -> String {
    let base = NAMES[i % NAMES.len()];
    format!("{}{:02}", &base[..base.len() - 2], i / NAMES.len())
}

/// A full collection, which must complete normally.
fn collect(agent: &mut Agent<TestHost>) {
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
}

/// What `live_bytes()` rose by over `f`, run in a `with_cx` of `realm` after a `collect` (so that
/// the collection at the safe point of the `with_cx` frees nothing in the collect mode), with
/// what `f` answered.
fn live_rise<R>(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    f: impl FnOnce(&mut Cx<'_, TestHost>) -> R,
) -> (u64, R) {
    collect(agent);
    let before = agent.live_bytes().unwrap();
    let answer = agent.with_cx(realm, f).unwrap();
    let after = agent.live_bytes().unwrap();
    let rise = after
        .checked_sub(before)
        .unwrap_or_else(|| panic!("live_bytes() fell from {before} to {after}"));
    (rise, answer)
}

/// A root of a new host function of `realm` named `name`, of length 0, answering `undefined`,
/// holding `data`.
fn host_function(
    cx: &mut Cx<'_, TestHost>,
    realm: &Realm,
    name: &str,
    data: Option<Box<dyn HostData>>,
) -> Root {
    let realm = cx.realm_ref(realm).unwrap();
    let function = cx
        .new_host_function(realm, name, 0, nothing, false, data)
        .unwrap()
        .unwrap();
    cx.root(Value::Object(function)).unwrap()
}

/// A root of a new host object of brand `NODE` holding `data`, on no prototype.
fn host_object(cx: &mut Cx<'_, TestHost>, data: Option<Box<dyn HostData>>) -> Root {
    let object = cx.new_host_object(spec(NODE, data)).unwrap().unwrap();
    cx.root(Value::Object(object)).unwrap()
}

/// Define 300 new properties on `object` by the keys `numbered_name(0)` to
/// `numbered_name(299)`, of 4 to 32 code units: each even one a data property holding its index,
/// each odd one an accessor whose getter is `getter`.
fn define_300(cx: &mut Cx<'_, TestHost>, object: ObjectRef, getter: ObjectRef) {
    for i in 0..300 {
        let key = support::host::key(cx, &numbered_name(i));
        let descriptor = if i % 2 == 0 {
            support::host::data(Value::Number(i as f64), true, true, true)
        } else {
            PropertyDescriptor {
                get: Some(Value::Object(getter)),
                enumerable: Some(true),
                configurable: Some(true),
                ..PropertyDescriptor::default()
            }
        };
        cx.define_property_or_throw(object, key, descriptor)
            .unwrap()
            .unwrap();
    }
}

/// The rises of `live_bytes()` the per-item ceilings are stated on, each in a `with_cx` of its
/// own in `realm`: a host function with a name of 32 code units and no data, a host object with
/// no data, and 300 definitions of new properties on that host object (`define_300`, the getter
/// that host function); with the roots that keep them.
struct ItemRises {
    function: u64,
    object: u64,
    definitions: u64,
    roots: Vec<Root>,
}

fn item_rises(agent: &mut Agent<TestHost>, realm: &Realm) -> ItemRises {
    let name = numbered_name(NAMES.len() - 1);
    assert_eq!(name.len(), 32, "{name}");
    let (function, function_root) =
        live_rise(agent, realm, |cx| host_function(cx, realm, &name, None));
    let (object, object_root) = live_rise(agent, realm, |cx| host_object(cx, None));
    let (definitions, ()) = live_rise(agent, realm, |cx| {
        let object = support::host::object(cx, &object_root);
        let getter = support::host::object(cx, &function_root);
        define_300(cx, object, getter);
    });
    ItemRises {
        function,
        object,
        definitions,
        roots: vec![function_root, object_root],
    }
}

/// HOST-186: after a realm's setup, a host function with a name of 32 code units and data of
/// 4,096 bytes raises `live_bytes()` by at least 4,096 (its data's box is charged with it, and
/// the box of its steps) and at most `HOST_FUNCTION_LIVE_BYTES` + 4,096, and each further one of
/// the same name length and type by the same amount; a host object with that data by at most
/// `HOST_OBJECT_LIVE_BYTES` + 4,096; a host function and a host object with no data by at most
/// their ceilings, and 300 definitions of new properties on one host object by at most 300 ×
/// `PROPERTY_LIVE_BYTES`. Once the host dropped them and `collect` ran twice, `live_bytes()`
/// reads its value from before them.
#[test]
fn host_186_a_host_function_charges_every_byte() {
    let started = Instant::now();
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    collect(&mut agent);
    let before = agent.live_bytes().unwrap();
    let page = u64::try_from(size_of::<Page>()).unwrap();

    let mut rises = Vec::new();
    let mut roots = Vec::new();
    for j in 0..3 {
        let name = numbered_name(NAMES.len() - 1 + NAMES.len() * j);
        assert_eq!(name.len(), 32, "{name}");
        let (rise, root) = live_rise(&mut agent, &realm, |cx| {
            host_function(
                cx,
                &realm,
                &name,
                Some(Box::new(Page { _bytes: [0; PAGE] })),
            )
        });
        rises.push(rise);
        roots.push(root);
    }
    assert!(
        rises[0] >= page,
        "a host function with {page} bytes of data raised live_bytes() by {}",
        rises[0]
    );
    assert!(
        rises[0] <= HOST_FUNCTION_LIVE_BYTES + page,
        "a host function with {page} bytes of data raised live_bytes() by {}, over \
         HOST_FUNCTION_LIVE_BYTES ({HOST_FUNCTION_LIVE_BYTES}) + {page}",
        rises[0]
    );
    assert_eq!(
        rises,
        vec![rises[0]; 3],
        "each further function of the same name length and type"
    );

    let (paged_object, root) = live_rise(&mut agent, &realm, |cx| {
        host_object(cx, Some(Box::new(Page { _bytes: [0; PAGE] })))
    });
    roots.push(root);
    assert!(paged_object >= page, "{paged_object}");
    assert!(
        paged_object <= HOST_OBJECT_LIVE_BYTES + page,
        "a host object with {page} bytes of data raised live_bytes() by {paged_object}, over \
         HOST_OBJECT_LIVE_BYTES ({HOST_OBJECT_LIVE_BYTES}) + {page}"
    );

    let items = item_rises(&mut agent, &realm);
    assert!(
        items.function <= HOST_FUNCTION_LIVE_BYTES,
        "a host function: {} over {HOST_FUNCTION_LIVE_BYTES}",
        items.function
    );
    assert!(
        items.object <= HOST_OBJECT_LIVE_BYTES,
        "a host object: {} over {HOST_OBJECT_LIVE_BYTES}",
        items.object
    );
    assert!(
        items.definitions <= DEFINITIONS * PROPERTY_LIVE_BYTES,
        "{DEFINITIONS} definitions: {} over {DEFINITIONS} × {PROPERTY_LIVE_BYTES}",
        items.definitions
    );
    println!(
        "host_186: a host function with {page} bytes of data {}, a host object with them \
         {paged_object}, a host function {}, a host object {}, {DEFINITIONS} definitions {}",
        rises[0], items.function, items.object, items.definitions
    );

    drop(roots);
    drop(items.roots);
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        agent.live_bytes().unwrap(),
        before,
        "live_bytes() once the host dropped them and collect ran twice"
    );
    println!("host_186: {} ms", started.elapsed().as_millis());
}

/// A guard of the steps sentence of decision 14: for k of 1, 2 and 10, a chain of k host objects
/// (the first on no prototype, each next given the one before by `set_prototype_of`) and a fresh
/// host object `t`; a `with_cx` whose last call is `set_prototype_of(t, Some(last))` answering
/// `Ok(Ok(true))` leaves `last_entry_steps()` at k, and setting the same prototype again leaves
/// it at 0.
#[test]
fn set_prototype_of_spends_a_step_per_object_of_the_new_chain() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    for k in [1u64, 2, 10] {
        let (t, last) = agent
            .with_cx(&realm, |cx| {
                let mut last = cx.new_host_object(spec(NODE, None)).unwrap().unwrap();
                for _ in 1..k {
                    let next = cx.new_host_object(spec(NODE, None)).unwrap().unwrap();
                    assert!(matches!(
                        cx.set_prototype_of(next, Some(last)).unwrap(),
                        Ok(true)
                    ));
                    last = next;
                }
                let t = cx.new_host_object(spec(OTHER, None)).unwrap().unwrap();
                let roots = (
                    cx.root(Value::Object(t)).unwrap(),
                    cx.root(Value::Object(last)).unwrap(),
                );
                assert!(matches!(
                    cx.set_prototype_of(t, Some(last)).unwrap(),
                    Ok(true)
                ));
                roots
            })
            .unwrap();
        assert_eq!(agent.last_entry_steps().unwrap(), k, "a chain of {k}");

        agent
            .with_cx(&realm, |cx| {
                let t = support::host::object(cx, &t);
                let last = support::host::object(cx, &last);
                assert!(matches!(
                    cx.set_prototype_of(t, Some(last)).unwrap(),
                    Ok(true)
                ));
            })
            .unwrap();
        assert_eq!(
            agent.last_entry_steps().unwrap(),
            0,
            "the same prototype again, a chain of {k}"
        );
    }
}

/// The interface objects of a realm of bindings, and the index of each one's parent interface.
const INTERFACES: [&str; 13] = [
    "EventTarget",
    "Node",
    "CharacterData",
    "Text",
    "Comment",
    "Element",
    "HTMLElement",
    "HTMLDivElement",
    "HTMLSpanElement",
    "Document",
    "HTMLDocument",
    "DocumentFragment",
    "ShadowRoot",
];
const PARENTS: [Option<usize>; 13] = [
    None,
    Some(0),
    Some(1),
    Some(2),
    Some(2),
    Some(1),
    Some(5),
    Some(6),
    Some(6),
    Some(1),
    Some(9),
    Some(1),
    Some(11),
];

/// The member functions, the other host objects, and the definitions on the other host objects
/// of a realm of bindings.
const MEMBERS: usize = 287;
const OTHERS: usize = 27;
const OTHER_DEFINITIONS: usize = 273;

/// The indexes of the host functions of a realm of bindings that HOST-187 binds as globals.
const BOUND: [usize; 3] = [0, 150, 299];

/// The interface objects on the chain that starts at interface `i`: it and its ancestors.
fn interfaces_on_chain(i: usize) -> u64 {
    let mut count = 1;
    let mut parent = PARENTS[i];
    while let Some(next) = parent {
        count += 1;
        parent = PARENTS[next];
    }
    count
}

/// A realm of bindings and what its build read.
struct Bindings {
    realm: Realm,
    global: Root,
    /// The 300 host functions: the 13 interface objects, then the 287 members.
    functions: Vec<Root>,
    /// The 40 host objects: the 13 interface prototype objects, then the 27 others.
    objects: Vec<Root>,
    /// `heap_bytes()` after `create_realm` and the host's own globals, before the first
    /// `with_cx` of the build.
    heap_before: u64,
    /// `heap_bytes()` once the last definition was made, before the collections that follow.
    heap_after: u64,
    /// `live_bytes()` after `create_realm`, the host's own globals and two collections, before
    /// the first `with_cx` of the build.
    live_before: u64,
    /// `live_bytes()` once the last definition was made and two collections ran, every host
    /// function, every host object and the global rooted. One more collection reads the same
    /// (`build_bindings` asserts it).
    live_after: u64,
}

/// How a realm of bindings is built: how many properties the host defined on the global before
/// the first reading, and where the 287 members go.
#[derive(Clone, Copy)]
struct Shape {
    /// Own data properties of the global the host defined after `create_realm` and before the
    /// first reading: the global's property list and its index map grow by doubling, so this
    /// moves where the build's 14 definitions on the global cross a power of two.
    own_globals: usize,
    /// The 287 members all on the first interface prototype object, by 287 names of their own
    /// (not the keys of the 273 properties on the other objects, which a String would share),
    /// and the 273 properties all on the first of the other host objects, in place of spread over
    /// the 13 and the 27.
    concentrated: bool,
}

impl Shape {
    /// The shape of HOST-187: the host defined nothing on the global, the 287 members are
    /// spread over the 13 interface prototype objects (at most 24 definitions on one object,
    /// 14 on the global).
    const SPEC: Shape = Shape {
        own_globals: 0,
        concentrated: false,
    };
}

/// Define `count` own data properties on the global of `realm`, as a host binds its own.
fn define_own_globals(agent: &mut Agent<TestHost>, realm: &Realm, count: usize) {
    let global_root = support::host::global(agent, realm);
    agent
        .with_cx(realm, |cx| {
            let global = support::host::object(cx, &global_root);
            for i in 0..count {
                let key = support::host::key(cx, &format!("hostGlobal{i}"));
                cx.define_property_or_throw(
                    global,
                    key,
                    support::host::data(Value::Undefined, true, false, true),
                )
                .unwrap()
                .unwrap();
            }
        })
        .unwrap();
}

/// The realm of a build of bindings: its global is a host object on `%Object.prototype%`, and
/// the lane pads it as it pads every realm (`support::host::create_realm`).
fn bindings_realm(agent: &mut Agent<TestHost>) -> Realm {
    let mut setup = |cx: &mut HookCx<'_, TestHost>, realm: RealmRef| -> Completion<GlobalObjects> {
        let global = cx
            .new_host_object(on(Prototype::ObjectPrototypeOf(realm), OTHER))
            .unwrap()?;
        Ok(GlobalObjects { global, this: None })
    };
    let Outcome::Normal(realm) =
        support::host::create_realm(agent, Some(&mut setup), None).unwrap()
    else {
        panic!("create_realm did not answer Normal");
    };
    realm
}

/// The own properties of the global object of a realm of bindings at the size the lane runs
/// at, read by a script in an agent of its own.
fn own_globals_of_the_realm() -> usize {
    let mut agent = support::host::agent().unwrap();
    let realm = bindings_realm(&mut agent);
    let source = "Reflect.ownKeys(globalThis).length";
    match support::script::eval(&mut agent, &realm, source) {
        Outcome::Normal(value) => {
            match agent.with_cx(&realm, |cx| cx.get(&value).unwrap()).unwrap() {
                Value::Number(count) => count as usize,
                other => panic!("{source} answered {other:?}"),
            }
        }
        other => panic!("{source} answered {other:?}"),
    }
}

/// Build a realm of 300 host functions and 40 host objects with 600 definitions, the size of a
/// browser's generated bindings, asserting the steps of HOST-187 on the way. The setup closure
/// makes the global, a host object on `%Object.prototype%`. A first `with_cx` defines the
/// global's `@@toStringTag` (the baseline of `last_entry_steps()`, 0 after it); then one
/// `with_cx` per kind of call: the 40 host objects (each interface prototype object on its
/// parent's, the root one and the 27 others on `%Object.prototype%`), the 300 host functions,
/// the 12 `set_prototype_of` that give each interface object but the first its parent, and the
/// other 599 definitions (each member on an interface prototype object as a data property or the
/// getter of an accessor, each interface's `prototype`, each prototype's `constructor`, each
/// interface as a global, and 273 data properties on the others). `shape` says what the host
/// defined on the global first and where the members go (`Shape::SPEC`: nothing, and spread).
/// The readings: `live_before` after two collections and `live_after` after two more, and a third
/// reading after one more collection must equal `live_after`.
fn build_bindings(agent: &mut Agent<TestHost>, shape: Shape) -> Bindings {
    let realm = bindings_realm(agent);
    define_own_globals(agent, &realm, shape.own_globals);
    let heap_before = agent.heap_bytes().unwrap();
    collect(agent);
    collect(agent);
    let live_before = agent.live_bytes().unwrap();
    let global_root = support::host::global(agent, &realm);
    let steps = |agent: &Agent<TestHost>| agent.last_entry_steps().unwrap();

    agent
        .with_cx(&realm, |cx| {
            let global = support::host::object(cx, &global_root);
            let tag = cx.well_known_symbol(WellKnownSymbol::ToStringTag).unwrap();
            let window = support::host::string(cx, "Window");
            let descriptor = support::host::data(window, false, false, true);
            cx.define_property_or_throw(global, PropertyKey::Symbol(tag), descriptor)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    let baseline = steps(agent);
    assert_eq!(baseline, 0, "after a define_property_or_throw");

    let objects = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let mut made: Vec<ObjectRef> = Vec::new();
            for parent in PARENTS {
                let prototype = match parent {
                    Some(parent) => Prototype::Object(made[parent]),
                    None => Prototype::ObjectPrototypeOf(realm_ref),
                };
                made.push(cx.new_host_object(on(prototype, NODE)).unwrap().unwrap());
            }
            for _ in 0..OTHERS {
                let prototype = Prototype::ObjectPrototypeOf(realm_ref);
                made.push(cx.new_host_object(on(prototype, OTHER)).unwrap().unwrap());
            }
            made.into_iter()
                .map(|object| cx.root(Value::Object(object)).unwrap())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(objects.len(), 40);
    assert_eq!(steps(agent), baseline, "a with_cx of only new_host_object");

    let functions = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let mut roots = Vec::new();
            for name in INTERFACES {
                let made = cx
                    .new_host_function(realm_ref, name, 0, nothing, true, None)
                    .unwrap()
                    .unwrap();
                roots.push(cx.root(Value::Object(made)).unwrap());
            }
            for member in 0..MEMBERS {
                let name = NAMES[member % NAMES.len()];
                let length = u32::try_from(member % 3).unwrap();
                let made = cx
                    .new_host_function(realm_ref, name, length, nothing, false, None)
                    .unwrap()
                    .unwrap();
                roots.push(cx.root(Value::Object(made)).unwrap());
            }
            roots
        })
        .unwrap();
    assert_eq!(functions.len(), 300);
    assert_eq!(
        steps(agent),
        baseline,
        "a with_cx of only new_host_function"
    );

    agent
        .with_cx(&realm, |cx| {
            for (interface, parent) in PARENTS.into_iter().enumerate() {
                let Some(parent) = parent else { continue };
                let object = support::host::object(cx, &functions[interface]);
                let parent = support::host::object(cx, &functions[parent]);
                assert!(matches!(
                    cx.set_prototype_of(object, Some(parent)).unwrap(),
                    Ok(true)
                ));
            }
        })
        .unwrap();
    // The new prototype of the last call, `DocumentFragment`: its interfaces, then
    // `%Function.prototype%` and `%Object.prototype%`.
    let last_parent = PARENTS[INTERFACES.len() - 1].unwrap();
    assert_eq!(
        steps(agent),
        interfaces_on_chain(last_parent) + 2,
        "set_prototype_of spends one step per object of the new prototype's chain"
    );

    agent
        .with_cx(&realm, |cx| {
            let global = support::host::object(cx, &global_root);
            let names: Vec<PropertyKey> = if shape.concentrated {
                (0..MEMBERS)
                    .map(|member| support::host::key(cx, &numbered_name(2000 + member)))
                    .collect()
            } else {
                NAMES
                    .iter()
                    .map(|name| support::host::key(cx, name))
                    .collect()
            };
            let prototype_key = support::host::key(cx, "prototype");
            let constructor_key = support::host::key(cx, "constructor");
            for member in 0..MEMBERS {
                let on_prototype = if shape.concentrated {
                    0
                } else {
                    member % INTERFACES.len()
                };
                let holder = support::host::object(cx, &objects[on_prototype]);
                let function = Value::Object(support::host::object(
                    cx,
                    &functions[INTERFACES.len() + member],
                ));
                let descriptor = if member % 2 == 0 {
                    support::host::data(function, true, true, true)
                } else {
                    PropertyDescriptor {
                        get: Some(function),
                        enumerable: Some(true),
                        configurable: Some(true),
                        ..PropertyDescriptor::default()
                    }
                };
                cx.define_property_or_throw(holder, names[member % names.len()], descriptor)
                    .unwrap()
                    .unwrap();
            }
            for (i, name) in INTERFACES.into_iter().enumerate() {
                let interface = support::host::object(cx, &functions[i]);
                let prototype = support::host::object(cx, &objects[i]);
                let descriptor = support::host::data(Value::Object(prototype), false, false, false);
                cx.define_property_or_throw(interface, prototype_key, descriptor)
                    .unwrap()
                    .unwrap();
                define(cx, prototype, constructor_key, Value::Object(interface));
                let key = support::host::key(cx, name);
                define(cx, global, key, Value::Object(interface));
            }
            for j in 0..OTHER_DEFINITIONS {
                let holder = support::host::object(
                    cx,
                    &objects[INTERFACES.len() + if shape.concentrated { 0 } else { j % OTHERS }],
                );
                let key = support::host::key(cx, &numbered_name(j));
                let descriptor = support::host::data(Value::Number(j as f64), false, true, false);
                cx.define_property_or_throw(holder, key, descriptor)
                    .unwrap()
                    .unwrap();
            }
        })
        .unwrap();
    assert_eq!(
        steps(agent),
        0,
        "definitions that do not compact, by keys of at most 32 code units"
    );
    let heap_after = agent.heap_bytes().unwrap();
    collect(agent);
    collect(agent);
    let live_after = agent.live_bytes().unwrap();
    collect(agent);
    assert_eq!(
        agent.live_bytes().unwrap(),
        live_after,
        "live_bytes() after one more collection, every binding rooted"
    );

    Bindings {
        realm,
        global: global_root,
        functions,
        objects,
        heap_before,
        heap_after,
        live_before,
        live_after,
    }
}

/// The rise of `live_bytes()` over a build: from the reading after `create_realm` to the one
/// after the bindings.
fn live_rise_of(built: &Bindings) -> u64 {
    built
        .live_after
        .checked_sub(built.live_before)
        .unwrap_or_else(|| {
            panic!(
                "live_bytes() fell from {} to {}",
                built.live_before, built.live_after
            )
        })
}

/// Use every host function and every host object of `built` through the root the build holds:
/// call each function (it answers `undefined`) and read `constructor` of each object (the
/// interface object for the 13 interface prototype objects, `%Object%` through
/// `%Object.prototype%` for the others).
fn use_every_binding(agent: &mut Agent<TestHost>, built: &Bindings) {
    assert_eq!(built.objects.len(), 40, "the roots of the host objects");
    assert_eq!(
        built.functions.len(),
        300,
        "the roots of the host functions"
    );
    agent
        .with_cx(&built.realm, |cx| {
            let constructor_key = support::host::key(cx, "constructor");
            for (i, root) in built.objects.iter().enumerate() {
                let object = support::host::object(cx, root);
                let found = cx.get_property(object, constructor_key).unwrap().unwrap();
                if i < INTERFACES.len() {
                    let interface = support::host::object(cx, &built.functions[i]);
                    assert_eq!(found, Value::Object(interface), "constructor of object {i}");
                } else {
                    assert!(
                        matches!(found, Value::Object(_)),
                        "constructor of object {i}"
                    );
                }
            }
            for (i, root) in built.functions.iter().enumerate() {
                let function = cx.get(root).unwrap();
                let answer = cx.call(function, Value::Undefined, &[]).unwrap().unwrap();
                assert_eq!(answer, Value::Undefined, "the call of function {i}");
            }
        })
        .unwrap();
}

/// The steps the script `source` spent in `realm`; its value must be `undefined`.
fn steps_of(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> u64 {
    match support::script::eval(agent, realm, source) {
        Outcome::Normal(value) => {
            let shown = agent.with_cx(realm, |cx| cx.get(&value).unwrap()).unwrap();
            assert_eq!(shown, Value::Undefined, "{source}");
        }
        other => panic!("{source} answered {other:?}"),
    }
    agent.last_entry_steps().unwrap()
}

/// What the scripts of HOST-187 spent in a realm of bindings and where they left `heap_bytes()`.
struct ScriptSteps {
    /// The steps of `f0()`, `f150()` and `f299()`.
    host: Vec<u64>,
    /// The steps of `g()`.
    script: u64,
    /// `heap_bytes()` after the scripts.
    heap_after: u64,
}

/// Bind three host functions of `bindings` as the globals `f0`, `f150` and `f299`, declare
/// `function g() {}` by a script, and run the scripts `f0()`, `f150()`, `f299()` and `g()`.
fn run_scripts(agent: &mut Agent<TestHost>, bindings: &Bindings) -> ScriptSteps {
    agent
        .with_cx(&bindings.realm, |cx| {
            let global = support::host::object(cx, &bindings.global);
            for index in BOUND {
                let function = support::host::object(cx, &bindings.functions[index]);
                let key = support::host::key(cx, &format!("f{index}"));
                define(cx, global, key, Value::Object(function));
            }
        })
        .unwrap();
    steps_of(agent, &bindings.realm, "function g() {}");
    let host = BOUND
        .iter()
        .map(|index| steps_of(agent, &bindings.realm, &format!("f{index}()")))
        .collect();
    let script = steps_of(agent, &bindings.realm, "g()");
    ScriptSteps {
        host,
        script,
        heap_after: agent.heap_bytes().unwrap(),
    }
}

/// HOST-187: a realm of 300 host functions and 40 host objects with 600 definitions, built in
/// this test's own body (`build_bindings`, which asserts the steps of the `with_cx` calls),
/// raises `live_bytes()` from its reading after `create_realm` by at most
/// `BINDINGS_REALM_LIVE_BYTES`, both readings after two collections with every binding rooted,
/// and one more collection reads the second again. After the readings the test calls every host
/// function and reads `constructor` of every host object through the roots it holds, so a root
/// dropped before a reading does not compile (`Bindings` owns them). The rise of `heap_bytes()`
/// is printed and has no bound: the arenas double when full, so it holds the records' bytes plus
/// the free room the last doublings left, which the size of the realm `create_realm` made sets
/// (read on 2026-11-30 at a realm of 440 places: 534,941 with the realm padded by 200 host
/// functions, over the 506,112 the old ceiling of it, fitted to one size, allowed). Bound after
/// the first reading as the globals `f0`, `f150` and `f299`,
/// three of its host functions make the scripts `f0()`, `f150()` and `f299()` spend the same
/// steps, 2 fewer than the script `g()` of `function g() {}`. Once its roots are dropped and
/// `collect` ran twice, `live_bytes()` reads its value from before `create_realm`, and the same
/// realm built again, with the same bindings and scripts, leaves `heap_bytes()` at most where
/// the first build left it. They are compared after the scripts because the first build's
/// scripts make the agent's first script record, which grows the empty arena of script records
/// to 16 slots of 76 bytes, 1,216 bytes that stay charged as an arena's capacity does, so the
/// second build's reading before its scripts is 1,216 above the first's. It prints the measured rises of the four ceilings of
/// `host/limits.rs` in one line, the per-item ones measured in an agent of their own.
#[test]
fn host_187_a_realm_of_300_host_functions_and_40_host_objects() {
    let started = Instant::now();
    let mut items_agent = support::host::agent().unwrap();
    let items_realm = support::host::realm(&mut items_agent);
    let items = item_rises(&mut items_agent, &items_realm);

    let mut agent = support::host::agent().unwrap();
    collect(&mut agent);
    let live_before = agent.live_bytes().unwrap();

    let first = build_bindings(&mut agent, Shape::SPEC);
    let heap_rise = first.heap_after - first.heap_before;
    let realm_rise = live_rise_of(&first);
    println!(
        "host-ceilings measured: HOST_FUNCTION_LIVE_BYTES {} HOST_OBJECT_LIVE_BYTES {} \
         PROPERTY_LIVE_BYTES {} BINDINGS_REALM_LIVE_BYTES {realm_rise} (heap_bytes() rose by \
         {heap_rise}, no bound)",
        items.function,
        items.object,
        items.definitions.div_ceil(DEFINITIONS)
    );
    assert!(
        realm_rise <= BINDINGS_REALM_LIVE_BYTES,
        "the realm raised live_bytes() by {realm_rise}, over {BINDINGS_REALM_LIVE_BYTES}"
    );

    use_every_binding(&mut agent, &first);
    let steps = run_scripts(&mut agent, &first);
    assert_eq!(steps.host, vec![steps.host[0]; 3], "f0(), f150(), f299()");
    assert_eq!(
        steps.script,
        steps.host[0] + 2,
        "g() against f0(): the call of a script function adds a step and runs the two \
         instructions of its empty body; the call of a host function adds one step"
    );

    let first_heap_after = first.heap_after;
    drop(first);
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        agent.live_bytes().unwrap(),
        live_before,
        "live_bytes() once the realm's roots were dropped and collect ran twice"
    );

    let second = build_bindings(&mut agent, Shape::SPEC);
    use_every_binding(&mut agent, &second);
    let second_steps = run_scripts(&mut agent, &second);
    assert!(
        second_steps.heap_after <= steps.heap_after,
        "the second build left heap_bytes() at {}, the first at {}",
        second_steps.heap_after,
        steps.heap_after
    );
    println!(
        "host_187: f0() {} steps, g() {}; heap_bytes() after the build {} and {}, after the \
         scripts {} and {}; {} ms",
        steps.host[0],
        steps.script,
        first_heap_after,
        second.heap_after,
        steps.heap_after,
        second_steps.heap_after,
        started.elapsed().as_millis()
    );
}

/// What a property list and its index map add when the list outgrows 512 entries: the step
/// HOST-187 and `BINDINGS_REALM_LIVE_BYTES` name for the global's list at 512 (the steps at
/// 64, 128 and 256 are 6,272, 12,544 and 25,088: each twice the one before).
const LIST_STEP_AT_512: u64 = 50_176;

/// The same step at 256 entries, for a list of an interface prototype object.
const LIST_STEP_AT_256: u64 = 25_088;

/// HOST-187, the window of the global's list: the build defines 14 properties on the global
/// (`@@toStringTag` and the 13 interface names), and a property list and its index map grow by
/// doubling, so the rise of `live_bytes()` gains a step when those 14 take the global past 64,
/// 128, 256 or 512 own properties (6,272, 12,544, 25,088 and 50,176 bytes). With the host's own
/// globals defined first so that the 14 pass 64, 128 and 256 the rise stays at most
/// `BINDINGS_REALM_LIVE_BYTES`; passing 512 it is over it and at most the constant plus the
/// step at 512.
#[test]
fn host_187_the_ceiling_covers_the_global_up_to_512_own_properties() {
    let base = own_globals_of_the_realm();
    // The global is full at `power` own properties, so the first definition of the build
    // doubles its list and its index map.
    let own_globals = |power: usize| {
        assert!(
            base <= power,
            "the realm's global has {base} own properties, past {power}"
        );
        power - base
    };
    for power in [64usize, 128, 256] {
        let mut agent = support::host::agent().unwrap();
        let built = build_bindings(
            &mut agent,
            Shape {
                own_globals: own_globals(power),
                concentrated: false,
            },
        );
        let rise = live_rise_of(&built);
        println!(
            "host_187: the build past {power} own properties on the global raised live_bytes() by {rise}"
        );
        assert!(
            rise <= BINDINGS_REALM_LIVE_BYTES,
            "the build took the global past {power} own properties and raised live_bytes() by \
             {rise}, over {BINDINGS_REALM_LIVE_BYTES}"
        );
    }
    let mut agent = support::host::agent().unwrap();
    let built = build_bindings(
        &mut agent,
        Shape {
            own_globals: own_globals(512),
            concentrated: false,
        },
    );
    let rise = live_rise_of(&built);
    println!(
        "host_187: the build past 512 own properties on the global raised live_bytes() by {rise}"
    );
    assert!(
        rise > BINDINGS_REALM_LIVE_BYTES,
        "the build took the global past 512 own properties and raised live_bytes() by {rise}, \
         not over {BINDINGS_REALM_LIVE_BYTES}: the window of the list at 512 is gone"
    );
    assert!(
        rise <= BINDINGS_REALM_LIVE_BYTES + LIST_STEP_AT_512,
        "live_bytes() rose by {rise}, over {BINDINGS_REALM_LIVE_BYTES} + {LIST_STEP_AT_512}"
    );
}

/// HOST-187, the spread of the definitions: the 287 members on one interface prototype object
/// (distinct names) and the 273 properties on one other host object, in place of 22 or 23 on
/// each of the 13 and 10 or 11 on each of the 27, take both lists past 256 entries, so the rise
/// is over `BINDINGS_REALM_LIVE_BYTES` and at most that plus the step of a list at 256 entries.
/// An object that takes more definitions than the test's 24 follows `PROPERTY_LIVE_BYTES` and
/// the doubling of its list.
#[test]
fn host_187_the_ceiling_is_of_the_spread_of_the_definitions_over_the_objects() {
    // The 600 definitions of the build, by object: 24 or fewer on each of 13 prototype objects,
    // 10 or 11 on each of 27 others, 14 on the global; here 288 on the first prototype object
    // (287 members and `constructor`) and 273 on the first other object.
    let mut agent = support::host::agent().unwrap();
    let built = build_bindings(
        &mut agent,
        Shape {
            own_globals: 0,
            concentrated: true,
        },
    );
    let rise = live_rise_of(&built);
    println!("host_187: the 287 members on one prototype raised live_bytes() by {rise}");
    assert!(
        rise > BINDINGS_REALM_LIVE_BYTES,
        "live_bytes() rose by {rise}, not over {BINDINGS_REALM_LIVE_BYTES}"
    );
    assert!(
        rise <= BINDINGS_REALM_LIVE_BYTES + LIST_STEP_AT_256,
        "live_bytes() rose by {rise}, over {BINDINGS_REALM_LIVE_BYTES} + {LIST_STEP_AT_256}"
    );
}

/// The values `text` writes as "`name` = <value>", each read as the digits after it
/// (a comma between them allowed); `None` where no digit follows.
fn quoted_values(text: &str, name: &str) -> Vec<Option<u64>> {
    let marker = format!("`{name}` = ");
    text.match_indices(&marker)
        .map(|(at, _)| {
            let digits: String = text[at + marker.len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == ',')
                .filter(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        })
        .collect()
}

/// The design quotes each ceiling of `host/limits.rs` as "`NAME` = <value>" with the constant's
/// value, so that the document cannot state another number: the file `HOST_INTERFACE_DOC` names,
/// by default `docs/design/host-interface.md` of the workspace.
#[test]
fn the_design_quotes_the_ceilings_of_the_engine() {
    let path = match std::env::var_os("HOST_INTERFACE_DOC") {
        Some(path) => std::path::PathBuf::from(path),
        None => std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/design/host-interface.md"),
    };
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    for (name, value) in [
        ("HOST_FUNCTION_LIVE_BYTES", HOST_FUNCTION_LIVE_BYTES),
        ("HOST_OBJECT_LIVE_BYTES", HOST_OBJECT_LIVE_BYTES),
        ("PROPERTY_LIVE_BYTES", PROPERTY_LIVE_BYTES),
        ("BINDINGS_REALM_LIVE_BYTES", BINDINGS_REALM_LIVE_BYTES),
    ] {
        let quoted = quoted_values(&text, name);
        assert!(
            !quoted.is_empty(),
            "{} quotes no \"`{name}` = <value>\"",
            path.display()
        );
        assert_eq!(
            quoted,
            vec![Some(value); quoted.len()],
            "{} quotes `{name}` as another value than {value}",
            path.display()
        );
    }
}

/// The four intrinsics of HOST-185 (`webidl:define-the-iteration-methods`), each with the name
/// a script reads it by on `Array.prototype`.
const ITERATION_INTRINSICS: [(HostIntrinsic, &str); 4] = [
    (HostIntrinsic::ArrayPrototypeValues, "values"),
    (HostIntrinsic::ArrayPrototypeEntries, "entries"),
    (HostIntrinsic::ArrayPrototypeKeys, "keys"),
    (HostIntrinsic::ArrayPrototypeForEach, "forEach"),
];

/// The script of HOST-185, run with the globals `list`, `a` and `b`.
const NODE_LIST_SCRIPT: &str = "var r = [], it = list[Symbol.iterator](); \
     r.push(it.next().value === a, it.next().value === b, it.next().done); \
     var e = list.entries().next().value; \
     r.push(e[0] === 0 && e[1] === a, list.keys().next().value === 0, \
     list.values().next().value === a); \
     list.forEach(function (n, i) { r.push(n === (i ? b : a)); }); r.join()";

/// Make the host objects `a` and `b` and the host object `list` of HOST-185 in `realm`, and bind
/// the three as the globals of those names. `list` has the own data properties `0` and `1`
/// holding `a` and `b` and a `length` of 2, `@@iterator` as Web IDL's DefineMethodProperty
/// defines it ({ [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }), and
/// `entries`, `keys`, `values` and `forEach` as its CreateDataPropertyOrThrow does (all three
/// true), each from `well_known_symbol(Iterator)` and the intrinsics the host names.
fn define_node_list(agent: &mut Agent<TestHost>, realm: &Realm, global: &Root) {
    agent
        .with_cx(realm, |cx| {
            let realm_ref = cx.realm_ref(realm).unwrap();
            let on_object_prototype = |brand| on(Prototype::ObjectPrototypeOf(realm_ref), brand);
            let a = cx
                .new_host_object(on_object_prototype(NODE))
                .unwrap()
                .unwrap();
            let b = cx
                .new_host_object(on_object_prototype(NODE))
                .unwrap()
                .unwrap();
            let list = cx
                .new_host_object(on_object_prototype(OTHER))
                .unwrap()
                .unwrap();
            for (index, node) in [a, b].into_iter().enumerate() {
                let key = support::host::key(cx, &index.to_string());
                let descriptor = support::host::data(Value::Object(node), false, true, true);
                cx.define_property_or_throw(list, key, descriptor)
                    .unwrap()
                    .unwrap();
            }
            let length = support::host::key(cx, "length");
            let descriptor = support::host::data(Value::Number(2.0), false, false, true);
            cx.define_property_or_throw(list, length, descriptor)
                .unwrap()
                .unwrap();
            let iterator = cx.well_known_symbol(WellKnownSymbol::Iterator).unwrap();
            let values = cx
                .intrinsic(realm_ref, HostIntrinsic::ArrayPrototypeValues)
                .unwrap();
            define(
                cx,
                list,
                PropertyKey::Symbol(iterator),
                Value::Object(values),
            );
            for (which, name) in [
                (HostIntrinsic::ArrayPrototypeEntries, "entries"),
                (HostIntrinsic::ArrayPrototypeKeys, "keys"),
                (HostIntrinsic::ArrayPrototypeValues, "values"),
                (HostIntrinsic::ArrayPrototypeForEach, "forEach"),
            ] {
                let method = cx.intrinsic(realm_ref, which).unwrap();
                let key = support::host::key(cx, name);
                let descriptor = support::host::data(Value::Object(method), true, true, true);
                cx.define_property_or_throw(list, key, descriptor)
                    .unwrap()
                    .unwrap();
            }
            let global = support::host::object(cx, global);
            for (name, object) in [("a", a), ("b", b), ("list", list)] {
                bind(cx, global, name, Value::Object(object));
            }
        })
        .unwrap();
}

/// HOST-185 (`webidl:define-the-iteration-methods`): a host object `list` with indexed own data
/// properties `0` and `1` holding the host objects `a` and `b`, a `length` of 2, and own data
/// properties `@@iterator`, `entries`, `keys`, `values` and `forEach` defined from
/// `well_known_symbol(Iterator)` and the four intrinsics makes the script of HOST-185 answer
/// `"true,true,true,true,true,true,true,true"`, also after a script replaced
/// `Array.prototype.values`, `entries`, `keys`, `forEach` and `[Symbol.iterator]` before the host
/// defined them; `intrinsic(realm, ArrayPrototypeValues)` answers the same object as
/// `Array.prototype[Symbol.iterator]` read before that script.
#[test]
fn host_185_a_node_list_iterates_with_the_array_methods() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let global = support::host::global(&mut agent, &realm);
    let original = agent
        .with_cx(&realm, |cx| {
            let read = evaluate(cx, &realm, "Array.prototype[Symbol.iterator]");
            cx.root(read).unwrap()
        })
        .unwrap();
    let answer = Shown::Normal("\"true,true,true,true,true,true,true,true\"".to_string());

    define_node_list(&mut agent, &realm, &global);
    assert_eq!(
        eval_text(&mut agent, &realm, NODE_LIST_SCRIPT),
        answer,
        "with the original methods on Array.prototype"
    );

    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "function replaced() { return \"replaced\"; } \
             Array.prototype.values = Array.prototype.entries = Array.prototype.keys = \
             Array.prototype.forEach = Array.prototype[Symbol.iterator] = replaced; \
             [].values() + [].entries() + [].keys() + [].forEach() + [][Symbol.iterator]()"
        ),
        Shown::Normal("\"replacedreplacedreplacedreplacedreplaced\"".to_string())
    );
    define_node_list(&mut agent, &realm, &global);
    assert_eq!(
        eval_text(&mut agent, &realm, NODE_LIST_SCRIPT),
        answer,
        "after a script replaced the methods on Array.prototype"
    );

    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let named = cx
                .intrinsic(realm_ref, HostIntrinsic::ArrayPrototypeValues)
                .unwrap();
            assert_eq!(Value::Object(named), cx.get(&original).unwrap());
        })
        .unwrap();
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The four intrinsics of HOST-185 are the realm's originals: in a fresh realm each answers the
/// function the script reads from `Array.prototype` by its name (and `ArrayPrototypeValues` also
/// the one at `[Symbol.iterator]`), and once a script deleted all five properties and `collect`
/// ran twice, with no root the host holds, each still answers that function, live, with its
/// `name`.
#[test]
fn the_iteration_intrinsics_are_the_originals() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let originals = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let mut originals = Vec::new();
            for (which, name) in ITERATION_INTRINSICS {
                let read = evaluate(cx, &realm, &format!("Array.prototype.{name}"));
                let named = cx.intrinsic(realm_ref, which).unwrap();
                assert_eq!(
                    Value::Object(named),
                    read,
                    "{which:?} is Array.prototype.{name}"
                );
                originals.push(named);
            }
            let iterator = evaluate(cx, &realm, "Array.prototype[Symbol.iterator]");
            assert_eq!(Value::Object(originals[0]), iterator, "@@iterator");
            originals
        })
        .unwrap();

    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "delete Array.prototype.values && delete Array.prototype.entries && \
             delete Array.prototype.keys && delete Array.prototype.forEach && \
             delete Array.prototype[Symbol.iterator] && \
             [].values === undefined && [].entries === undefined && [].keys === undefined && \
             [].forEach === undefined && [][Symbol.iterator] === undefined"
        ),
        Shown::Normal("true".to_string())
    );
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            for ((which, name), original) in ITERATION_INTRINSICS.into_iter().zip(originals) {
                let named = cx.intrinsic(realm_ref, which).unwrap();
                assert_eq!(named, original, "{which:?} after the script deleted {name}");
                let shown = support::host::get(cx, named, "name");
                assert_eq!(support::host::text(cx, shown), name, "{which:?} is live");
            }
        })
        .unwrap();
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Host data that holds two BigInts, of which its trace lists the first, and a root the host
/// function `take` reads and drops.
struct BigIntKeeper {
    listed: Value,
    unlisted: Value,
    held: Option<Root>,
}

impl HostData for BigIntKeeper {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        tracer.value(self.listed);
    }
}

/// The host function `keep`: a host object whose `BigIntKeeper` holds the two arguments, which
/// the host keeps as its first kept object.
fn keep_bigints(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let listed = call.args.first().copied().unwrap_or(Value::Undefined);
    let unlisted = call.args.get(1).copied().unwrap_or(Value::Undefined);
    let data = BigIntKeeper {
        listed,
        unlisted,
        held: None,
    };
    let holder = cx
        .new_host_object(spec(OTHER, Some(Box::new(data))))
        .unwrap()?;
    cx.host_mut().kept = vec![Some(holder)];
    Ok(Value::Object(holder))
}

/// The holder `keep` made.
fn bigint_holder(cx: &Cx<'_, TestHost>) -> ObjectRef {
    cx.host().kept.first().copied().flatten().unwrap()
}

/// The host function `get`: the listed BigInt of the holder.
fn kept_bigint(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    let holder = bigint_holder(cx);
    Ok(cx
        .host_data::<BigIntKeeper>(holder, OTHER)
        .unwrap()
        .unwrap()
        .listed)
}

/// The host function `take`: read the BigInt of the root the holder keeps with `cx.get`, drop
/// that root, call its argument (a function whose allocation starts a collection) through
/// `cx.call`, and return the BigInt. A step that does not answer as the test needs makes it
/// return `undefined` or `null`, which the test refuses.
fn take_bigint(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let holder = bigint_holder(cx);
    let Ok(Some(data)) = cx.host_data_mut::<BigIntKeeper>(holder, OTHER) else {
        return Ok(Value::Undefined);
    };
    let Some(held) = data.held.take() else {
        return Ok(Value::Undefined);
    };
    let Ok(value @ Value::BigInt(_)) = cx.get(&held) else {
        return Ok(Value::Undefined);
    };
    drop(held);
    let churn = call.args.first().copied().unwrap_or(Value::Undefined);
    match cx.call(churn, Value::Undefined, &[]) {
        Ok(Ok(Value::Number(_))) => Ok(value),
        _ => Ok(Value::Null),
    }
}

/// HOST-219: a BigInt kept only in a host object's data and listed by its `trace` with
/// `Tracer::value` survives `collect`, and a second host function returns it equal to the
/// literal; one kept the same way but not listed is freed (`root` of it answers
/// `Err(StaleHandle)`, as HOST-218 shows for a String). And, as HOST-170 shows for an object, a
/// host function that reads a BigInt with `cx.get` from the only root that holds it, drops the
/// root, calls a function whose allocation starts a collection, and returns the BigInt,
/// answers it: the value read is handed out to the running scope.
#[test]
fn host_219_a_bigint_kept_in_host_data_survives_collect() {
    let mut limits = support::host::limits();
    limits.steps_per_entry = 1 << 26;
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    define_function(&mut agent, &realm, "keep", 2, keep_bigints, false);
    define_function(&mut agent, &realm, "get", 0, kept_bigint, false);
    define_function(&mut agent, &realm, "take", 1, take_bigint, false);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var holder = keep(123456789012345678901234567890n, -987654321098765432109876543210n); \
             typeof holder"
        ),
        Shown::Normal("\"object\"".to_string())
    );

    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));

    agent
        .with_cx(&realm, |cx| {
            let holder = bigint_holder(cx);
            let data = cx
                .host_data::<BigIntKeeper>(holder, OTHER)
                .unwrap()
                .unwrap();
            let (listed, unlisted) = (data.listed, data.unlisted);
            assert!(matches!(listed, Value::BigInt(_)), "{listed:?}");
            assert!(matches!(unlisted, Value::BigInt(_)), "{unlisted:?}");
            assert!(cx.root(listed).is_ok());
            assert_eq!(cx.root(unlisted).err(), Some(HostError::StaleHandle));
        })
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "get() === 123456789012345678901234567890n"
        ),
        Shown::Normal("true".to_string())
    );

    let n = (2 * agent.heap_bytes().unwrap()).max(1 << 20);
    let churn = format!("function churn() {{ return \"x\".repeat({n}).length; }} 1");
    assert_eq!(
        eval_text(&mut agent, &realm, &churn),
        Shown::Normal("1".to_string())
    );
    let Outcome::Normal(root) =
        support::script::eval(&mut agent, &realm, "123456789012345678901234567890n")
    else {
        panic!("the literal did not answer Normal");
    };
    agent
        .with_cx(&realm, |cx| {
            let holder = bigint_holder(cx);
            cx.host_data_mut::<BigIntKeeper>(holder, OTHER)
                .unwrap()
                .unwrap()
                .held = Some(root);
        })
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "take(churn) === 123456789012345678901234567890n"
        ),
        Shown::Normal("true".to_string()),
        "n = {n}"
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The steps of a host function made with the [[IsHTMLDDA]] slot, as `$262.IsHTMLDDA` of the
/// runner answers: `null` for every call.
fn answers_null(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Null)
}

/// Define the global `name` as a host function made by `new_html_dda_function`, holding `data`.
fn define_html_dda(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    name: &str,
    length: u32,
    data: Option<Box<dyn HostData>>,
) {
    let global_root = support::host::global(agent, realm);
    agent
        .with_cx(realm, |cx| {
            let realm_ref = cx.realm_ref(realm).unwrap();
            let function = cx
                .new_html_dda_function(realm_ref, name, length, answers_null, data)
                .unwrap()
                .unwrap();
            let global = support::host::object(cx, &global_root);
            bind(cx, global, name, Value::Object(function));
        })
        .unwrap();
}

/// Each script in `scripts` answers `true` in `realm`.
fn all_true(agent: &mut Agent<TestHost>, realm: &Realm, scripts: &[&str]) {
    for script in scripts {
        assert_eq!(
            eval_text(agent, realm, script),
            Shown::Normal("true".to_string()),
            "{script}"
        );
    }
}

/// HOST-115: a host function made with the [[IsHTMLDDA]] slot (`#sec-IsHTMLDDA-internal-slot`)
/// is `"undefined"` to `typeof`, `false` to ToBoolean (`!`, `?:`, `&&`, `||`, `Boolean`) and
/// equal to `null` and `undefined` by `==` in both orders (B.3.6.1 to B.3.6.3), and an object
/// to everything else: `===`, `Object.is`, `??`, `?.`, a default parameter and `==` between two
/// such objects see it. A host function made without the slot is a function to all of them.
#[test]
fn host_115_a_host_function_with_is_html_dda_is_undefined_to_typeof_false_to_not_and_equal_to_null()
{
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_html_dda(&mut agent, &realm, "dda", 1, None);
    define_function(&mut agent, &realm, "plain", 1, answers_null, false);
    all_true(
        &mut agent,
        &realm,
        &[
            "typeof dda === 'undefined'",
            "!dda === true",
            "(dda ? 1 : 2) === 2",
            "(dda && 1) === dda",
            "(dda || 1) === 1",
            "Boolean(dda) === false",
            "dda == null",
            "null == dda",
            "dda == undefined",
            "undefined == dda",
            "!(dda != null)",
            "dda == dda",
            "dda !== undefined",
            "dda !== null",
            "!(dda === undefined)",
            "!Object.is(dda, undefined)",
            "(dda ?? 1) === dda",
            "dda?.name === 'dda'",
            "((x = 1) => x)(dda) === dda",
            "(function ({ a = 1 }) { return a; })({ a: dda }) === dda",
            "typeof plain === 'function'",
            "!!plain",
            "plain != null",
            "(plain ?? 1) === plain",
            "(undefined ?? 4) === 4",
            "(null ?? 4) === 4",
            "(0 ?? 4) === 0",
            "undefined?.x === undefined",
            "null?.x === undefined",
            "dda?.x === undefined",
            "(function () { var v = dda; v ??= 5; return v === dda; })()",
            "(function () { var v = null; v ??= 5; return v === 5; })()",
            "(function () { var v = undefined; v ??= 5; return v === 5; })()",
        ],
    );
}

/// HOST-320: a host function made by `new_html_dda_function`, with data or without, is
/// callable (its steps run with the arguments), has its `name` and `length`, `Function.prototype`
/// for its prototype and the builtin tag "Function", and `bind` makes a function of it.
#[test]
fn host_320_a_host_function_made_as_html_dda_is_callable_and_undefined_to_typeof() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_html_dda(&mut agent, &realm, "dda", 2, None);
    define_html_dda(&mut agent, &realm, "withData", 0, Some(Box::new(Text)));
    all_true(
        &mut agent,
        &realm,
        &[
            "dda() === null",
            "dda('') === null",
            "dda(1, 2, 3) === null",
            "dda.name === 'dda' && dda.length === 2",
            "Object.getPrototypeOf(dda) === Function.prototype",
            "Object.prototype.toString.call(dda) === '[object Function]'",
            "Function.prototype.call.call(dda, undefined) === null",
            "typeof dda.bind(null) === 'function'",
            "typeof withData === 'undefined'",
            "withData() === null",
            "withData == null",
        ],
    );
}

/// A host function made with the slot is charged like the same function without it, since the
/// record sits inline in the function's behaviour, and a collection frees it and credits all
/// of it: `live_bytes()` rises by the same amount for the two, without data and with it, and
/// reads its value from before them once the host dropped them and `collect` ran twice.
#[test]
fn a_host_function_with_the_slot_is_charged_like_one_without_and_collected() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    collect(&mut agent);
    let before = agent.live_bytes().unwrap();
    let mut rises = Vec::new();
    let mut roots = Vec::new();
    for (slot, with_data) in [(false, false), (true, false), (false, true), (true, true)] {
        let (rise, root) = live_rise(&mut agent, &realm, |cx| {
            let data: Option<Box<dyn HostData>> = with_data.then(|| Box::new(Text) as _);
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let made = if slot {
                cx.new_html_dda_function(realm_ref, "function", 0, answers_null, data)
            } else {
                cx.new_host_function(realm_ref, "function", 0, answers_null, false, data)
            };
            cx.root(Value::Object(made.unwrap().unwrap())).unwrap()
        });
        rises.push(rise);
        roots.push(root);
    }
    assert!(rises[0] > 0, "{rises:?}");
    assert_eq!(rises[0], rises[1], "without data: {rises:?}");
    assert_eq!(rises[2], rises[3], "with data: {rises:?}");
    drop(roots);
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        agent.live_bytes().unwrap(),
        before,
        "live_bytes() once the host dropped them and collect ran twice"
    );
}

// ---- more cases for the [[IsHTMLDDA]] slot ----

/// A script's outcome as one line: the value as `show` writes it, `throw <name>`, `parse error`.
fn outcome_line(outcome: Shown) -> String {
    match outcome {
        Shown::Normal(text) => text,
        Shown::Throw(name) => format!("throw {name}"),
        Shown::Errors(_) => "throw SyntaxError".to_string(),
        Shown::Terminated(termination) => format!("terminated {termination:?}"),
    }
}

/// An agent and realm with the global `dda` (a host function with the slot, answering `null`).
fn dda_world() -> (Agent<TestHost>, Realm) {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_html_dda(&mut agent, &realm, "dda", 0, None);
    (agent, realm)
}

/// `script` as an indirect `eval` of a String literal: its `let`, `const` and `class` stay in the
/// eval's own scope, so one realm runs many scripts.
fn eval_quote(script: &str) -> String {
    let mut text = String::from("(0, eval)(\"");
    for c in script.chars() {
        match c {
            '\\' => text.push_str("\\\\"),
            '"' => text.push_str("\\\""),
            '\n' => text.push_str("\\n"),
            other => text.push(other),
        }
    }
    text.push_str("\")");
    text
}

/// The scripts of `cases` (script, expected line) that do not give the expected line, one text
/// each. `fresh`: each script in an agent of its own (a script that changes `dda`).
fn cases_not_met(cases: &[(&str, &str)], fresh: bool) -> Vec<String> {
    let mut bad = Vec::new();
    let mut shared = dda_world();
    for (script, expected) in cases {
        let got = if fresh {
            let (mut agent, realm) = dda_world();
            outcome_line(eval_text(&mut agent, &realm, script))
        } else {
            let wrapped = eval_quote(script);
            outcome_line(eval_text(&mut shared.0, &shared.1, &wrapped))
        };
        if got != *expected {
            bad.push(format!(
                "{script}\n   expected {expected}\n   got      {got}"
            ));
        }
    }
    bad
}

fn scripts_not_true(scripts: &[&str], fresh: bool) -> Vec<String> {
    let cases: Vec<(&str, &str)> = scripts.iter().map(|s| (*s, "true")).collect();
    cases_not_met(&cases, fresh)
}

#[test]
fn language_reads_the_slot() {
    let bad = scripts_not_true(
        &[
            "typeof dda === 'undefined'",
            "typeof typeof dda === 'string'",
            "var o = {a: dda}; typeof o.a === 'undefined'",
            "typeof this.dda === 'undefined'",
            "typeof globalThis['dda'] === 'undefined'",
            "(function () { return typeof arguments[0]; })(dda) === 'undefined'",
            "!dda",
            "!!dda === false",
            "Boolean(dda) === false",
            "new Boolean(dda).valueOf() === false",
            "Boolean.prototype.valueOf.call(new Boolean(dda)) === false",
            "(dda ? 1 : 2) === 2",
            "var r = 0; if (dda) { r = 1; } else { r = 2; } r === 2",
            "var n = 0; while (dda) { n++; break; } n === 0",
            "var n = 0; for (; dda;) { n++; break; } n === 0",
            "var n = 0; do { n++; } while (dda); n === 1",
            "(dda && 1) === dda",
            "(dda || 1) === 1",
            "var v = dda; v &&= 1; v === dda",
            "var v = dda; v ||= 1; v === 1",
            "var o = {p: dda}; o.p &&= 1; o.p === dda",
            "var o = {p: dda}; o.p ||= 1; o.p === 1",
            "[dda, 1].filter(Boolean).length === 1",
            "[1].find(function () { return dda; }) === undefined",
            "[1].findIndex(function () { return dda; }) === -1",
            "[1].some(function () { return dda; }) === false",
            "[1].every(function () { return dda; }) === false",
            "[1].filter(function () { return dda; }).length === 0",
            "[1].findLast(function () { return dda; }) === undefined",
            "[1].findLastIndex(function () { return dda; }) === -1",
            "('x' in new Proxy({}, { has: function () { return dda; } })) === false",
            "Reflect.has(new Proxy({}, { has: function () { return dda; } }), 'x') === false",
            "Reflect.set(new Proxy({}, { set: function () { return dda; } }), 'x', 1) === false",
            "Reflect.deleteProperty(new Proxy({}, { deleteProperty: function () { return dda; } }), 'x') === false",
            "(function () { try { Object.defineProperty(new Proxy({}, { defineProperty: function () { return dda; } }), 'x', { value: 1 }); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "dda == null",
            "null == dda",
            "dda == undefined",
            "undefined == dda",
            "(dda != null) === false",
            "(null != dda) === false",
            "(dda != undefined) === false",
            "(undefined != dda) === false",
            "var r; switch (dda) { case undefined: r = 1; break; case null: r = 2; break; default: r = 3; } r === 3",
            "(function (a = 1) { return a; })(dda) === dda",
            "(function ({ a = 1 }) { return a; })({ a: dda }) === dda",
            "(function ([a = 1]) { return a; })([dda]) === dda",
            "var { a = 1 } = { a: dda }; a === dda",
            "var [b = 1] = [dda]; b === dda",
            "Object.defineProperty({}, 'x', { value: 1, enumerable: dda }).propertyIsEnumerable('x') === false",
            "Object.getOwnPropertyDescriptor(Object.defineProperty({}, 'x', { value: 1, writable: dda, configurable: dda }), 'x').writable === false",
            "var a = [1, 2]; a[Symbol.isConcatSpreadable] = dda; [].concat(a).length === 1",
            "(function () { return dda ? 'y' : 'n'; })() === 'n'",
            "var o = { get x() { return dda; } }; (o.x ? 1 : 2) === 2",
            "var s = 0; for (var i = 0; i < 3; i++) { s += dda ? 10 : 1; } s === 3",
        ],
        false,
    );
    assert!(bad.is_empty(), "{} red:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn language_does_not_read_the_slot() {
    let bad = scripts_not_true(
        &[
            "(dda === undefined) === false",
            "(dda === null) === false",
            "(undefined === dda) === false",
            "(dda ?? 1) === dda",
            "dda?.name === 'dda'",
            "dda?.() === null",
            "var v = dda; v ??= 1; v === dda",
            "var o = { p: dda }; o.p ??= 1; o.p === dda",
            "Object.is(dda, undefined) === false",
            "Object.is(dda, null) === false",
            "[dda].includes(undefined) === false",
            "[undefined].includes(dda) === false",
            "[dda].indexOf(undefined) === -1",
            "[null].indexOf(dda) === -1",
            "[dda].includes(dda) === true",
            "new Set([dda]).has(undefined) === false",
            "new Set([dda]).has(null) === false",
            "new Set([dda]).has(dda) === true",
            "new Map([[dda, 1]]).get(undefined) === undefined",
            "new Map([[dda, 1]]).get(dda) === 1",
            "(dda == 0) === false",
            "(dda == '') === false",
            "(dda == false) === false",
            "(dda == NaN) === false",
            "(dda == 'undefined') === false",
            "(dda == 'null') === false",
            "(dda == {}) === false",
            "(0 == dda) === false",
            "(false == dda) === false",
            "dda == dda",
            "(dda == Object(1n)) === false",
            "(dda == 1n) === false",
            "typeof String(dda) === 'string'",
            "String(dda) !== 'undefined' && String(dda) !== 'null'",
            "typeof (dda + '') === 'string'",
            "(dda + '') !== 'undefined'",
            "JSON.stringify([dda]) === '[null]'",
            "JSON.stringify({ a: dda }) === '{}'",
            "JSON.stringify(dda) === undefined",
            "typeof dda === 'undefined' && dda !== undefined",
            "Object(dda) === dda",
            "dda instanceof Function",
            "Reflect.apply(dda, undefined, []) === null",
            "Array.from({ length: 1 }, dda)[0] === null",
            "Array.from([1], dda)[0] === null",
            "[1].map(dda)[0] === null",
            "Object.getOwnPropertyDescriptor(Object.defineProperty({}, 'x', { get: dda }), 'x').get === dda",
            "Object.defineProperty({}, 'x', { get: dda }).x === null",
            "Object.defineProperty({}, 'x', { set: dda }).x === undefined",
            "typeof new Proxy(dda, {}) === 'function'",
            "!!new Proxy(dda, {})",
            "(new Proxy(dda, {}) == null) === false",
            "typeof dda.bind() === 'function'",
            "(dda.bind() == null) === false",
            "(function () { try { class A extends dda {} return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { new dda(); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "Object.prototype.toString.call(dda) === '[object Function]'",
            "typeof Function.prototype.toString.call(dda) === 'string'",
            "Array.from(dda).length === 0",
            "(function () { return this; }).call(dda) === dda",
            "var {} = dda; true",
            "Object.keys(dda).length === 0",
            "Object.getPrototypeOf(Object.create(dda)) === dda",
            "Object.getPrototypeOf(Object.setPrototypeOf({}, dda)) === dda",
            "Object.getPrototypeOf({ __proto__: dda }) === dda",
            "Reflect.setPrototypeOf({}, dda)",
            "(function () { try { Object.create(undefined); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "typeof String.prototype.trim.call(dda) === 'string'",
            "typeof Array.prototype.join.call(dda) === 'string'",
            "(function () { 'use strict'; return this; }).call(dda) === dda",
            "with (dda) { typeof name === 'string'; }",
            "var o = Object.create(null); o.k = dda; o.k === dda",
            "new Error('m', dda).message === 'm'",
            "new Error('m', { cause: dda }).cause === dda",
            "[3, 1, 2].sort(dda).join() === '3,1,2'",
            "[3, 1, 2].toSorted(dda).join() === '3,1,2'",
            "JSON.parse('1', dda) === null",
            "JSON.stringify(1, dda) === 'null'",
            "JSON.stringify({ a: 1 }, dda) === 'null'",
            "JSON.stringify({ a: 1 }, null, dda) === '{\"a\":1}'",
            "JSON.stringify({ toJSON: dda }) === 'null'",
            "var o = { [Symbol.toPrimitive]: dda, valueOf: function () { return 5; } }; +o === 0",
            "var o = { [Symbol.hasInstance]: dda }; (1 instanceof o) === false",
            "(function () { try { Array.from({ length: 0, [Symbol.iterator]: dda }); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { new Map(dda); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { new Set(dda); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { new WeakMap(dda); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { var [] = dda; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { for (var x of dda) { } return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { [...dda]; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { (function () { for (var x of { [Symbol.iterator]: function () { return { next: function () { return { done: false, value: 1 }; }, return: dda }; } }) { break; } })(); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "(function () { try { class A extends Array { static get [Symbol.species]() { return dda; } } new A().map(function (x) { return x; }); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "var a = []; a.constructor = dda; Array.isArray(a.map(function (x) { return x; }))",
            "'abc'.replace({ [Symbol.replace]: dda }, 'x') === null",
            "'abc'.split({ [Symbol.split]: dda }) === null",
            "'abc'.match({ [Symbol.match]: dda }) === null",
            "'abc'.search({ [Symbol.search]: dda }) === null",
            "'abc'.matchAll({ [Symbol.matchAll]: dda }) === null",
            "'abc'.replaceAll({ [Symbol.replace]: dda }, 'x') === null",
            "'abc'.startsWith({ [Symbol.match]: dda }) === false",
            "'abc'.includes({ [Symbol.match]: dda }) === false",
            "'abc'.endsWith({ [Symbol.match]: dda }) === false",
            "(function () { try { 'abc'.startsWith({ [Symbol.match]: function () { } }); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "var it = (function* () { return (yield 1) ?? 'n'; })(); it.next(); it.next(dda).value === dda",
            "var g = (function* () { yield dda; })(); g.next().value === dda",
        ],
        false,
    );
    assert!(bad.is_empty(), "{} red:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn language_slot_with_changed_function() {
    let bad = scripts_not_true(
        &[
            "dda.toString = function () { return 'b'; }; 'abc'.replace(dda, 'x') === 'axc'",
            "dda.toString = function () { return 'a'; }; 'bab'.split(dda).join('|') === 'b|b'",
            "dda.toString = function () { return 'b'; }; 'abc'.split(dda).length === 2",
            "dda.q = 1; ({ ...dda }).q === 1",
            "dda.q = 1; Object.assign({}, dda).q === 1",
            "dda.q = 1; var ks = []; for (var k in dda) { ks.push(k); } ks.join() === 'q'",
            "dda.q = 1; var { q } = dda; q === 1",
            "dda.q = 1; (function ({ q }) { return q; })(dda) === 1",
            "dda.q = 1; dda?.q === 1",
            "dda.q = 1; Object.entries(dda).join() === 'q,1'",
            "Object.defineProperty(dda, 'length', { value: 3 }); (function () { return arguments.length; }).apply(null, dda) === 3",
            "Object.defineProperty(dda, 'length', { value: 3 }); Reflect.apply(function () { return arguments.length; }, null, dda) === 3",
            "Object.defineProperty(dda, 'length', { value: 2 }); Array.prototype.slice.call(dda).length === 2",
            "dda.x = true; var x = 'outer'; with ({ x: 'inner', [Symbol.unscopables]: dda }) { x === 'outer'; }",
            "dda[Symbol.toPrimitive] = function () { return 7; }; +dda === 7",
            "dda.valueOf = function () { return 0; }; dda == 0",
            "dda.toString = function () { return 'undefined'; }; dda == 'undefined'",
            "dda.valueOf = function () { return false; }; dda == false",
            "dda.valueOf = function () { return 1; }; dda + 1 === 2",
            "Object.defineProperty(dda, 'name', { value: 'zz' }); dda.name === 'zz' && typeof dda === 'undefined'",
            "Object.setPrototypeOf(dda, null); typeof dda === 'undefined' && !dda && dda == null && dda !== undefined",
            "Object.setPrototypeOf(dda, { z: 1 }); dda.z === 1 && dda() === null",
            "Object.preventExtensions(dda); Object.isFrozen(dda) === false && typeof dda === 'undefined'",
            "Object.freeze(dda); typeof dda === 'undefined' && dda() === null",
            "var p = new Proxy({}, { getPrototypeOf: function () { return dda; } }); Object.getPrototypeOf(p) === dda",
            "var p = new Proxy({}, { ownKeys: function () { return dda; } }); Object.keys(p).length === 0",
        ],
        true,
    );
    assert!(bad.is_empty(), "{} red:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn compiled_nullish_and_optional_chains() {
    let cases: &[(&str, &str)] = &[
        ("(null ?? undefined ?? 3) === 3", "true"),
        ("(null ?? 2 ?? 3) === 2", "true"),
        ("(undefined ?? null ?? 4) === 4", "true"),
        ("(0 ?? 1) === 0", "true"),
        ("('' ?? 1) === ''", "true"),
        ("(false ?? 1) === false", "true"),
        ("(NaN ?? 1) !== 1", "true"),
        ("(dda ?? 2 ?? 3) === dda", "true"),
        ("(null ?? dda ?? 3) === dda", "true"),
        ("(undefined ?? dda) === dda", "true"),
        ("((null ?? 0) || 5) === 5", "true"),
        ("((undefined ?? 7) || 5) === 7", "true"),
        ("((dda ?? 0) || 5) === 5", "true"),
        ("((dda ?? 0) && 5) === dda", "true"),
        ("(null ?? (dda ?? 9)) === dda", "true"),
        ("((null ?? null) ?? 6) === 6", "true"),
        ("((null ?? dda) ?? 6) === dda", "true"),
        (
            "[1, null ?? 2, undefined ?? 3, dda ?? 4].length === 4",
            "true",
        ),
        (
            "[1, null ?? 2, undefined ?? 3, 0 ?? 4].join() === '1,2,3,0'",
            "true",
        ),
        (
            "(function (a, b, c) { return [a, b, c].join(); })(1, null ?? 2, 3) === '1,2,3'",
            "true",
        ),
        (
            "(function (a, b, c) { return [a, b, c].join(); })(1, null?.x, 3) === '1,,3'",
            "true",
        ),
        (
            "var n = 0; for (var i = 0; i < 5; i++) { n += (null ?? 1); } n === 5",
            "true",
        ),
        (
            "var n = 0; for (var i = 0; i < 5; i++) { n += (i ?? 9); } n === 10",
            "true",
        ),
        (
            "var n = 0; for (var i = 0; i < 5; i++) { n += ((i % 2 ? null : undefined) ?? 1); } n === 5",
            "true",
        ),
        (
            "var r; switch (1) { case (null ?? 1): r = 'ok'; break; default: r = 'no'; } r === 'ok'",
            "true",
        ),
        (
            "var r; switch (null ?? 1) { case 1: r = 'ok'; break; default: r = 'no'; } r === 'ok'",
            "true",
        ),
        (
            "var r = 0; try { r = null ?? 1; } finally { r += 1; } r === 2",
            "true",
        ),
        (
            "`${null ?? 'a'}${null?.b}${0 ?? 'z'}` === 'aundefined0'",
            "true",
        ),
        ("({ [null ?? 'k']: 1 }).k === 1", "true"),
        (
            "class A extends (null ?? Object) {} Object.getPrototypeOf(A) === Object",
            "true",
        ),
        ("[...(null ?? [1, 2])].length === 2", "true"),
        ("(null ?? function () { return 4; })() === 4", "true"),
        ("new (null ?? Object)() instanceof Object", "true"),
        ("1 + (null ?? 2) * 3 === 7", "true"),
        (
            "var a = null; var b = (a ?? 1) + (a ?? 2) + (a ?? 3); b === 6",
            "true",
        ),
        ("var a = null; a?.b?.[c]?.(d) === undefined", "true"),
        ("var a = {}; a?.b?.[c]?.(d) === undefined", "true"),
        (
            "var a = {b: {k: null}}; var c = 'k'; a?.b?.[c]?.(d) === undefined",
            "true",
        ),
        (
            "var a = {b: {k: dda}}; var c = 'k'; var d = 1; a?.b?.[c]?.(d) === null",
            "true",
        ),
        (
            "var a = {b: {k: function (x) { return x + 1; }}}; var c = 'k'; var d = 1; a?.b?.[c]?.(d) === 2",
            "true",
        ),
        ("var a = null; delete a?.b === true", "true"),
        (
            "var a = {b: 1}; delete a?.b === true && !('b' in a)",
            "true",
        ),
        ("var a = null; delete a?.b.c === true", "true"),
        (
            "var a = {b: {c: 1}}; delete a?.b.c === true && !('c' in a.b)",
            "true",
        ),
        (
            "var a = {b: {c: function () { return this; }}}; a?.b.c() === a.b",
            "true",
        ),
        (
            "var a = {b: {c: function () { return this; }}}; a?.b?.c() === a.b",
            "true",
        ),
        (
            "var a = {b: {c: function () { return this; }}}; a?.b.c?.() === a.b",
            "true",
        ),
        ("var a = null; a?.b.c(zzz) === undefined", "true"),
        ("var a = null; a?.b.c.d.e === undefined", "true"),
        (
            "(function () { try { var a = null; (a?.b).c(); return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "true",
        ),
        (
            "var a = { b: function () { return this; } }; (a?.b)() === a",
            "true",
        ),
        (
            "var a = { b: function () { return this; } }; (a?.b)?.() === a",
            "true",
        ),
        (
            "var a = { b: function () { return this; } }; a?.b() === a",
            "true",
        ),
        (
            "var a = { b: function () { return this; } }; a?.['b']() === a",
            "true",
        ),
        ("var x = 0; var a = null; a?.[x++]; x === 0", "true"),
        ("var x = 0; var a = {}; a?.[x++]; x === 1", "true"),
        ("var a = null; typeof a?.b === 'undefined'", "true"),
        ("var a = null; (a?.b ?? 'd') === 'd'", "true"),
        ("var a = { b: null }; (a?.b ?? 'd') === 'd'", "true"),
        ("var a = { b: 0 }; (a?.b ?? 'd') === 0", "true"),
        ("var a = { b: dda }; (a?.b ?? 'd') === dda", "true"),
        ("var a = { b: dda }; a?.b?.name === 'dda'", "true"),
        ("var a = { b: dda }; a.b?.() === null", "true"),
        ("var a = { b: dda }; a?.b?.() === null", "true"),
        (
            "var o = { f: function (x) { return [this === o, x]; } }; o?.f(null?.z ?? 1).join() === 'true,1'",
            "true",
        ),
        (
            "var b = { c: 'k' }; var a = { k: 5 }; a?.[b?.c] === 5",
            "true",
        ),
        (
            "var b = null; var a = { k: 5 }; a?.[b?.c] === undefined",
            "true",
        ),
        ("var f = null; f?.() === undefined", "true"),
        ("var f = function () { return 1; }; f?.() === 1", "true"),
        ("var f = dda; f?.() === null", "true"),
        ("var a = 1; (a ?.5 : 1) === 0.5", "true"),
        ("var a = null; (a ?.5 : 1) === 1", "true"),
        ("var a = 0; (a ?.5 : 1) === 1", "true"),
        (
            "var a = { b: function () {} }; a?.b`x`",
            "throw SyntaxError",
        ),
        ("var a = {}; a?.b = 1", "throw SyntaxError"),
        ("var a = {}; a?.b++", "throw SyntaxError"),
        ("var a = {}; new a?.b()", "throw SyntaxError"),
        ("var a = {}; for (a?.b of []) ;", "throw SyntaxError"),
        ("var a = {}; [a?.b] = [1]", "throw SyntaxError"),
        (
            "class A { get x() { return null; } } class B extends A { m() { return super.x ?? 'y'; } } new B().m() === 'y'",
            "true",
        ),
        (
            "class A { get x() { return null; } } class B extends A { m() { return super.x?.y; } } new B().m() === undefined",
            "true",
        ),
        (
            "class A { } A.prototype.x = null; class B extends A { m() { super.x ??= 5; return this.x; } } new B().m() === 5",
            "true",
        ),
        (
            "class A { } A.prototype.x = 0; class B extends A { m() { super.x ??= 5; return this.x; } } new B().m() === 0",
            "true",
        ),
        (
            "class A { } A.prototype.x = dda; class B extends A { m() { super.x ??= 5; return this.x; } } new B().m() === dda",
            "true",
        ),
        (
            "class A { } A.prototype.x = dda; class B extends A { m() { super.x ||= 5; return this.x; } } new B().m() === 5",
            "true",
        ),
        (
            "var g = function* () { return (yield 1) ?? (yield 2); }; var it = g(); var a = it.next(); var b = it.next(null); var c = it.next(9); [a.value, b.value, c.value, c.done].join() === '1,2,9,true'",
            "true",
        ),
        (
            "var g = function* () { return (yield 1) ?? (yield 2); }; var it = g(); it.next(); var b = it.next(0); [b.value, b.done].join() === '0,true'",
            "true",
        ),
        (
            "var g = function* () { return (yield 1) ?? (yield 2); }; var it = g(); it.next(); var b = it.next(dda); b.value === dda && b.done",
            "true",
        ),
        (
            "var g = function* () { return (yield) ?? 5; }; var it = g(); it.next(); it.next().value === 5",
            "true",
        ),
        (
            "var x = { k: 'v' }; var g = function* () { return x?.[yield 'k']; }; var it = g(); it.next(); it.next('k').value === 'v'",
            "true",
        ),
        (
            "var x = null; var g = function* () { return x?.[yield 'k']; }; var it = g(); var r = it.next(); r.value === undefined && r.done",
            "true",
        ),
        (
            "var x = { f: function (a) { return a; } }; var g = function* () { return x?.f(yield 1); }; var it = g(); it.next(); it.next(8).value === 8",
            "true",
        ),
        (
            "var x = null; var g = function* () { return x?.f(yield 1); }; var it = g(); var r = it.next(); r.done && r.value === undefined",
            "true",
        ),
        ("var o = { p: null }; o.p ??= 3; o.p === 3", "true"),
        ("var o = {}; o.p ??= 3; o.p === 3", "true"),
        ("var o = { p: 0 }; o.p ??= 3; o.p === 0", "true"),
        (
            "var n = 0; var o = { p: null }; o[(n++, 'p')] ??= 4; n === 1 && o.p === 4",
            "true",
        ),
        (
            "var n = 0; var o = { p: 1 }; o[(n++, 'p')] ??= (n = 100); n === 1 && o.p === 1",
            "true",
        ),
        (
            "var n = 0; var o = { p: dda }; o[(n++, 'p')] ??= (n = 100); n === 1 && o.p === dda",
            "true",
        ),
        (
            "var n = 0; var o = { p: dda }; o[(n++, 'p')] ||= (n += 10); n === 11 && o.p === 11",
            "true",
        ),
        (
            "var n = 0; var o = { p: dda }; o[(n++, 'p')] &&= (n += 10); n === 1 && o.p === dda",
            "true",
        ),
        (
            "class C { #p = null; #q = 0; m() { this.#p ??= 5; this.#q ??= 6; return this.#p + ':' + this.#q; } } new C().m() === '5:0'",
            "true",
        ),
        (
            "class C { #p = dda; m() { this.#p ??= 5; return this.#p === dda; } } new C().m()",
            "true",
        ),
        (
            "class C { #p = 1; static t(o) { return o?.#p; } } C.t(null) === undefined && C.t(new C()) === 1",
            "true",
        ),
        (
            "class C { #p = null; static t(o) { return o?.#p ?? 'd'; } } C.t(new C()) === 'd'",
            "true",
        ),
        (
            "var o = { x: null }; with (o) { x ??= 7; } o.x === 7",
            "true",
        ),
        (
            "var o = { x: 1 }; with (o) { x ??= zzz; } o.x === 1",
            "true",
        ),
        (
            "var o = { x: dda }; with (o) { x ??= zzz; } o.x === dda",
            "true",
        ),
        (
            "var o = { x: dda }; with (o) { x ||= 3; } o.x === 3",
            "true",
        ),
        (
            "var o = { x: null }; with (o) { x ??= (delete o.x, 7); } o.x === 7",
            "true",
        ),
        (
            "const c = null; (function () { try { c ??= 1; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "true",
        ),
        ("const c = 1; c ??= zzz; c === 1", "true"),
        ("const c = dda; c ??= zzz; c === dda", "true"),
        (
            "const c = dda; (function () { try { c ||= 1; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "true",
        ),
        ("const c = dda; c &&= zzz; c === dda", "true"),
        (
            "const c = 0; (function () { try { c ||= 1; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "true",
        ),
        ("const c = 1; c ||= zzz; c === 1", "true"),
        ("const c = 0; c &&= zzz; c === 0", "true"),
        (
            "const c = 1; (function () { try { c &&= 2; return 'no'; } catch (e) { return e.name; } })() === 'TypeError'",
            "true",
        ),
        ("var x; x ??= 1; x === 1", "true"),
        ("let l = undefined; l ??= 2; l === 2", "true"),
        ("var f = function () { }; f.name === 'f'", "true"),
        ("var fn; fn ??= function () { }; fn.name === 'fn'", "true"),
        ("var fn = null; fn ??= () => 1; fn.name === 'fn'", "true"),
        ("var fn = null; fn ||= class { }; fn.name === 'fn'", "true"),
        (
            "var o = { p: null }; o.p ??= function () { }; o.p.name === ''",
            "true",
        ),
        (
            "(function () { var a = null; var r = []; for (var i = 0; i < 3; i++) { r.push(a?.b ?? i); } return r.join(); })() === '0,1,2'",
            "true",
        ),
        (
            "var a = { b: { c: { d: 1 } } }; a?.b?.c?.d === 1 && a?.x?.c?.d === undefined && a.b?.x?.d === undefined",
            "true",
        ),
        ("var a = { b: null }; a?.b?.c?.d?.e === undefined", "true"),
        (
            "var a = { b: undefined }; (a.b ?? a.c ?? a?.d ?? 'z') === 'z'",
            "true",
        ),
    ];
    let mut bad = cases_not_met(cases, false);
    let more = cases_not_met(
        &[
            (
                "var n = 0; var a = null; for (var i = 0; i < 20; i++) { n += (a?.b ?? 1); } n",
                "20",
            ),
            (
                "var s = ''; var o = { a: { b: 1 } }; for (var i = 0; i < 4; i++) { s += (o?.a?.b ?? 0); } s",
                "\"1111\"",
            ),
        ],
        false,
    );
    bad.extend(more);
    assert!(bad.is_empty(), "{} red:\n{}", bad.len(), bad.join("\n"));
}

/// A function made without the slot and one made with it, with and without data: the same answers
/// to the reads of a host.
#[test]
fn holder_without_data_reads_like_a_function_without_the_slot() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let (answers, kept) = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let plain = cx
                .new_host_function(realm_ref, "f", 0, answers_null, false, None)
                .unwrap()
                .unwrap();
            let dda = cx
                .new_html_dda_function(realm_ref, "f", 0, answers_null, None)
                .unwrap()
                .unwrap();
            let with_data = cx
                .new_html_dda_function(realm_ref, "f", 0, answers_null, Some(Box::new(Text)))
                .unwrap()
                .unwrap();
            let plain_data = cx
                .new_host_function(realm_ref, "f", 0, answers_null, false, Some(Box::new(Text)))
                .unwrap()
                .unwrap();
            let mut answers = Vec::new();
            for object in [plain, dda, with_data, plain_data] {
                answers.push(format!(
                    "{:?} {:?} {:?} {:?}",
                    cx.brand(object).unwrap(),
                    cx.host_data::<Text>(object, Brand(0)).unwrap().is_some(),
                    cx.host_data::<Text>(object, NODE).unwrap().is_some(),
                    cx.host_data::<Node>(object, Brand(0)).unwrap().is_some(),
                ));
            }
            let kept: Vec<Root> = [plain, dda, with_data, plain_data]
                .iter()
                .map(|o| cx.root(Value::Object(*o)).unwrap())
                .collect();
            (answers, kept)
        })
        .unwrap();
    assert_eq!(answers[0], answers[1], "no data: {answers:?}");
    assert_eq!(answers[2], answers[3], "with data: {answers:?}");
    drop(kept);
}

/// A stale handle to a collected function with the slot: an error, not a fault, and not the
/// answer of a function that lives.
#[test]
fn stale_handle_to_a_collected_html_dda_function() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    collect(&mut agent);
    let stale = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            cx.new_html_dda_function(realm_ref, "f", 0, answers_null, Some(Box::new(Text)))
                .unwrap()
                .unwrap()
        })
        .unwrap();
    collect(&mut agent);
    collect(&mut agent);
    let answer = agent.with_cx(&realm, |cx| cx.brand(stale)).unwrap();
    assert!(answer.is_err(), "{answer:?}");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The slot is on the function: a function of realm one in the global of realm two is
/// `"undefined"` to `typeof` there and a function of realm two in realm one is too, and each
/// keeps its own realm's prototype.
#[test]
fn slot_is_on_the_function_not_the_realm() {
    let mut agent = support::host::agent().unwrap();
    let one = support::host::realm(&mut agent);
    let two = support::host::realm(&mut agent);
    define_html_dda(&mut agent, &one, "dda1", 0, None);
    define_html_dda(&mut agent, &two, "dda2", 0, None);
    let g1 = support::host::global(&mut agent, &one);
    let g2 = support::host::global(&mut agent, &two);
    let fetch = |agent: &mut Agent<TestHost>, realm: &Realm, global: &Root, name: &str| {
        agent
            .with_cx(realm, |cx| {
                let global = support::host::object(cx, global);
                let key = support::host::key(cx, name);
                let value = cx.get_property(global, key).unwrap().unwrap();
                cx.root(value).unwrap()
            })
            .unwrap()
    };
    let r1 = fetch(&mut agent, &one, &g1, "dda1");
    let r2 = fetch(&mut agent, &two, &g2, "dda2");
    agent
        .with_cx(&two, |cx| {
            let global = support::host::object(cx, &g2);
            let value = cx.get(&r1).unwrap();
            bind(cx, global, "other", value);
        })
        .unwrap();
    agent
        .with_cx(&one, |cx| {
            let global = support::host::object(cx, &g1);
            let value = cx.get(&r2).unwrap();
            bind(cx, global, "other", value);
        })
        .unwrap();
    for (realm, own) in [(&one, "dda1"), (&two, "dda2")] {
        let script = format!(
            "[typeof other, !other, other == null, other !== undefined, typeof {own}, {own}() === null, \
             Object.getPrototypeOf(other) === Function.prototype].join()"
        );
        assert_eq!(
            eval_text(&mut agent, realm, &script),
            Shown::Normal("\"undefined,true,true,true,undefined,true,false\"".to_string()),
            "{own}"
        );
    }
    drop((r1, r2));
}

/// Every kind of object: none is `"undefined"` to `typeof`, false to ToBoolean or loosely equal
/// to `null`, and none faults the agent; a revoked proxy too.
#[test]
fn every_kind_of_object_is_unaffected() {
    let (mut agent, realm) = dda_world();
    let script = "var makers = [function () { return {}; }, function () { return []; }, function () { return function () {}; }, \
        function () { return class {}; }, function () { return () => 1; }, function () { return async function () {}; }, \
        function () { return function* () {}; }, function () { return async function* () {}; }, function () { return new Map(); }, \
        function () { return new Set(); }, function () { return new WeakMap(); }, function () { return new WeakSet(); }, \
        function () { return new Date(0); }, function () { return /x/; }, function () { return new Error('e'); }, \
        function () { return Promise.resolve(); }, function () { return new Proxy({}, {}); }, \
        function () { return new Proxy(function () {}, {}); }, function () { return Symbol; }, function () { return new Number(1); }, \
        function () { return new String('a'); }, function () { return new Boolean(false); }, function () { return Object(1n); }, \
        function () { return Object(Symbol()); }, function () { return new ArrayBuffer(1); }, function () { return new Uint8Array(1); }, \
        function () { return new DataView(new ArrayBuffer(1)); }, function () { return JSON; }, function () { return Math; }, \
        function () { return Reflect; }, function () { return globalThis; }, function () { return (function () { return arguments; })(); }, \
        function () { return (function* () {})(); }, function () { return [][Symbol.iterator](); }, function () { return new Map().entries(); }, \
        function () { return 'a'[Symbol.iterator](); }, function () { return new WeakRef({}); }, function () { return Array.prototype.map; }, \
        function () { return (function () {}).bind(); }, function () { return Object.create(null); }, function () { return Atomics; }, \
        function () { return Intl; }, function () { return new SharedArrayBuffer(1); }, function () { return new FinalizationRegistry(function () {}); }, \
        function () { return new AggregateError([]); }, function () { return Iterator.prototype; }, function () { return $262; }]; \
        var bad = []; var n = 0; \
        for (var i = 0; i < makers.length; i++) { var v; try { v = makers[i](); } catch (e) { continue; } n++; \
        if (typeof v === 'undefined' || !v || v == null || !(v == v) || (v != v) || (v === undefined) || (v === null)) { bad.push(i); } } \
        var r = Proxy.revocable({}, {}); r.revoke(); var rf = Proxy.revocable(function () {}, {}); rf.revoke(); \
        bad.join() + '|' + (n > 20) + '|' + [typeof r.proxy, !!r.proxy, r.proxy == null, typeof rf.proxy, !!rf.proxy, rf.proxy == null].join()";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        Shown::Normal("\"|true|object,true,false,function,true,false\"".to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The steps of a host function that answers its `this`.
fn answers_this(_cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    Ok(call.this)
}

/// `?.` and `??` test `undefined` and `null` strictly (`JumpIfNullish`), so a function with the
/// slot is not short-circuited: `dda?.()` calls it, `o.dda?.()` calls it with `o` as its `this`,
/// and `(a?.b)?.()` calls it whether the function is `a` or `b`; `undefined` and `null` still
/// short-circuit each form.
#[test]
fn an_optional_call_of_a_function_with_the_slot_calls_it() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    define_html_dda(&mut agent, &realm, "dda", 0, None);
    let global_root = support::host::global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let function = cx
                .new_html_dda_function(realm_ref, "ddaThis", 0, answers_this, None)
                .unwrap()
                .unwrap();
            let global = support::host::object(cx, &global_root);
            bind(cx, global, "ddaThis", Value::Object(function));
        })
        .unwrap();
    all_true(
        &mut agent,
        &realm,
        &[
            "dda?.() === null",
            "dda?.(1) === null",
            "var o = { f: dda }; o.f?.() === null",
            "var p = { g: ddaThis }; p.g?.() === p",
            "var p = { g: ddaThis }; p?.g?.() === p",
            "var q = { f: dda }; (q?.f)?.() === null",
            "dda.b = function () { return 1; }; (dda?.b)?.() === 1",
            "dda?.['name'] === 'dda'",
            "(delete dda?.zz) === true",
            "var u; u?.() === undefined",
            "var n = null; n?.() === undefined",
            "var r = {}; r.f?.() === undefined",
            "var s = { f: null }; s.f?.() === undefined && (s?.f)?.() === undefined",
        ],
    );
}

/// The steps of the loops of `??` and `?.` on the base before `JumpIfNullish` and the strict
/// test were added: `o ?? 0` 24 per turn, `o?.a?.b` 31, `o?.a?.b ?? 0` 35, each with a fixed
/// part of 32, 36 and 36 steps. A turn costs no more now, so a test that makes `??` or `?.`
/// dearer fails. The turns are 3,000, and 100 with a collection at every safe point.
#[test]
fn the_loops_of_nullish_and_optional_chains_cost_no_more_steps_than_on_the_base() {
    let turns: u64 = if cfg!(feature = "collect-every-safe-point") {
        100
    } else {
        3_000
    };
    let loops = [
        (
            "o ?? 0",
            "var o = 1, n = 0; for (var i = 0; i < TURNS; i++) n += o ?? 0; n",
            24 * turns + 32,
        ),
        (
            "o?.a?.b",
            "var o = {a: {b: 1}}, n = 0; for (var i = 0; i < TURNS; i++) n += o?.a?.b; n",
            31 * turns + 36,
        ),
        (
            "o?.a?.b ?? 0",
            "var o = {a: {b: 1}}, n = 0; for (var i = 0; i < TURNS; i++) n += o?.a?.b ?? 0; n",
            35 * turns + 36,
        ),
    ];
    for (name, script, base) in loops {
        let script = script.replace("TURNS", &turns.to_string());
        let mut limits = support::host::limits();
        limits.steps_per_entry = 1 << 26;
        let mut agent = support::host::agent_with(limits).unwrap();
        let realm = support::host::realm(&mut agent);
        let outcome = support::script::eval(&mut agent, &realm, &script);
        assert!(matches!(outcome, Outcome::Normal(_)), "{name}");
        let steps = agent.last_entry_steps().unwrap();
        println!("nullish loop {name}: {steps} steps, the base {base}");
        assert!(
            steps <= base,
            "{name}: {steps} steps over the base's {base}"
        );
    }
}
