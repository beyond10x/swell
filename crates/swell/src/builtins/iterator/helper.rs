//! The Iterator Helper object (ECMA-262 27.1.2, `#sec-iterator-helper-objects`) and
//! `%IteratorHelperPrototype%` (`#sec-%iteratorhelperprototype%-object`) with `next`
//! (`#sec-%iteratorhelperprototype%.next`), `return` (`#sec-%iteratorhelperprototype%.return`)
//! and `[%Symbol.toStringTag%]` (`#sec-%iteratorhelperprototype%-%symbol.tostringtag%`), written
//! by `story:iterator-constructor-helper-objects-and-from`.
//!
//! The pinned draft states a helper as a generator made by CreateIteratorFromClosure whose
//! closure is written in each method's clause; generators are frames (`object/generator.rs`),
//! and a helper is no frame. It is a state machine of its own, as the String Iterator is
//! (`builtins/iterator/mod.rs`): the object has the boxed kind `ObjectKind::IteratorHelper`
//! with [[GeneratorState]] ([`HelperState`]) and the state of its method group ([`HelperKind`]:
//! one variant per group, each with its type in the file of the group, `lazy.rs` for `map`,
//! `filter`, `take`, `drop` and `flatMap`, `statics.rs` for `Iterator.concat`, `Iterator.zip`
//! and the methods that make a helper of several iterators). `next` and `return` are written
//! once, here, over the per-kind functions of the seam: `step` (one resumption up to the next
//! `Yield`, or the end), `close` (IteratorClose of the underlying iterators with a normal
//! completion, in the order the clause of the method gives) and `trace` (the handles the state
//! holds).
//!
//! A helper that is `Executing` keeps its state in the object for the whole call: `ObjectKind::trace`
//! reaches it at every safe point, also one inside a callback `step` calls. A `step` reads what
//! it needs out of the state through a short borrow, calls, and writes the changed fields back
//! through another short borrow; it holds no borrow of the object across a call, and keeps a
//! value only its Rust frame holds with [`Agent::keep`]. A call into `next` or `return` of an
//! `Executing` helper throws the `TypeError` of GeneratorValidate (`#sec-generatorvalidate`).
//!
//! Bounds (`docs/design/engine.md`, decisions 3 and 4): every call of `next` or `return` is a
//! builtin call, its step; one more step is charged before each `step`; the box of the helper is
//! charged to the memory budget with the object ([`Agent::make_iterator_helper`]); a call of an
//! underlying iterator goes through the agent's call path. A termination out of `step` or
//! `close` completes the helper and passes up, and no `return` of an underlying iterator is
//! called (`docs/design/engine.md`, "A termination closes nothing", and item 4 of the list that
//! follows it).

use super::lazy::LazyState;
use super::statics::StaticsState;
use super::{IteratorBuiltin, lazy, statics};
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host, Termination};
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::object::{ObjectKind, ObjectRecord};
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, Value};
use alloc::boxed::Box;

/// [[GeneratorState]] of an Iterator Helper (`#sec-properties-of-generator-instances`): the
/// states a helper has. A helper starts `SuspendedStart`, is `Executing` while `step` or `close`
/// runs, and `SuspendedYield` after a `Yield`; once `Completed` it never leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelperState {
    SuspendedStart,
    SuspendedYield,
    Executing,
    Completed,
}

/// The state of the method group that made a helper: one variant per group, each with the type
/// its file defines.
pub(crate) enum HelperKind {
    /// `map`, `filter`, `take`, `drop` and `flatMap` (`builtins/iterator/lazy.rs`).
    Lazy(LazyState),
    /// `Iterator.concat`, `Iterator.zip` and the other helpers of several iterators
    /// (`builtins/iterator/statics.rs`).
    Statics(StaticsState),
    /// A helper of the lib tests of this file, whose `step` and `close` are counters.
    #[cfg(test)]
    Probe(probe::Probe),
}

impl From<LazyState> for HelperKind {
    fn from(state: LazyState) -> HelperKind {
        HelperKind::Lazy(state)
    }
}

impl From<StaticsState> for HelperKind {
    fn from(state: StaticsState) -> HelperKind {
        HelperKind::Statics(state)
    }
}

/// What one `step` of a helper answers: the value of a `Yield`, or the end of the closure.
pub(crate) enum StepOutcome {
    /// The closure yields this value (`GeneratorYield`); `next` answers it with done false.
    Yield(Value),
    /// The closure returns: the helper is completed and `next` answers done.
    Done,
}

impl From<Option<Value>> for StepOutcome {
    /// What IteratorStepValue answers (`None` for done) as the outcome of a step that yields
    /// each value of an iterator as it is.
    fn from(value: Option<Value>) -> StepOutcome {
        match value {
            Some(value) => StepOutcome::Yield(value),
            None => StepOutcome::Done,
        }
    }
}

/// The slots of an Iterator Helper object (`#sec-iterator-helper-objects`): [[GeneratorState]]
/// and the state of the closure, [[UnderlyingIterators]] among it, in a box charged with the
/// object.
pub(crate) struct IteratorHelper {
    pub(crate) state: HelperState,
    pub(crate) kind: HelperKind,
}

impl IteratorHelper {
    /// Kind site of the collector: every handle the state of the group holds.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("builtins/iterator/helper.rs IteratorHelper::trace");
        match &self.kind {
            HelperKind::Lazy(state) => lazy::trace(state, mark),
            HelperKind::Statics(state) => statics::trace(state, mark),
            #[cfg(test)]
            HelperKind::Probe(probe) => probe.trace(mark),
        }
    }
}

/// The bytes the box of an Iterator Helper is charged.
fn helper_box_bytes() -> u64 {
    u64::try_from(size_of::<IteratorHelper>()).unwrap_or(u64::MAX)
}

/// Which group's functions a helper calls.
#[derive(Clone, Copy)]
enum Group {
    Lazy,
    Statics,
    #[cfg(test)]
    Probe,
}

impl<H: Host> Agent<H> {
    /// `%IteratorHelperPrototype%` (`#sec-%iteratorhelperprototype%-object`): an ordinary object
    /// whose [[Prototype]] is `%Iterator.prototype%`, with `next` and `return` of "length" 0
    /// (clause 18: { [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }) and
    /// `[%Symbol.toStringTag%]` "Iterator Helper" ({ [[Writable]]: false, [[Enumerable]]:
    /// false, [[Configurable]]: true }).
    pub(crate) fn create_iterator_helper_prototype(
        &mut self,
        making: Making,
        iterator_prototype: ObjectRef,
    ) -> Completion<ObjectRef> {
        let prototype =
            self.ordinary_object_create(Some(iterator_prototype), OrdinaryData::Plain)?;
        for (name, id) in [
            ("next", IteratorBuiltin::HelperNext),
            ("return", IteratorBuiltin::HelperReturn),
        ] {
            self.define_builtin_method(making, prototype, name, 0, BuiltinId::Iterator(id))?;
        }
        self.define_to_string_tag(making, prototype, "Iterator Helper")?;
        Ok(prototype)
    }

    /// The one constructor of the Iterator Helper object: an object of
    /// `%IteratorHelperPrototype%` of the current realm with [[GeneratorState]] `SuspendedStart`
    /// and the state `kind`, its box charged to the memory budget with the object; over the
    /// budget the run ends in `Terminated(MemoryBudget)`. Every method that makes a helper calls
    /// it and nothing else makes one. The caller holds the handles `kind` names until the new
    /// object holds them: no safe point is passed here.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the first method that makes a helper: story:iterator-lazy-helpers"
        )
    )]
    pub(crate) fn make_iterator_helper(&mut self, kind: HelperKind) -> Completion<ObjectRef> {
        let prototype = self.current_intrinsic(Intrinsic::IteratorHelperPrototype)?;
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::IteratorHelper(Box::new(IteratorHelper {
                state: HelperState::SuspendedStart,
                kind,
            })),
        );
        match self.heap.new_object(record, helper_box_bytes()) {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// `%IteratorHelperPrototype%.next ( )` (`#sec-%iteratorhelperprototype%.next`): 1. Return ?
    /// GeneratorResume(this value, undefined, "Iterator Helper").
    pub(crate) fn iterator_helper_next(&mut self, this: Value) -> Completion<Value> {
        // GeneratorResume 1. Let state be ? GeneratorValidate(generator, brand): a this value
        // that is no Iterator Helper, or one that is executing, throws a TypeError.
        let (helper, state) = self.helper_of(this, "%IteratorHelperPrototype%.next")?;
        match state {
            HelperState::Executing => return Err(self.helper_running_error()),
            // GeneratorResume 2. If state is completed, return CreateIteratorResultObject(
            // undefined, true).
            HelperState::Completed => return self.helper_done_result(),
            HelperState::SuspendedStart | HelperState::SuspendedYield => {}
        }
        // The generator is executing from here on; a step is charged before each `step`.
        self.set_helper_state(helper, HelperState::Executing)?;
        let outcome = self.charge_steps(1).and_then(|()| self.helper_step(helper));
        match outcome {
            // The closure yields: the helper is suspended at the yield, and `next` answers the
            // value with done false.
            Ok(StepOutcome::Yield(value)) => {
                let mark = self.keep(value);
                let answered = self
                    .set_helper_state(helper, HelperState::SuspendedYield)
                    .and_then(|()| self.create_iter_result_object(value, false));
                self.release(mark);
                Ok(Value::Object(answered?))
            }
            // The closure returns: the generator completes, and `next` answers done.
            Ok(StepOutcome::Done) => {
                self.set_helper_state(helper, HelperState::Completed)?;
                self.helper_done_result()
            }
            // An abrupt completion, a termination too, completes the generator before it
            // propagates; nothing else is called.
            Err(abrupt) => {
                self.set_helper_state(helper, HelperState::Completed)?;
                Err(abrupt)
            }
        }
    }

    /// `%IteratorHelperPrototype%.return ( )` (`#sec-%iteratorhelperprototype%.return`).
    pub(crate) fn iterator_helper_return(&mut self, this: Value) -> Completion<Value> {
        // 1. Let obj be this value. 2. Perform ? RequireInternalSlot(obj,
        // [[UnderlyingIterators]]).
        let (helper, state) = self.helper_of(this, "%IteratorHelperPrototype%.return")?;
        match state {
            // GeneratorResumeAbrupt, GeneratorValidate: an executing generator throws a
            // TypeError.
            HelperState::Executing => Err(self.helper_running_error()),
            // GeneratorResumeAbrupt 3: a completed generator answers
            // CreateIteratorResultObject(undefined, true) for a return completion.
            HelperState::Completed => self.helper_done_result(),
            // 4. If obj.[[GeneratorState]] is suspended-start, then a. Set it to completed. b.
            // Perform ? IteratorCloseAll(obj.[[UnderlyingIterators]], NormalCompletion(unused)).
            // c. Return CreateIteratorResultObject(undefined, true).
            HelperState::SuspendedStart => {
                self.set_helper_state(helper, HelperState::Completed)?;
                self.helper_close(helper)?;
                self.helper_done_result()
            }
            // 5. and 6. GeneratorResumeAbrupt of the return completion resumes the closure at
            // its yield, which closes the underlying iterators; the generator is executing
            // while it does and completes whatever the closing answers.
            HelperState::SuspendedYield => {
                self.set_helper_state(helper, HelperState::Executing)?;
                let closed = self.helper_close(helper);
                self.set_helper_state(helper, HelperState::Completed)?;
                closed?;
                self.helper_done_result()
            }
        }
    }

    /// The Iterator Helper `this` is and its [[GeneratorState]], or the `TypeError` of
    /// RequireInternalSlot and GeneratorValidate (`#sec-requireinternalslot`,
    /// `#sec-generatorvalidate`) naming `method`.
    fn helper_of(&mut self, this: Value, method: &str) -> Completion<(ObjectRef, HelperState)> {
        if let Value::Object(object) = this
            && let ObjectKind::IteratorHelper(helper) = &self.engine_object(object)?.kind
        {
            return Ok((object, helper.state));
        }
        let message = alloc::format!("{method} requires that 'this' be an Iterator Helper");
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// The `TypeError` of GeneratorValidate for a generator that is executing.
    fn helper_running_error(&mut self) -> Abrupt {
        self.throw_error(
            ErrorKind::TypeError,
            "the Iterator Helper is already running",
        )
    }

    /// CreateIteratorResultObject(undefined, true).
    fn helper_done_result(&mut self) -> Completion<Value> {
        Ok(Value::Object(
            self.create_iter_result_object(Value::Undefined, true)?,
        ))
    }

    /// Set [[GeneratorState]] of `helper`; an object that is no Iterator Helper here is a
    /// broken invariant.
    fn set_helper_state(&mut self, helper: ObjectRef, state: HelperState) -> Completion<()> {
        match &mut self.engine_object_mut(helper)?.kind {
            ObjectKind::IteratorHelper(slots) => {
                slots.state = state;
                Ok(())
            }
            _ => Err(self.fault()),
        }
    }

    /// The group of the state of `helper`.
    fn helper_group(&mut self, helper: ObjectRef) -> Completion<Group> {
        let group = match &self.engine_object(helper)?.kind {
            ObjectKind::IteratorHelper(slots) => Some(match slots.kind {
                HelperKind::Lazy(_) => Group::Lazy,
                HelperKind::Statics(_) => Group::Statics,
                #[cfg(test)]
                HelperKind::Probe(_) => Group::Probe,
            }),
            _ => None,
        };
        match group {
            Some(group) => Ok(group),
            None => Err(self.fault()),
        }
    }

    /// One resumption of the closure of `helper`, by its group.
    fn helper_step(&mut self, helper: ObjectRef) -> Completion<StepOutcome> {
        match self.helper_group(helper)? {
            Group::Lazy => lazy::step(self, helper),
            Group::Statics => statics::step(self, helper),
            #[cfg(test)]
            Group::Probe => probe::step(self, helper),
        }
    }

    /// IteratorClose of the underlying iterators of `helper` with a normal completion, by its
    /// group.
    fn helper_close(&mut self, helper: ObjectRef) -> Completion<()> {
        match self.helper_group(helper)? {
            Group::Lazy => lazy::close(self, helper),
            Group::Statics => statics::close(self, helper),
            #[cfg(test)]
            Group::Probe => probe::close(self, helper),
        }
    }
}

/// The kind `Probe` of the lib tests of this file: a helper whose `step` yields a counter or
/// does what its mode says, and whose `close` counts its calls. It stands for a method group
/// until the groups' own stories can make a helper from a script.
#[cfg(test)]
mod probe {
    use super::{HelperKind, StepOutcome};
    use crate::heap::collect::Mark;
    use crate::host::agent::Agent;
    use crate::host::outcome::{Abrupt, Completion};
    use crate::host::{ErrorKind, Host, Termination};
    use crate::object::ObjectKind;
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::{ObjectRef, Value};

    /// What the `step` of a probe does.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum ProbeMode {
        /// Yield the counter and add 1 to it.
        Count,
        /// Call `next` and `return` of its own helper, which is executing, and record whether
        /// each threw a TypeError; then yield 0.
        Reenter,
        /// End the run in `Terminated(StepBudget)`.
        Terminate,
        /// Read the counter and the object it holds, collect, read both again, and record
        /// whether they are unchanged; then yield the counter.
        Collect,
    }

    /// What a `step` recorded.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(super) struct Observed {
        pub(super) next_type_error: Option<bool>,
        pub(super) return_type_error: Option<bool>,
        pub(super) state_kept_by_a_collection: Option<bool>,
    }

    /// The state of a probe.
    pub(crate) struct Probe {
        pub(super) mode: ProbeMode,
        pub(super) counter: u32,
        pub(super) closes: u32,
        /// A value only this state holds, for `Collect`.
        pub(super) held: Value,
        pub(super) observed: Observed,
    }

    impl Probe {
        pub(super) fn new(mode: ProbeMode, held: Value) -> Probe {
            Probe {
                mode,
                counter: 0,
                closes: 0,
                held,
                observed: Observed::default(),
            }
        }

        pub(super) fn trace(&self, mark: &mut Mark) {
            mark.value(self.held);
        }
    }

    /// Run `change` on the probe of `helper`, through a short borrow.
    fn with<H: Host, T>(
        agent: &mut Agent<H>,
        helper: ObjectRef,
        change: impl FnOnce(&mut Probe) -> T,
    ) -> Completion<T> {
        match &mut agent.engine_object_mut(helper)?.kind {
            ObjectKind::IteratorHelper(slots) => match &mut slots.kind {
                HelperKind::Probe(probe) => Ok(change(probe)),
                _ => Err(agent.fault()),
            },
            _ => Err(agent.fault()),
        }
    }

    /// Whether a call of the method `name` of `helper` with `helper` as this value throws a
    /// TypeError.
    fn throws_a_type_error<H: Host>(
        agent: &mut Agent<H>,
        helper: ObjectRef,
        name: &str,
    ) -> Completion<bool> {
        let key = agent.name_key(name)?;
        let method = agent.get(helper, key)?;
        match agent.call_value(method, Value::Object(helper), &[]) {
            Err(Abrupt::Throw(Value::Object(error))) => {
                let type_error =
                    agent.current_intrinsic(Intrinsic::ErrorPrototype(ErrorKind::TypeError))?;
                Ok(agent.get_prototype_of(error)? == Some(type_error))
            }
            Err(other) => Err(other),
            Ok(_) => Ok(false),
        }
    }

    pub(super) fn step<H: Host>(
        agent: &mut Agent<H>,
        helper: ObjectRef,
    ) -> Completion<StepOutcome> {
        let (mode, counter, held) = with(agent, helper, |probe| {
            (probe.mode, probe.counter, probe.held)
        })?;
        match mode {
            ProbeMode::Count => {
                with(agent, helper, |probe| probe.counter += 1)?;
                Ok(StepOutcome::Yield(Value::Number(f64::from(counter))))
            }
            ProbeMode::Reenter => {
                let next = throws_a_type_error(agent, helper, "next")?;
                let returned = throws_a_type_error(agent, helper, "return")?;
                with(agent, helper, |probe| {
                    probe.observed.next_type_error = Some(next);
                    probe.observed.return_type_error = Some(returned);
                })?;
                Ok(StepOutcome::Yield(Value::Number(0.0)))
            }
            ProbeMode::Terminate => Err(agent.terminate(Termination::StepBudget)),
            ProbeMode::Collect => {
                let Value::Object(object) = held else {
                    return Err(agent.fault());
                };
                let key = agent.name_key("tag")?;
                let before = agent.get(object, key)?;
                if agent.collect().is_err() {
                    return Err(agent.fault());
                }
                let (counter_after, held_after) =
                    with(agent, helper, |probe| (probe.counter, probe.held))?;
                let after = agent.get(object, key)?;
                let kept = counter_after == counter
                    && held_after == held
                    && before == Value::Number(7.0)
                    && after == before;
                with(agent, helper, |probe| {
                    probe.observed.state_kept_by_a_collection = Some(kept);
                })?;
                Ok(StepOutcome::Yield(Value::Number(f64::from(counter))))
            }
        }
    }

    pub(super) fn close<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<()> {
        with(agent, helper, |probe| probe.closes += 1)
    }
}

#[cfg(test)]
mod tests {
    use super::HelperState;
    use super::probe::{Observed, Probe, ProbeMode};
    use super::{HelperKind, IteratorHelper};
    use crate::host::Termination;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
    use crate::host::outcome::{Abrupt, Completion};
    use crate::object::ObjectKind;
    use crate::object::ordinary::OrdinaryData;
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::{ObjectRef, Value};

    /// An Iterator Helper of the kind `Probe` in `mode` holding `held`, kept for the test: `held`
    /// is kept until the helper holds it, and the helper stays kept.
    fn made(agent: &mut Agent<NoHooks>, mode: ProbeMode, held: Value) -> ObjectRef {
        let mark = agent.keep(held);
        let made = agent.make_iterator_helper(HelperKind::Probe(Probe::new(mode, held)));
        agent.release(mark);
        let helper = made.unwrap();
        agent.keep(Value::Object(helper));
        helper
    }

    /// The state, the counter, the number of closes and what the probe observed.
    fn inspect(agent: &mut Agent<NoHooks>, helper: ObjectRef) -> (HelperState, u32, u32, Observed) {
        let record = agent.engine_object(helper).unwrap();
        let ObjectKind::IteratorHelper(slots) = &record.kind else {
            panic!("not an Iterator Helper");
        };
        let IteratorHelper {
            state,
            kind: HelperKind::Probe(probe),
        } = &**slots
        else {
            panic!("not a probe");
        };
        (*state, probe.counter, probe.closes, probe.observed)
    }

    /// A call of the method `name` of `helper` with `helper` as its this value.
    fn call(agent: &mut Agent<NoHooks>, helper: ObjectRef, name: &str) -> Completion<Value> {
        let key = agent.name_key(name).unwrap();
        let method = agent.get(helper, key).unwrap();
        agent.call_value(method, Value::Object(helper), &[])
    }

    /// The `value` and `done` of an iterator result `result`.
    fn read(agent: &mut Agent<NoHooks>, result: Value) -> (Value, Value) {
        let Value::Object(result) = result else {
            panic!("{result:?} is no iterator result");
        };
        let value_key = agent.name_key("value").unwrap();
        let done_key = agent.name_key("done").unwrap();
        (
            agent.get(result, value_key).unwrap(),
            agent.get(result, done_key).unwrap(),
        )
    }

    /// `%IteratorHelperPrototype%.return` (`#sec-%iteratorhelperprototype%.return`) of a helper
    /// in suspended-start sets it completed and closes its underlying iterators once, and
    /// answers `{ value: undefined, done: true }`; `next` of the completed helper answers done
    /// and runs no step, and a second `return` closes nothing. A helper suspended at a yield
    /// closes once on `return` too.
    #[test]
    fn a_helper_in_suspended_start_closes_on_return() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let done = (Value::Undefined, Value::Boolean(true));
        let helper = made(&mut agent, ProbeMode::Count, Value::Undefined);
        assert_eq!(inspect(&mut agent, helper).0, HelperState::SuspendedStart);
        let answer = call(&mut agent, helper, "return").unwrap();
        assert_eq!(read(&mut agent, answer), done);
        let (state, counter, closes, _) = inspect(&mut agent, helper);
        assert_eq!((state, counter, closes), (HelperState::Completed, 0, 1));
        let answer = call(&mut agent, helper, "next").unwrap();
        assert_eq!(read(&mut agent, answer), done);
        let answer = call(&mut agent, helper, "return").unwrap();
        assert_eq!(read(&mut agent, answer), done);
        let (state, counter, closes, _) = inspect(&mut agent, helper);
        assert_eq!((state, counter, closes), (HelperState::Completed, 0, 1));

        let second = made(&mut agent, ProbeMode::Count, Value::Undefined);
        let answer = call(&mut agent, second, "next").unwrap();
        assert_eq!(
            read(&mut agent, answer),
            (Value::Number(0.0), Value::Boolean(false))
        );
        assert_eq!(inspect(&mut agent, second).0, HelperState::SuspendedYield);
        let answer = call(&mut agent, second, "return").unwrap();
        assert_eq!(read(&mut agent, answer), done);
        let answer = call(&mut agent, second, "next").unwrap();
        assert_eq!(read(&mut agent, answer), done);
        let (state, counter, closes, _) = inspect(&mut agent, second);
        assert_eq!((state, counter, closes), (HelperState::Completed, 1, 1));
    }

    /// GeneratorValidate (`#sec-generatorvalidate`): while a `step` runs, a call of `next` or of
    /// `return` of the same helper throws a `TypeError`; the outer `next` still answers its
    /// value and leaves the helper suspended at the yield.
    #[test]
    fn a_call_into_an_executing_helper_throws_a_type_error() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let helper = made(&mut agent, ProbeMode::Reenter, Value::Undefined);
        let answer = call(&mut agent, helper, "next").unwrap();
        assert_eq!(
            read(&mut agent, answer),
            (Value::Number(0.0), Value::Boolean(false))
        );
        let (state, _, closes, observed) = inspect(&mut agent, helper);
        assert_eq!(state, HelperState::SuspendedYield);
        assert_eq!(closes, 0);
        assert_eq!(observed.next_type_error, Some(true));
        assert_eq!(observed.return_type_error, Some(true));
    }

    /// A termination out of `step` completes the helper and passes up as it is; no `close` runs
    /// and nothing else is called (`docs/design/engine.md`, "A termination closes nothing").
    #[test]
    fn a_termination_out_of_step_runs_no_close_and_completes_the_helper() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let helper = made(&mut agent, ProbeMode::Terminate, Value::Undefined);
        let answer = call(&mut agent, helper, "next");
        assert_eq!(answer, Err(Abrupt::Terminated(Termination::StepBudget)));
        let (state, counter, closes, _) = inspect(&mut agent, helper);
        assert_eq!((state, counter, closes), (HelperState::Completed, 0, 0));
    }

    /// Rooting while a helper is executing: a `step` that collects between two reads of its
    /// counter and of the object only its state holds reads both unchanged, so the collector
    /// traced the state of an executing helper.
    #[test]
    fn a_collection_inside_step_keeps_the_state_of_an_executing_helper() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let prototype = agent.current_intrinsic(Intrinsic::ObjectPrototype).unwrap();
        let held = agent
            .ordinary_object_create(Some(prototype), OrdinaryData::Plain)
            .unwrap();
        let mark = agent.keep(Value::Object(held));
        let key = agent.name_key("tag").unwrap();
        agent
            .create_data_property(held, key, Value::Number(7.0))
            .unwrap();
        agent.release(mark);
        let helper = made(&mut agent, ProbeMode::Collect, Value::Object(held));
        let answer = call(&mut agent, helper, "next").unwrap();
        assert_eq!(
            read(&mut agent, answer),
            (Value::Number(0.0), Value::Boolean(false))
        );
        let (state, _, _, observed) = inspect(&mut agent, helper);
        assert_eq!(state, HelperState::SuspendedYield);
        assert_eq!(observed.state_kept_by_a_collection, Some(true));
    }
}
