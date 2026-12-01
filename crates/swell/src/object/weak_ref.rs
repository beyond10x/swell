//! WeakRef instances (ECMA-262 26.1.4, `#sec-properties-of-weak-ref-instances`) and the agent's
//! [[KeptAlive]] list (9.10 and 9.11, `#sec-clear-kept-objects`, `#sec-addtokeptobjects`),
//! written by `story:weak-ref-and-kept-objects`.
//!
//! A WeakRef is the kind [`WeakRefData`], whose one slot [[WeakRefTarget]] is the handle of an
//! object or of a Symbol that CanBeHeldWeakly (`#sec-canbeheldweakly`), or empty. The kind lies
//! in a box, charged to the memory budget with the object before either exists (the slot's owned
//! bytes, which the sweep that frees the object credits), as the kind of a WeakMap does
//! (`object/weak_collection.rs`).
//!
//! The collector holds the target weakly (`heap/collect.rs`, `#sec-weakref-processing-model`):
//! [`WeakRefData::trace`] reports nothing; after marking, before the sweep,
//! [`WeakRefData::clear_unmarked`] makes the slot empty when the target is not marked. The
//! collector reads marks only, so the pass agrees with the ephemeron fixpoint of the weak tables:
//! a target reachable only through the value of an entry whose key is not marked is cleared. A
//! WeakRef that is not marked is freed by the sweep with its record. A handle in the slot is
//! checked by its generation when it is read ([`Agent::weak_ref_deref`]): one that reaches no
//! record is a broken invariant, and the run ends in `Terminated(EngineFault)`, never in another
//! object.
//!
//! The [[KeptAlive]] list is [`KeptAlive`], a keyed set of the targets AddToKeptObjects was
//! called with, so that a target already in it is added no more (the specification's list may
//! hold a target twice, which nothing can tell apart). It is a root site of the collector
//! ([`trace_roots`]): every target in it is marked. Its table is charged by its room before it
//! grows, into a [`Charge`] that ClearKeptObjects drops with the table, so the bytes are
//! credited at once; a growth the budget refuses ends the run in `Terminated(MemoryBudget)`. A
//! step is spent for each call of AddToKeptObjects.

use alloc::boxed::Box;

use crate::heap::accounting::Charge;
use crate::heap::arena::Handle;
use crate::heap::collect::Mark;
use crate::heap::map::KeyedMap;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::object::weak_collection::WeakKey;
use crate::object::{ObjectKind, ObjectRecord};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, SymbolRef, Value};
use swell_num::siphash::SipBuildHasher;

/// The slots of a WeakRef: [[WeakRefTarget]].
pub(crate) struct WeakRefData {
    /// [[WeakRefTarget]]: `None` once the collector found the target unmarked.
    target: Option<WeakKey>,
    /// The planted fault of the tests: the collector leaves the target in place, the handle of a
    /// record the sweep freed.
    #[cfg(test)]
    keeps_stale_target: bool,
}

impl WeakRefData {
    /// A WeakRef whose target is `target`.
    pub(crate) fn new(target: WeakKey) -> WeakRefData {
        WeakRefData {
            target: Some(target),
            #[cfg(test)]
            keeps_stale_target: false,
        }
    }

    /// The bytes of the box of the kind, charged with the object.
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<WeakRefData>()).unwrap_or(u64::MAX)
    }

    /// Kind site of the collector: reports nothing, the target is weak. Allocates nothing.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("object/weak_ref.rs WeakRef::trace");
    }

    /// For the collector's pass after the mark phase: make [[WeakRefTarget]] empty when the
    /// target is not marked, an object by `objects` and a Symbol by `symbols`; answers the bytes
    /// given back for the collector to credit: 0, since the box stays charged until the object
    /// is freed. Allocates nothing.
    pub(crate) fn clear_unmarked(
        &mut self,
        objects: &dyn Fn(Handle) -> bool,
        symbols: &dyn Fn(Handle) -> bool,
    ) -> u64 {
        #[cfg(test)]
        if self.keeps_stale_target {
            return 0;
        }
        let marked = match self.target {
            Some(WeakKey::Object(handle)) => objects(handle),
            Some(WeakKey::Symbol(handle)) => symbols(handle),
            None => return 0,
        };
        if !marked {
            self.target = None;
        }
        0
    }
}

/// The agent's [[KeptAlive]] list: the targets AddToKeptObjects added since ClearKeptObjects,
/// each once, and the bytes charged for the room of its table.
pub(crate) struct KeptAlive {
    /// Each target, under itself: the map's values are what the root site reports.
    set: KeyedMap<WeakKey, WeakKey>,
    /// The bytes charged for the room of the table; dropped with the list.
    charge: Charge,
}

impl KeptAlive {
    /// An empty list whose table hashes with `hasher`, the heap's, and holds no room.
    pub(crate) fn new(hasher: SipBuildHasher) -> KeptAlive {
        KeptAlive {
            set: KeyedMap::with_hasher(hasher),
            charge: Charge::default(),
        }
    }

    /// The targets in the list, for the tests.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.set.len()
    }

    /// Add `target` with no charge, for the tests of the collector.
    #[cfg(test)]
    pub(crate) fn insert_for_test(&mut self, target: WeakKey) {
        assert!(self.set.insert(target, target).is_ok());
    }
}

/// Root site of the collector: every target in the agent's [[KeptAlive]] list. Allocates
/// nothing.
pub(crate) fn trace_roots<H: Host>(agent: &Agent<H>, mark: &mut Mark) {
    mark.count("object/weak_ref.rs trace_roots");
    for target in agent.kept_alive.set.values() {
        mark.push(target.item());
    }
}

impl<H: Host> Agent<H> {
    /// OrdinaryCreateFromConstructor ( constructor, "%WeakRef.prototype%", « [[WeakRefTarget]]
    /// » ) with the slot set to `target` (`#sec-weak-ref-constructor`, steps 3 and 5): the box
    /// of the kind is charged with the object before either exists; over the budget the run
    /// ends in `Terminated(MemoryBudget)`. The caller does step 4, AddToKeptObjects.
    pub(crate) fn create_weak_ref(
        &mut self,
        constructor: ObjectRef,
        target: WeakKey,
    ) -> Completion<ObjectRef> {
        let prototype =
            self.get_prototype_from_constructor(constructor, Intrinsic::WeakRefPrototype)?;
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::WeakRef(Box::new(WeakRefData::new(target))),
        );
        match self.heap.new_object(record, WeakRefData::box_bytes()) {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// The WeakRef that `value` is, or the `TypeError` of RequireInternalSlot ( value,
    /// [[WeakRefTarget]] ) (`#sec-requireinternalslot`); `method` names the caller in the
    /// message.
    pub(crate) fn weak_ref_of(&mut self, value: Value, method: &str) -> Completion<ObjectRef> {
        if let Value::Object(object) = value
            && matches!(&self.engine_object(object)?.kind, ObjectKind::WeakRef(_))
        {
            return Ok(object);
        }
        let message = alloc::format!("{method} requires that 'this' be a WeakRef");
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// WeakRefDeref ( weakRef ) (`#sec-weakrefderef`) of a WeakRef the caller checked: when
    /// [[WeakRefTarget]] is not empty, AddToKeptObjects of the target and the target, else
    /// `undefined`. A target whose handle reaches no record is a broken invariant: the run ends
    /// in `Terminated(EngineFault)`.
    pub(crate) fn weak_ref_deref(&mut self, weak_ref: ObjectRef) -> Completion<Value> {
        let target = match &self.engine_object(weak_ref)?.kind {
            ObjectKind::WeakRef(data) => Some(data.target),
            _ => None,
        };
        let Some(target) = target else {
            return Err(self.fault());
        };
        let Some(target) = target else {
            return Ok(Value::Undefined);
        };
        let value = match target {
            WeakKey::Object(handle) if self.heap.objects.get(handle).is_ok() => {
                Value::Object(ObjectRef { handle })
            }
            WeakKey::Symbol(handle) if self.heap.symbols.get(handle).is_ok() => {
                Value::Symbol(SymbolRef { handle })
            }
            WeakKey::Object(_) | WeakKey::Symbol(_) => return Err(self.fault()),
        };
        self.add_to_kept_objects(target)?;
        Ok(value)
    }

    /// AddToKeptObjects ( value ) (`#sec-addtokeptobjects`): one step; the target appended to
    /// the agent's [[KeptAlive]] list unless it is in it. A growth of the table is charged
    /// before it is made, by the bytes of the room [`KeyedMap::growth_for`] answers; over the
    /// budget the run ends in `Terminated(MemoryBudget)` and nothing is added.
    pub(crate) fn add_to_kept_objects(&mut self, target: WeakKey) -> Completion<()> {
        self.charge_steps(1)?;
        if self.kept_alive.set.get(&target).is_some() {
            return Ok(());
        }
        let room = match self.kept_alive.set.growth_for(1) {
            Ok(Some(room)) => KeyedMap::<WeakKey, WeakKey>::table_bytes_for(room),
            Ok(None) => 0,
            Err(_) => u64::MAX,
        };
        let more = room.saturating_sub(self.kept_alive.charge.bytes());
        if more > 0
            && self
                .kept_alive
                .charge
                .grow(&mut self.heap.accounting, more)
                .is_err()
        {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        if self.kept_alive.set.insert(target, target).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        // The table the map made holds what its layout says, which the charge covered; a map
        // that took more is charged for the rest.
        let held = self.kept_alive.set.table_bytes();
        let rest = held.saturating_sub(self.kept_alive.charge.bytes());
        if rest > 0
            && self
                .kept_alive
                .charge
                .grow(&mut self.heap.accounting, rest)
                .is_err()
        {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        Ok(())
    }

    /// ClearKeptObjects ( ) (`#sec-clear-kept-objects`): the agent's [[KeptAlive]] list is a new
    /// empty list; the table and its charge are dropped, so the bytes are credited at once.
    pub(crate) fn clear_kept_objects(&mut self) {
        if self.kept_alive.set.len() == 0 && self.kept_alive.charge.bytes() == 0 {
            return;
        }
        self.kept_alive = KeptAlive::new(self.heap.hasher);
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;
    use core::cell::RefCell;

    use crate::host::hooks::test_host::{self, NoHooks};
    use crate::host::outcome::{Abrupt, Completion};
    use crate::host::{Cx, HostCall, HostFn};
    use crate::object::ObjectKind;
    use crate::value::{ObjectRef, PropertyKey, Realm, Value};
    use crate::{Agent, Outcome, Parsed, Root, Source, Termination};

    /// Plant the fault "keep a target the sweep freed" in the WeakRef `weak_ref`.
    fn plant_keeps_stale_target(agent: &mut Agent<NoHooks>, weak_ref: ObjectRef) {
        match &mut agent.heap.objects.get_mut(weak_ref.handle).unwrap().kind {
            ObjectKind::WeakRef(data) => data.keeps_stale_target = true,
            _ => panic!("{weak_ref:?} is no WeakRef"),
        }
    }

    /// The outcome of the script `source` in `realm`.
    fn evaluate(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) -> Outcome<Root> {
        let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        agent.evaluate_script(&script).unwrap()
    }

    /// One request for a collection makes one collection: the safe point that serves it clears
    /// the flag, so the later safe points of the same entry (one at every instruction of the
    /// loop) collect nothing. Counted with the counting build's `Heap::collections`; with a
    /// collection at every safe point the count is the number of safe points, so it is not
    /// asked there.
    #[cfg(not(feature = "collect-every-safe-point"))]
    #[test]
    fn one_request_for_a_collection_makes_one_collection() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(&mut agent, &realm, "var s = 0; 0");
        agent.heap.collections = 0;
        // The state `Cx::request_collection` makes: both flags.
        agent.collect_requested = true;
        agent.collect_pending = true;
        let done = evaluate(
            &mut agent,
            &realm,
            "for (var i = 0; i < 50; i++) { s += i; } s",
        );
        assert!(matches!(done, Outcome::Normal(_)));
        assert!(!agent.collect_requested, "the request was served");
        assert!(!agent.collect_pending, "and it left no flag behind");
        assert_eq!(agent.heap.collections, 1, "one request, many safe points");
    }

    std::thread_local! {
        /// The readings of `Heap::collections` that `probe` took, in order.
        static READINGS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }

    /// The host function `request`: asks for a collection (`Cx::request_collection`), as
    /// `$262.gc` does.
    fn request(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        cx.request_collection();
        Ok(Value::Undefined)
    }

    /// The host function `probe`: reads the count of collections so far.
    fn probe(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        let reading = cx.agent.heap.collections;
        READINGS.with(|readings| readings.borrow_mut().push(reading));
        Ok(Value::Undefined)
    }

    /// The global `name`, the host function `steps`.
    fn define(agent: &mut Agent<NoHooks>, realm: &Realm, name: &str, steps: HostFn<NoHooks>) {
        let global = agent.global_object(realm).unwrap();
        agent
            .with_cx(realm, |cx| {
                let realm_ref = cx.realm_ref(realm).unwrap();
                let function = cx
                    .new_host_function(realm_ref, name, 0, steps, false, None)
                    .unwrap()
                    .unwrap();
                let Value::Object(global) = cx.get(&global).unwrap() else {
                    panic!("the global object is no object");
                };
                let key = PropertyKey::String(cx.new_string(name).unwrap());
                let set = cx.set(global, key, Value::Object(function), true).unwrap();
                assert_eq!(set, Ok(true), "{name}");
            })
            .unwrap();
    }

    /// An agent whose realm has `request` and `probe`, warmed up and collected, with the count of
    /// collections at 0 and the flags clear.
    fn world() -> (Agent<NoHooks>, Realm) {
        let (mut agent, realm) = test_host::agent_with_realm();
        define(&mut agent, &realm, "request", request);
        define(&mut agent, &realm, "probe", probe);
        evaluate(&mut agent, &realm, "0");
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        agent.heap.collections = 0;
        READINGS.with(|readings| readings.borrow_mut().clear());
        assert!(!agent.collect_pending && !agent.collect_requested);
        (agent, realm)
    }

    /// A request made inside a host function is served at the next safe point of the running
    /// entry, and at that one only: the reading after the request is one above the one before,
    /// and the reading after the next safe point is the same. Both flags are clear at the end,
    /// in every build; the counts are asked of the default build alone (with a collection at
    /// every safe point the count is the number of safe points).
    #[test]
    fn a_requested_collection_runs_at_the_next_safe_point_once() {
        let (mut agent, realm) = world();
        let done = evaluate(
            &mut agent,
            &realm,
            "probe(); request(); probe(); var x = 1; x += 1; probe(); 0",
        );
        assert!(matches!(done, Outcome::Normal(_)));
        let readings = READINGS.with(|readings| readings.borrow().clone());
        assert_eq!(readings.len(), 3);
        if !cfg!(feature = "collect-every-safe-point") {
            assert_eq!(readings[1], readings[0] + 1, "the next safe point took it");
            assert_eq!(readings[2], readings[1], "no second collection for it");
            assert_eq!(agent.heap.collections, readings[2], "nor at the end");
        }
        assert!(!agent.collect_pending && !agent.collect_requested);
    }

    /// A request made where no safe point follows in the entry (a `with_cx` closure that only
    /// asks) is served when the entry ends, and the first safe point of the next entry collects
    /// nothing for it.
    #[test]
    fn a_request_no_safe_point_took_is_served_at_the_end_of_the_entry_once() {
        let (mut agent, realm) = world();
        agent.with_cx(&realm, |cx| cx.request_collection()).unwrap();
        assert!(!agent.collect_pending && !agent.collect_requested);
        let served = agent.heap.collections;
        if !cfg!(feature = "collect-every-safe-point") {
            assert_eq!(served, 1, "the end of the entry served it");
        } else {
            assert!(served >= 1, "the end of the entry served it");
        }
        let done = evaluate(&mut agent, &realm, "0");
        assert!(matches!(done, Outcome::Normal(_)));
        if !cfg!(feature = "collect-every-safe-point") {
            assert_eq!(agent.heap.collections, served, "nothing left for the next");
        }
        assert!(!agent.collect_pending && !agent.collect_requested);
    }

    /// The trigger `collect_pending` had before the request: a run that ended in
    /// `Terminated(MemoryBudget)` makes the next safe point collect, with no byte threshold
    /// passed and no request made.
    #[test]
    fn a_run_that_ended_on_the_memory_budget_still_collects_at_the_next_safe_point() {
        let (mut agent, realm) = world();
        agent
            .with_cx(&realm, |cx| {
                let ended = cx.agent.terminate(Termination::MemoryBudget);
                assert_eq!(ended, Abrupt::Terminated(Termination::MemoryBudget));
            })
            .unwrap();
        assert!(!agent.heap.collection_due(), "no threshold passed");
        assert!(!agent.collect_requested, "no request made");
        if !cfg!(feature = "collect-every-safe-point") {
            assert_eq!(agent.heap.collections, 0, "the end of the entry took none");
        }
        let done = evaluate(&mut agent, &realm, "0");
        assert!(matches!(done, Outcome::Normal(_)));
        assert!(agent.heap.collections >= 1, "the next safe point collected");
        if !cfg!(feature = "collect-every-safe-point") {
            assert_eq!(agent.heap.collections, 1, "one collection");
        }
        assert!(!agent.collect_pending && !agent.collect_requested);
    }

    /// The test of the handle check: a WeakRef whose target nothing else reaches, with the
    /// planted fault that the collector leaves the target in place, holds the handle of a
    /// record the sweep freed; `deref()` of it answers `Terminated(EngineFault)`, never another
    /// object and never a panic. The same WeakRef without the fault answers `undefined`.
    #[test]
    fn a_planted_stale_target_ends_the_run_in_an_engine_fault() {
        for planted in [false, true] {
            let (mut agent, realm) = test_host::agent_with_realm();
            let Outcome::Normal(root) =
                evaluate(&mut agent, &realm, "var wr = new WeakRef({}); wr")
            else {
                panic!("the script did not complete");
            };
            assert!(matches!(
                agent.perform_microtask_checkpoint(),
                Ok(Outcome::Normal(_))
            ));
            assert_eq!(agent.kept_alive.len(), 0, "the checkpoint emptied the list");
            let Value::Object(weak_ref) = agent.heap.roots.get(&root).unwrap() else {
                panic!("the script answered no object");
            };
            if planted {
                plant_keeps_stale_target(&mut agent, weak_ref);
            }
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            let derefed = evaluate(&mut agent, &realm, "wr.deref()");
            if planted {
                assert!(matches!(
                    derefed,
                    Outcome::Terminated(Termination::EngineFault)
                ));
            } else {
                let Outcome::Normal(answer) = derefed else {
                    panic!("deref() did not complete");
                };
                assert_eq!(agent.heap.roots.get(&answer).unwrap(), Value::Undefined);
            }
        }
    }
}
