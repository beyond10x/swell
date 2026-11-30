//! The consuming methods of `%Iterator.prototype%` (ECMA-262 27.1.3.3): `every`
//! (`#sec-iteratorprototype.every`), `find` (`#sec-iteratorprototype.find`), `forEach`
//! (`#sec-iteratorprototype.foreach`), `includes` (`#sec-iteratorprototype.includes`, the
//! feature `iterator-includes`), `reduce` (`#sec-iteratorprototype.reduce`), `some`
//! (`#sec-iteratorprototype.some`) and `toArray` (`#sec-iteratorprototype.toarray`). Each reads
//! the iterator to its end or to the first decisive value and makes no helper object.
//! Written by `story:iterator-consumers`. A story that adds a method adds a variant, an entry
//! of [`METHODS`] and an arm of [`run_consumer_builtin`] here.
//!
//! The clauses share their first steps: the this value must be an Object (a `TypeError`
//! otherwise), [[Iterated]] is first the Iterator Record { [[Iterator]]: obj, [[NextMethod]]:
//! undefined, [[Done]]: false }, and every check of an argument that fails closes it with the
//! error (IteratorClose with a throw completion, which reads `return` of the object and answers
//! the error whatever `return` does) before GetIteratorDirect reads `next`. `toArray` takes no
//! argument and reads `next` first.
//!
//! The design is `docs/design/engine.md`, decisions 3 and 4. Keeps: [[Iterator]] and
//! [[NextMethod]] of the record stay on the agent's kept stack until the call returns, on every
//! way out; the this value, the arguments and the Array `toArray` fills are held by the
//! activation or the kept stack; a value a round holds across a call that may run code is
//! kept. Steps: one step before each round, beside the steps the call path charges for `next`,
//! the callback and `return`; the elements of the Array of `toArray` are charged to the memory
//! budget as every element of an Array is, before the Array grows, so an endless iterator ends
//! in `Terminated(MemoryBudget)`. A throw of `next`, `done` or `value` ends the call with no
//! close, a throw of a callback closes the iterator and answers the throw, and a termination
//! out of any of them passes up at once and runs no `return` (`iterator_close` answers it
//! untouched; "A termination closes nothing").

use crate::builtins::Method;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host};
use crate::ops::iteration::IteratorRecord;
use crate::value::{ObjectRef, Value};
use alloc::format;
use swell_num::fmath;

/// The largest integral Number that is a count of elements, 2^53 - 1.
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsumerBuiltin {
    /// `Iterator.prototype.every ( predicate )` (27.1.3.3.4).
    Every,
    /// `Iterator.prototype.find ( predicate )` (27.1.3.3.6).
    Find,
    /// `Iterator.prototype.forEach ( procedure )` (27.1.3.3.8).
    ForEach,
    /// `Iterator.prototype.includes ( searchElement [ , skippedElements ] )` (27.1.3.3.9).
    Includes,
    /// `Iterator.prototype.reduce ( reducer [ , initialValue ] )` (27.1.3.3.12).
    Reduce,
    /// `Iterator.prototype.some ( predicate )` (27.1.3.3.13).
    Some,
    /// `Iterator.prototype.toArray ( )` (27.1.3.3.15).
    ToArray,
}

impl ConsumerBuiltin {
    /// The method's name, for the messages of its errors.
    fn name(self) -> &'static str {
        match self {
            ConsumerBuiltin::Every => "Iterator.prototype.every",
            ConsumerBuiltin::Find => "Iterator.prototype.find",
            ConsumerBuiltin::ForEach => "Iterator.prototype.forEach",
            ConsumerBuiltin::Includes => "Iterator.prototype.includes",
            ConsumerBuiltin::Reduce => "Iterator.prototype.reduce",
            ConsumerBuiltin::Some => "Iterator.prototype.some",
            ConsumerBuiltin::ToArray => "Iterator.prototype.toArray",
        }
    }
}

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<ConsumerBuiltin>] = &[
    ("every", 1, ConsumerBuiltin::Every),
    ("find", 1, ConsumerBuiltin::Find),
    ("forEach", 1, ConsumerBuiltin::ForEach),
    ("includes", 1, ConsumerBuiltin::Includes),
    ("reduce", 1, ConsumerBuiltin::Reduce),
    ("some", 1, ConsumerBuiltin::Some),
    ("toArray", 0, ConsumerBuiltin::ToArray),
];

/// The steps of the builtins of this group. `this` and `args` are held by the activation of the
/// call; what the steps keep is released on every way out.
pub(super) fn run_consumer_builtin<H: Host>(
    agent: &mut Agent<H>,
    id: ConsumerBuiltin,
    _function: ObjectRef,
    this: Value,
    args: &[Value],
    _new_target: Option<ObjectRef>,
) -> Completion<Value> {
    let mark = agent.kept.len();
    let answer = agent.consumer_steps(id, this, args);
    agent.release(mark);
    answer
}

impl<H: Host> Agent<H> {
    /// The steps of a consumer up to its loop: the this value, the checks of the arguments in
    /// the order of the clause, GetIteratorDirect.
    fn consumer_steps(
        &mut self,
        id: ConsumerBuiltin,
        this: Value,
        args: &[Value],
    ) -> Completion<Value> {
        let argument = args.first().copied().unwrap_or(Value::Undefined);
        // 1. Let obj be the this value. 2. If obj is not an Object, throw a TypeError exception.
        let Value::Object(object) = this else {
            let message = format!("{} requires that 'this' be an Object", id.name());
            return Err(self.throw_error(ErrorKind::TypeError, &message));
        };
        // 3. Let iterated be the Iterator Record { [[Iterator]]: obj, [[NextMethod]]:
        // undefined, [[Done]]: false }.
        let before = IteratorRecord {
            iterator: object,
            next_method: Value::Undefined,
            done: false,
        };
        match id {
            ConsumerBuiltin::ToArray => {
                // 3. Let iterated be ? GetIteratorDirect(obj).
                let mut record = self.consumer_direct(object)?;
                self.consumer_to_array(&mut record)
            }
            ConsumerBuiltin::Includes => {
                // 4 to 8. toSkip, validated, closing iterated on a failure.
                let to_skip = self.consumer_to_skip(&before, args.get(1).copied())?;
                let mut record = self.consumer_direct(object)?;
                self.consumer_includes(&mut record, argument, to_skip)
            }
            _ => {
                // 4. If IsCallable(callback) is false, then let error be ThrowCompletion(a
                // newly created TypeError object) and return ? IteratorClose(iterated, error).
                if !self.is_callable(argument)? {
                    let message = format!("{}: the argument is not a function", id.name());
                    return Err(self.consumer_fail(&before, ErrorKind::TypeError, &message));
                }
                // 5. Set iterated to ? GetIteratorDirect(obj).
                let mut record = self.consumer_direct(object)?;
                match id {
                    ConsumerBuiltin::Reduce => {
                        let initial = args.get(1).copied();
                        self.consumer_reduce(&mut record, argument, initial)
                    }
                    ConsumerBuiltin::ForEach => self.consumer_for_each(&mut record, argument),
                    _ => self.consumer_search(id, &mut record, argument),
                }
            }
        }
    }

    /// GetIteratorDirect ( obj ) (`#sec-getiteratordirect`), with [[NextMethod]] of the record
    /// kept until the call returns. [[Iterator]] is the this value, which the activation of the
    /// call holds, so it is not kept again.
    fn consumer_direct(&mut self, object: ObjectRef) -> Completion<IteratorRecord> {
        let record = self.get_iterator_direct(object)?;
        self.keep(record.next_method);
        Ok(record)
    }

    /// A newly created error of `kind` closed over `record` by IteratorClose with a throw
    /// completion (`Return ? IteratorClose(iterated, error)`): the error, or the termination
    /// that ended `return`.
    fn consumer_fail(&mut self, record: &IteratorRecord, kind: ErrorKind, message: &str) -> Abrupt {
        let error = self.throw_error(kind, message);
        self.close_iterator_after(record, error)
    }

    /// Steps 4 to 8 of `includes`: toSkip of `skippedElements`. An undefined value is +0𝔽; a
    /// value that is not one of +∞𝔽, -∞𝔽 or an integral Number is a `TypeError`; a negative one,
    /// and a finite one above 2^53 - 1, a `RangeError`, each closing `record`.
    fn consumer_to_skip(
        &mut self,
        record: &IteratorRecord,
        skipped: Option<Value>,
    ) -> Completion<f64> {
        let name = ConsumerBuiltin::Includes.name();
        // 4. If skippedElements is undefined, then a. Let toSkip be +0𝔽.
        let to_skip = match skipped {
            None | Some(Value::Undefined) => return Ok(0.0),
            // 5.a. If skippedElements is not one of +∞𝔽, -∞𝔽, or an integral Number, then let
            // error be ThrowCompletion(a newly created TypeError object) and return ?
            // IteratorClose(iterated, error).
            Some(Value::Number(number))
                if !number.is_nan() && (number.is_infinite() || fmath::trunc(number) == number) =>
            {
                number
            }
            Some(_) => {
                let message = format!("{name}: skippedElements is not an integral Number");
                return Err(self.consumer_fail(record, ErrorKind::TypeError, &message));
            }
        };
        // 5.c. If toSkip < -0𝔽, then let error be ThrowCompletion(a newly created RangeError
        // object) and return ? IteratorClose(iterated, error).
        if to_skip < 0.0 {
            let message = format!("{name}: skippedElements is negative");
            return Err(self.consumer_fail(record, ErrorKind::RangeError, &message));
        }
        // 5.d. If toSkip is finite and toSkip > 𝔽(2^53 - 1), then the same with a RangeError.
        if to_skip.is_finite() && to_skip > MAX_SAFE_INTEGER {
            let message = format!("{name}: skippedElements is too large");
            return Err(self.consumer_fail(record, ErrorKind::RangeError, &message));
        }
        Ok(to_skip)
    }

    /// `every`, `some` and `find` from step 6 (`#sec-iteratorprototype.every`, `.some`, `.find`):
    /// the loop of IteratorStepValue and Call(predicate, undefined, « value, counter »), ended by
    /// the first value that decides: IteratorClose(iterated, NormalCompletion(answer)). `every`
    /// is decided by a falsy result and answers false, `some` by a truthy one and answers true,
    /// `find` by a truthy one and answers the value; at the end of the iterator they answer
    /// true, false and undefined.
    fn consumer_search(
        &mut self,
        id: ConsumerBuiltin,
        record: &mut IteratorRecord,
        predicate: Value,
    ) -> Completion<Value> {
        // 6. Let counter be +0𝔽. 7. Repeat,
        let mut counter = 0.0;
        loop {
            self.charge_steps(1)?;
            // 7.a. Let value be ? IteratorStepValue(iterated). b. If value is done, return the
            // answer of the end.
            let Some(value) = self.iterator_step_value(record)? else {
                return Ok(match id {
                    ConsumerBuiltin::Every => Value::Boolean(true),
                    ConsumerBuiltin::Find => Value::Undefined,
                    _ => Value::Boolean(false),
                });
            };
            // 7.c. Let result be Completion(Call(predicate, undefined, « value, counter »)).
            // 7.d. IfAbruptCloseIterator(result, iterated). The value is kept until the round
            // has answered: `find` answers it after the close, and only the kept stack holds it
            // while `return` runs (the kept-stack case of the tests fails without the keep in
            // the collect mode).
            let mark = self.keep(value);
            let result = self.call_value(
                predicate,
                Value::Undefined,
                &[value, Value::Number(counter)],
            );
            let result = match result {
                Ok(result) => result,
                Err(abrupt) => return Err(self.close_iterator_after(record, abrupt)),
            };
            // 7.e. If ToBoolean(result) decides, return ? IteratorClose(iterated,
            // NormalCompletion(answer)).
            let truthy = self.to_boolean(result)?;
            let (decided, answer) = match id {
                ConsumerBuiltin::Every => (!truthy, Value::Boolean(false)),
                ConsumerBuiltin::Find => (truthy, value),
                _ => (truthy, Value::Boolean(true)),
            };
            if decided {
                let closed = self.iterator_close(record, Ok(answer));
                self.release(mark);
                return closed;
            }
            self.release(mark);
            // 7.f. NOTE: The following step will not change counter once it reaches 2^53. Set
            // counter to counter + 1𝔽.
            counter += 1.0;
        }
    }

    /// `forEach` from step 6 (`#sec-iteratorprototype.foreach`): Call(procedure, undefined, «
    /// value, counter ») for each value, undefined at the end.
    fn consumer_for_each(
        &mut self,
        record: &mut IteratorRecord,
        procedure: Value,
    ) -> Completion<Value> {
        // 6. Let counter be +0𝔽. 7. Repeat,
        let mut counter = 0.0;
        loop {
            self.charge_steps(1)?;
            // 7.a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
            // undefined.
            let Some(value) = self.iterator_step_value(record)? else {
                return Ok(Value::Undefined);
            };
            // 7.c. Let result be Completion(Call(procedure, undefined, « value, counter »)).
            // 7.d. IfAbruptCloseIterator(result, iterated).
            if let Err(abrupt) = self.call_value(
                procedure,
                Value::Undefined,
                &[value, Value::Number(counter)],
            ) {
                return Err(self.close_iterator_after(record, abrupt));
            }
            // 7.e. NOTE: The following step will not change counter once it reaches 2^53. Set
            // counter to counter + 1𝔽.
            counter += 1.0;
        }
    }

    /// `reduce` from step 6 (`#sec-iteratorprototype.reduce`): the accumulator is the initial
    /// value, or the first value of the iterator (a `TypeError` when there is none), and each
    /// further value is folded by Call(reducer, undefined, « accumulator, value, counter »).
    /// The accumulator is kept between the rounds, as the calls hold it only while they run.
    fn consumer_reduce(
        &mut self,
        record: &mut IteratorRecord,
        reducer: Value,
        initial: Option<Value>,
    ) -> Completion<Value> {
        let (mut accumulator, mut counter) = match initial {
            // 7. Else, a. Let accumulator be initialValue. b. Let counter be +0𝔽.
            Some(initial) => (initial, 0.0),
            // 6. If initialValue is not present, then a. Let accumulator be ?
            // IteratorStepValue(iterated). b. If accumulator is done, throw a TypeError
            // exception. c. Let counter be 1𝔽.
            None => {
                self.charge_steps(1)?;
                let Some(first) = self.iterator_step_value(record)? else {
                    return Err(self.throw_error(
                        ErrorKind::TypeError,
                        "Iterator.prototype.reduce of an empty iterator with no initial value",
                    ));
                };
                (first, 1.0)
            }
        };
        let mut held = self.keep(accumulator);
        // 8. Repeat,
        loop {
            self.charge_steps(1)?;
            // 8.a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
            // accumulator.
            let Some(value) = self.iterator_step_value(record)? else {
                return Ok(accumulator);
            };
            // 8.c. Let result be Completion(Call(reducer, undefined, « accumulator, value,
            // counter »)). 8.d. IfAbruptCloseIterator(result, iterated).
            let result = self.call_value(
                reducer,
                Value::Undefined,
                &[accumulator, value, Value::Number(counter)],
            );
            // 8.e. Set accumulator to result.
            accumulator = match result {
                Ok(result) => result,
                Err(abrupt) => return Err(self.close_iterator_after(record, abrupt)),
            };
            self.release(held);
            held = self.keep(accumulator);
            // 8.f. NOTE: The following step will not change counter once it reaches 2^53. Set
            // counter to counter + 1𝔽.
            counter += 1.0;
        }
    }

    /// `includes` from step 9 (`#sec-iteratorprototype.includes`): after `to_skip` values are
    /// skipped, the first value that is SameValueZero to `search_element` closes the iterator
    /// and answers true; the end of the iterator answers false with no call of `return`.
    fn consumer_includes(
        &mut self,
        record: &mut IteratorRecord,
        search_element: Value,
        to_skip: f64,
    ) -> Completion<Value> {
        // 9. Let skipped be +0𝔽. 11. Repeat,
        let mut skipped = 0.0;
        loop {
            self.charge_steps(1)?;
            // 11.a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
            // false.
            let Some(value) = self.iterator_step_value(record)? else {
                return Ok(Value::Boolean(false));
            };
            if skipped < to_skip {
                // 11.c. If skipped < toSkip, then set skipped to skipped + 1𝔽.
                skipped += 1.0;
            } else if self.same_value_zero(value, search_element)? {
                // 11.d. Else if SameValueZero(value, searchElement) is true, then return ?
                // IteratorClose(iterated, NormalCompletion(true)).
                return self.iterator_close(record, Ok(Value::Boolean(true)));
            }
        }
    }

    /// `toArray` from step 4 (`#sec-iteratorprototype.toarray`): the values of the iterator in an
    /// Array, which is the list items and CreateArrayFromList(items) at once: no code of the
    /// script sees the Array before it is answered. Each element is defined by
    /// CreateDataPropertyOrThrow, which charges the memory budget before the Array grows.
    fn consumer_to_array(&mut self, record: &mut IteratorRecord) -> Completion<Value> {
        // 4. Let items be a new empty List.
        let array = self.array_create(0.0, None)?;
        self.keep(Value::Object(array));
        let mut index = 0.0;
        // 5. Repeat,
        loop {
            self.charge_steps(1)?;
            // 5.a. Let value be ? IteratorStepValue(iterated). b. If value is done, return
            // CreateArrayFromList(items).
            let Some(value) = self.iterator_step_value(record)? else {
                return Ok(Value::Object(array));
            };
            // 5.c. Append value to items.
            let mark = self.keep(value);
            let key = self.index_key(index)?;
            self.create_data_property_or_throw(array, key, value)?;
            self.release(mark);
            index += 1.0;
        }
    }
}
