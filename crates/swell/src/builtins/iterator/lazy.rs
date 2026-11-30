//! The lazy methods of `%Iterator.prototype%` (ECMA-262 27.1.3.3): `drop`
//! (`#sec-iteratorprototype.drop`), `filter` (`#sec-iteratorprototype.filter`), `flatMap`
//! (`#sec-iteratorprototype.flatmap`), `map` (`#sec-iteratorprototype.map`) and `take`
//! (`#sec-iteratorprototype.take`), which make an Iterator Helper (`builtins/iterator/helper.rs`)
//! over one underlying iterator and read it lazily. Written by `story:iterator-lazy-helpers`.
//!
//! The pinned draft states each method as a validation followed by an Abstract Closure that
//! CreateIteratorFromClosure turns into a generator. A helper is no frame
//! (`builtins/iterator/helper.rs`), so each closure is a state machine: [`LazyState`] holds what
//! the closure captures (the Iterator Record `iterated`, the callback or the limit, the counter,
//! and for `flatMap` the inner Iterator Record) and [`step`] runs the closure from where it was
//! suspended to its next `Yield` or its end. `return` resumes the closure with a return
//! completion at its `Yield`, which every closure answers by closing its iterators: [`close`].
//!
//! The state stays in the helper object for the whole of a step: a step copies it out through a
//! short borrow, calls (the underlying `next`, the callback, `return`), and writes the changed
//! fields back through another short borrow before it yields; `ObjectKind::trace` reaches the
//! state of an executing helper at every safe point ([`trace`]), so a handle the step holds in a
//! local is also held by the object. A value that only the Rust frame holds (the value a callback
//! is called with, the value the callback answered while the inner iterator is made) is kept with
//! `Agent::keep`.
//!
//! Bounds (`docs/design/engine.md`, decisions 3 and 4): each round of a loop of a closure (the
//! search of `filter`, the skip of `drop`, the loop over the inner iterator of `flatMap`, and
//! each resumption of the others) charges one step before it, on top of the step of each call
//! it makes; a termination out of a call passes up as it is and runs no `return`
//! (`iterator_close` answers a termination untouched), which HOST-280 states; the state is a
//! fixed size and the inner record is part of it.

use super::helper::{HelperKind, StepOutcome};
use crate::builtins::Method;
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host};
use crate::object::ObjectKind;
use crate::ops::iteration::{IteratorRecord, PrimitiveHandling};
use crate::value::{ObjectRef, Value};
use alloc::format;

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LazyBuiltin {
    /// `Iterator.prototype.drop ( limit )` (27.1.3.3.3).
    Drop,
    /// `Iterator.prototype.filter ( predicate )` (27.1.3.3.5).
    Filter,
    /// `Iterator.prototype.flatMap ( mapper )` (27.1.3.3.7).
    FlatMap,
    /// `Iterator.prototype.map ( mapper )` (27.1.3.3.11).
    Map,
    /// `Iterator.prototype.take ( limit )` (27.1.3.3.14).
    Take,
}

impl LazyBuiltin {
    /// The name of the method, for the messages of its errors.
    fn name(self) -> &'static str {
        match self {
            LazyBuiltin::Drop => "drop",
            LazyBuiltin::Filter => "filter",
            LazyBuiltin::FlatMap => "flatMap",
            LazyBuiltin::Map => "map",
            LazyBuiltin::Take => "take",
        }
    }
}

/// What an Abstract Closure of this group captures and the point it is suspended at. Every field
/// is a handle, a Number or a flag, so a step copies the state out and writes it back whole.
#[derive(Clone, Copy)]
pub(crate) enum LazyState {
    /// `map`: captures `iterated` and `mapper`; `counter` is the closure's own.
    Map {
        iterated: IteratorRecord,
        mapper: Value,
        counter: f64,
    },
    /// `filter`: captures `iterated` and `predicate`; `counter` is the closure's own.
    Filter {
        iterated: IteratorRecord,
        predicate: Value,
        counter: f64,
    },
    /// `take`: captures `iterated` and `intLimit`; `remaining` is the closure's own, a Number
    /// that may be `+Infinity`.
    Take {
        iterated: IteratorRecord,
        remaining: f64,
    },
    /// `drop`: captures `iterated` and `intLimit`; `remaining` is the closure's own, a Number
    /// that may be `+Infinity`.
    Drop {
        iterated: IteratorRecord,
        remaining: f64,
    },
    /// `flatMap`: captures `iterated` and `mapper`; `counter` is the closure's own and `inner`
    /// is `innerIterator` while `innerAlive` is true, none otherwise.
    FlatMap {
        iterated: IteratorRecord,
        mapper: Value,
        counter: f64,
        inner: Option<IteratorRecord>,
    },
}

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<LazyBuiltin>] = &[
    ("drop", 1, LazyBuiltin::Drop),
    ("filter", 1, LazyBuiltin::Filter),
    ("flatMap", 1, LazyBuiltin::FlatMap),
    ("map", 1, LazyBuiltin::Map),
    ("take", 1, LazyBuiltin::Take),
];

/// 2^53 - 1: the largest limit `take` and `drop` accept (a finite `numberLimit` above it is a
/// `RangeError`).
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// The steps of the builtins of this group: the validation of the clause of the method, then
/// the helper object over the state its closure captures.
pub(super) fn run_lazy_builtin<H: Host>(
    agent: &mut Agent<H>,
    id: LazyBuiltin,
    _function: ObjectRef,
    this: Value,
    args: &[Value],
    _new_target: Option<ObjectRef>,
) -> Completion<Value> {
    let argument = args.first().copied().unwrap_or(Value::Undefined);
    // 1. Let obj be the this value. 2. If obj is not an Object, throw a TypeError exception.
    let Value::Object(object) = this else {
        let message = format!(
            "Iterator.prototype.{} requires that 'this' be an object",
            id.name()
        );
        return Err(agent.throw_error(ErrorKind::TypeError, &message));
    };
    let mark = agent.keep(this);
    let made = make_helper(agent, id, object, argument);
    agent.release(mark);
    made.map(Value::Object)
}

/// Steps 3 to 7 of the clause of `id`, with `argument` its mapper, predicate or limit, over
/// `object`, which the caller keeps.
fn make_helper<H: Host>(
    agent: &mut Agent<H>,
    id: LazyBuiltin,
    object: ObjectRef,
    argument: Value,
) -> Completion<ObjectRef> {
    // 3. Let iterated be the Iterator Record { [[Iterator]]: obj, [[NextMethod]]: undefined,
    // [[Done]]: false }.
    let unstarted = IteratorRecord {
        iterator: object,
        next_method: Value::Undefined,
        done: false,
    };
    let limit = match id {
        // 4. to 8. The limit: ToNumber, NaN, above 2^53 - 1, ToIntegerOrInfinity, negative.
        LazyBuiltin::Take | LazyBuiltin::Drop => {
            validated_limit(agent, &unstarted, argument, id.name())?
        }
        // 4. If IsCallable(callback) is false, then a. Let error be ThrowCompletion(a newly
        // created TypeError object). b. Return ? IteratorClose(iterated, error).
        LazyBuiltin::Map | LazyBuiltin::Filter | LazyBuiltin::FlatMap => {
            if !agent.is_callable(argument)? {
                let message = format!(
                    "Iterator.prototype.{}: the argument is not a function",
                    id.name()
                );
                let error = agent.throw_error(ErrorKind::TypeError, &message);
                return Err(close_with(agent, &unstarted, error));
            }
            0.0
        }
    };
    // 5. Set iterated to ? GetIteratorDirect(obj).
    let iterated = agent.get_iterator_direct(object)?;
    // 6. Let closure be a new Abstract Closure ... captures iterated and the argument.
    let state = match id {
        LazyBuiltin::Map => LazyState::Map {
            iterated,
            mapper: argument,
            counter: 0.0,
        },
        LazyBuiltin::Filter => LazyState::Filter {
            iterated,
            predicate: argument,
            counter: 0.0,
        },
        LazyBuiltin::FlatMap => LazyState::FlatMap {
            iterated,
            mapper: argument,
            counter: 0.0,
            inner: None,
        },
        LazyBuiltin::Take => LazyState::Take {
            iterated,
            remaining: limit,
        },
        LazyBuiltin::Drop => LazyState::Drop {
            iterated,
            remaining: limit,
        },
    };
    // 7. Let result be CreateIteratorFromClosure(closure, "Iterator Helper",
    // %IteratorHelperPrototype%, « [[UnderlyingIterators]] »). 8. Set
    // result.[[UnderlyingIterators]] to « iterated ». 9. Return result. The handles of `state`
    // are held by `object` and the argument, which the caller keeps, and by the Get that made
    // [[NextMethod]], whose value no safe point reaches before the helper holds it.
    agent.make_iterator_helper(state.into())
}

/// The limit of `take` and `drop` (steps 4 to 8 of their clauses): `ToNumber(limit)`, whose
/// abrupt completion closes `unstarted`; a `RangeError`, with `unstarted` closed, for NaN, for a
/// finite value above 2^53 - 1 and for a negative integer; the integer or `+Infinity`.
fn validated_limit<H: Host>(
    agent: &mut Agent<H>,
    unstarted: &IteratorRecord,
    limit: Value,
    name: &str,
) -> Completion<f64> {
    // 4. Let numberLimit be Completion(ToNumber(limit)). 5. IfAbruptCloseIterator(numberLimit,
    // iterated).
    let number = match agent.to_number(limit) {
        Ok(number) => number,
        Err(abrupt) => return Err(close_with(agent, unstarted, abrupt)),
    };
    // 6. If numberLimit is NaN, then ... a newly created RangeError. 7. If numberLimit is
    // finite and numberLimit > 𝔽(2^53 - 1), then ... a newly created RangeError.
    if number.is_nan() || (number.is_finite() && number > MAX_SAFE_INTEGER) {
        let message = format!("Iterator.prototype.{name}: the limit is out of range");
        let error = agent.throw_error(ErrorKind::RangeError, &message);
        return Err(close_with(agent, unstarted, error));
    }
    // 8. Let intLimit be ! ToIntegerOrInfinity(numberLimit). 9. If intLimit < 0, then ... a
    // newly created RangeError.
    let integer = agent.to_integer_or_infinity(Value::Number(number))?;
    if integer < 0.0 {
        let message = format!("Iterator.prototype.{name}: the limit is negative");
        let error = agent.throw_error(ErrorKind::RangeError, &message);
        return Err(close_with(agent, unstarted, error));
    }
    Ok(integer)
}

/// IteratorClose(`record`, `abrupt`) for a throw completion or a termination: the abrupt
/// completion is answered as it is, after a call of `return` for a throw and with none for a
/// termination (`docs/design/engine.md`, decision 3, item 4).
fn close_with<H: Host>(agent: &mut Agent<H>, record: &IteratorRecord, abrupt: Abrupt) -> Abrupt {
    match agent.iterator_close(record, Err(abrupt)) {
        Err(answered) => answered,
        Ok(_) => abrupt,
    }
}

/// The state of `helper`, copied out through a short borrow.
fn read<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<LazyState> {
    let state = match &agent.engine_object(helper)?.kind {
        ObjectKind::IteratorHelper(slots) => match &slots.kind {
            HelperKind::Lazy(state) => Some(*state),
            _ => None,
        },
        _ => None,
    };
    match state {
        Some(state) => Ok(state),
        None => Err(agent.fault()),
    }
}

/// Set the state of `helper`, through a short borrow.
fn write<H: Host>(agent: &mut Agent<H>, helper: ObjectRef, state: LazyState) -> Completion<()> {
    match &mut agent.engine_object_mut(helper)?.kind {
        ObjectKind::IteratorHelper(slots) => {
            slots.kind = HelperKind::Lazy(state);
            Ok(())
        }
        _ => Err(agent.fault()),
    }
}

/// `Call(callback, undefined, « value, counter »)` with `value` kept while it runs.
fn call_with_counter<H: Host>(
    agent: &mut Agent<H>,
    callback: Value,
    value: Value,
    counter: f64,
) -> Completion<Value> {
    let mark = agent.keep(value);
    let answer = agent.call_value(callback, Value::Undefined, &[value, Value::Number(counter)]);
    agent.release(mark);
    answer
}

/// IteratorStep (`#sec-iteratorstep`) of `record` for its effect: whether the iterator has
/// another result. The result is kept while "done" is read. `drop` skips values with it and
/// reads none, so no getter of "value" runs.
fn step_without_value<H: Host>(
    agent: &mut Agent<H>,
    record: &mut IteratorRecord,
) -> Completion<bool> {
    // 1. Let result be ? IteratorNext(iteratorRecord).
    let result = agent.iterator_next_with(record, None)?;
    // 2. Let done be Completion(IteratorComplete(result)).
    let mark = agent.keep(Value::Object(result));
    let done = agent.iterator_complete(result);
    agent.release(mark);
    match done {
        // 3. If done is a throw completion, then set iteratorRecord.[[Done]] to true and
        // return ? done.
        Err(abrupt) => {
            record.done = true;
            Err(abrupt)
        }
        // 5. If done is true, then set iteratorRecord.[[Done]] to true and return done.
        Ok(true) => {
            record.done = true;
            Ok(false)
        }
        // 6. Return result.
        Ok(false) => Ok(true),
    }
}

/// One resumption of the closure of `helper`, a helper of this group, up to its next `Yield` or
/// its end.
pub(super) fn step<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<StepOutcome> {
    match read(agent, helper)? {
        LazyState::Map {
            iterated,
            mapper,
            counter,
        } => step_map(agent, helper, iterated, mapper, counter),
        LazyState::Filter {
            iterated,
            predicate,
            counter,
        } => step_filter(agent, helper, iterated, predicate, counter),
        LazyState::Take {
            iterated,
            remaining,
        } => step_take(agent, helper, iterated, remaining),
        LazyState::Drop {
            iterated,
            remaining,
        } => step_drop(agent, helper, iterated, remaining),
        LazyState::FlatMap {
            iterated,
            mapper,
            counter,
            inner,
        } => step_flat_map(agent, helper, iterated, mapper, counter, inner),
    }
}

/// `map`, closure steps 1 to 5.
fn step_map<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterated: IteratorRecord,
    mapper: Value,
    counter: f64,
) -> Completion<StepOutcome> {
    agent.charge_steps(1)?;
    // a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
    // ReturnCompletion(undefined).
    let mut record = iterated;
    let Some(value) = agent.iterator_step_value(&mut record)? else {
        return Ok(StepOutcome::Done);
    };
    // c. Let mapped be Completion(Call(mapper, undefined, « value, counter »)). d.
    // IfAbruptCloseIterator(mapped, iterated).
    let mapped = match call_with_counter(agent, mapper, value, counter) {
        Ok(mapped) => mapped,
        Err(abrupt) => return Err(close_with(agent, &iterated, abrupt)),
    };
    // e. Let completion be Completion(Yield(mapped)). The counter is raised (g) before the
    // yield: no one reads it between.
    write(
        agent,
        helper,
        LazyState::Map {
            iterated,
            mapper,
            counter: counter + 1.0,
        },
    )?;
    Ok(StepOutcome::Yield(mapped))
}

/// `filter`, closure steps 1 to 5.
fn step_filter<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterated: IteratorRecord,
    predicate: Value,
    counter: f64,
) -> Completion<StepOutcome> {
    let mut counter = counter;
    loop {
        agent.charge_steps(1)?;
        // a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
        // ReturnCompletion(undefined).
        let mut record = iterated;
        let Some(value) = agent.iterator_step_value(&mut record)? else {
            return Ok(StepOutcome::Done);
        };
        // c. Let selected be Completion(Call(predicate, undefined, « value, counter »)). d.
        // IfAbruptCloseIterator(selected, iterated).
        let selected = match call_with_counter(agent, predicate, value, counter) {
            Ok(selected) => selected,
            Err(abrupt) => return Err(close_with(agent, &iterated, abrupt)),
        };
        // e. If ToBoolean(selected) is true, then i. Let completion be
        // Completion(Yield(value)). g. Set counter to counter + 1𝔽.
        let selected = agent.to_boolean(selected)?;
        counter += 1.0;
        if selected {
            write(
                agent,
                helper,
                LazyState::Filter {
                    iterated,
                    predicate,
                    counter,
                },
            )?;
            return Ok(StepOutcome::Yield(value));
        }
    }
}

/// `take`, closure steps 1 to 2.
fn step_take<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterated: IteratorRecord,
    remaining: f64,
) -> Completion<StepOutcome> {
    // a. If remaining is +0𝔽, then i. Return ? IteratorClose(iterated,
    // ReturnCompletion(undefined)).
    if remaining == 0.0 {
        agent.iterator_close(&iterated, Ok(Value::Undefined))?;
        return Ok(StepOutcome::Done);
    }
    agent.charge_steps(1)?;
    // b. Set remaining to remaining - 1𝔽 (+Infinity stays).
    write(
        agent,
        helper,
        LazyState::Take {
            iterated,
            remaining: remaining - 1.0,
        },
    )?;
    // c. Let value be ? IteratorStepValue(iterated). d. If value is done, return
    // ReturnCompletion(undefined). e. Let completion be Completion(Yield(value)).
    let mut record = iterated;
    Ok(agent.iterator_step_value(&mut record)?.into())
}

/// `drop`, closure steps 1 to 3.
fn step_drop<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterated: IteratorRecord,
    remaining: f64,
) -> Completion<StepOutcome> {
    // 1. Let remaining be 𝔽(intLimit). 2. Repeat, while remaining > +0𝔽, a. Set remaining to
    // remaining - 1𝔽 (+Infinity stays). b. Let next be ? IteratorStep(iterated). c. If next
    // is done, return ReturnCompletion(undefined).
    let mut record = iterated;
    let mut remaining = remaining;
    while remaining > 0.0 {
        agent.charge_steps(1)?;
        remaining -= 1.0;
        if !step_without_value(agent, &mut record)? {
            return Ok(StepOutcome::Done);
        }
    }
    write(
        agent,
        helper,
        LazyState::Drop {
            iterated,
            remaining: 0.0,
        },
    )?;
    // 3. Repeat, a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
    // ReturnCompletion(undefined). c. Let completion be Completion(Yield(value)).
    agent.charge_steps(1)?;
    Ok(agent.iterator_step_value(&mut record)?.into())
}

/// `flatMap`, closure steps 1 to 5.
fn step_flat_map<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterated: IteratorRecord,
    mapper: Value,
    counter: f64,
    inner: Option<IteratorRecord>,
) -> Completion<StepOutcome> {
    let mut counter = counter;
    let mut inner = inner;
    loop {
        agent.charge_steps(1)?;
        match inner {
            // g. Repeat, while innerAlive is true, i. Let innerValue be
            // Completion(IteratorStepValue(innerIterator)). ii. IfAbruptCloseIterator(
            // innerValue, iterated).
            Some(mut inner_record) => match agent.iterator_step_value(&mut inner_record) {
                Err(abrupt) => return Err(close_with(agent, &iterated, abrupt)),
                // iii. If innerValue is done, then 1. Set innerAlive to false. The counter is
                // raised (the step after the loop).
                Ok(None) => {
                    inner = None;
                    counter += 1.0;
                    write(
                        agent,
                        helper,
                        LazyState::FlatMap {
                            iterated,
                            mapper,
                            counter,
                            inner,
                        },
                    )?;
                }
                // iv. Else, 1. Let completion be Completion(Yield(innerValue)).
                Ok(Some(value)) => {
                    write(
                        agent,
                        helper,
                        LazyState::FlatMap {
                            iterated,
                            mapper,
                            counter,
                            inner: Some(inner_record),
                        },
                    )?;
                    return Ok(StepOutcome::Yield(value));
                }
            },
            None => {
                // a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
                // ReturnCompletion(undefined).
                let mut record = iterated;
                let Some(value) = agent.iterator_step_value(&mut record)? else {
                    return Ok(StepOutcome::Done);
                };
                // c. Let mapped be Completion(Call(mapper, undefined, « value, counter »)).
                // d. IfAbruptCloseIterator(mapped, iterated).
                let mapped = match call_with_counter(agent, mapper, value, counter) {
                    Ok(mapped) => mapped,
                    Err(abrupt) => return Err(close_with(agent, &iterated, abrupt)),
                };
                // e. Let innerIterator be Completion(GetIteratorFlattenable(mapped,
                // reject-primitives)). f. IfAbruptCloseIterator(innerIterator, iterated).
                let mark = agent.keep(mapped);
                let flattened =
                    agent.get_iterator_flattenable(mapped, PrimitiveHandling::RejectPrimitives);
                agent.release(mark);
                let flattened = match flattened {
                    Ok(flattened) => flattened,
                    Err(abrupt) => return Err(close_with(agent, &iterated, abrupt)),
                };
                // The state holds the inner record before anything runs: the record is not
                // kept, and no safe point lies between its making and this write.
                inner = Some(flattened);
                write(
                    agent,
                    helper,
                    LazyState::FlatMap {
                        iterated,
                        mapper,
                        counter,
                        inner,
                    },
                )?;
            }
        }
    }
}

/// IteratorClose of the underlying iterators of `helper` with a normal completion: for `flatMap`
/// inside an inner iterator, IteratorClose(innerIterator, completion) first, whose abrupt
/// completion closes `iterated` with it (`IfAbruptCloseIterator(backupCompletion, iterated)`),
/// then `Return ? IteratorClose(iterated, completion)`; for the others the last step.
pub(super) fn close<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<()> {
    let (iterated, inner) = match read(agent, helper)? {
        LazyState::Map { iterated, .. }
        | LazyState::Filter { iterated, .. }
        | LazyState::Take { iterated, .. }
        | LazyState::Drop { iterated, .. } => (iterated, None),
        LazyState::FlatMap {
            iterated, inner, ..
        } => (iterated, inner),
    };
    if let Some(inner) = inner
        && let Err(abrupt) = agent.iterator_close(&inner, Ok(Value::Undefined))
    {
        return Err(close_with(agent, &iterated, abrupt));
    }
    agent.iterator_close(&iterated, Ok(Value::Undefined))?;
    Ok(())
}

/// The handles of a record.
fn trace_record(record: IteratorRecord, mark: &mut Mark) {
    mark.object(record.iterator);
    mark.value(record.next_method);
}

/// Every handle the state of a helper of this group holds.
pub(super) fn trace(state: &LazyState, mark: &mut Mark) {
    match *state {
        LazyState::Map {
            iterated, mapper, ..
        }
        | LazyState::FlatMap {
            iterated, mapper, ..
        } => {
            trace_record(iterated, mark);
            mark.value(mapper);
        }
        LazyState::Filter {
            iterated,
            predicate,
            ..
        } => {
            trace_record(iterated, mark);
            mark.value(predicate);
        }
        LazyState::Take { iterated, .. } | LazyState::Drop { iterated, .. } => {
            trace_record(iterated, mark);
        }
    }
    if let LazyState::FlatMap {
        inner: Some(inner), ..
    } = *state
    {
        trace_record(inner, mark);
    }
}
