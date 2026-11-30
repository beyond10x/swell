//! `every` (`#sec-%typedarray%.prototype.every`), `some` (`#sec-%typedarray%.prototype.some`),
//! `forEach` (`#sec-%typedarray%.prototype.foreach`), `reduce`
//! (`#sec-%typedarray%.prototype.reduce`) and `reduceRight`
//! (`#sec-%typedarray%.prototype.reduceright`) of `%TypedArray.prototype%` (ECMA-262 23.2.3),
//! written by `story:typed-array-callback-methods`. The functions are installed on
//! `%TypedArray.prototype%` by [`install`].
//!
//! Each method validates its this value (ValidateTypedArray), reads the length once, checks
//! that the callback is callable, and then visits the indices of that length: ascending, or
//! descending for `reduceRight`. Every index charges one step before it is read. An element is
//! read by `typed_array_element_get`, which answers `undefined` for an index that a callback
//! has since taken away by detaching or shrinking the buffer, so the walk never reads past the
//! buffer. What the walk holds across a call into script is on the agent's kept stack: the
//! typed array from the validation on and the accumulator of `reduce` and `reduceRight`; an
//! element is read again after each call, never carried over it.
//!
//! No test can hold the two keeps, the typed array and the accumulator: no safe point lies
//! between a callback's answer and the next call, every callee roots its arguments before its
//! first safe point, and the activation's `this` is traced, so another root already holds each
//! value; the keeps stand for the day a safe point moves.

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

use super::TypedArrayBuiltin;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallbacksBuiltin {
    /// `%TypedArray%.prototype.every ( callback [ , thisArg ] )` (23.2.3.8).
    Every,
    /// `%TypedArray%.prototype.some ( callback [ , thisArg ] )` (23.2.3.30).
    Some,
    /// `%TypedArray%.prototype.forEach ( callback [ , thisArg ] )` (23.2.3.15).
    ForEach,
    /// `%TypedArray%.prototype.reduce ( callback [ , initialValue ] )` (23.2.3.23).
    Reduce,
    /// `%TypedArray%.prototype.reduceRight ( callback [ , initialValue ] )` (23.2.3.24).
    ReduceRight,
}

/// What a walk of `every`, `some` or `forEach` answers and when it stops.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quantifier {
    /// `every`: false at the first answer that ToBoolean makes false, else true.
    Every,
    /// `some`: true at the first answer that ToBoolean makes true, else false.
    Some,
    /// `forEach`: every element, then undefined.
    ForEach,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file: steps 1 to 3 of each clause, the validation
    /// of the this value, the length and the check of the callback, then the walk. The typed
    /// array is kept until the method answers, since every method runs code.
    pub(crate) fn run_callbacks_builtin(
        &mut self,
        id: CallbacksBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        let witness = self.validate_typed_array(this)?;
        let object = witness.object;
        // 3. Let length be TypedArrayLength(taRecord).
        let length = witness.length();
        let mark = self.keep(Value::Object(object));
        let answer = self.walk_callbacks(id, object, length, args);
        self.release(mark);
        answer
    }

    /// Step 4 and the steps after it: the check of the callback and the walk, with `object`
    /// kept. The callback and the other arguments are held by this builtin's activation.
    fn walk_callbacks(
        &mut self,
        id: CallbacksBuiltin,
        object: ObjectRef,
        length: usize,
        args: &[Value],
    ) -> Completion<Value> {
        let callback = argument(args, 0);
        // 4. If IsCallable(callback) is false, throw a TypeError exception.
        if !self.is_callable(callback)? {
            let message = match id {
                CallbacksBuiltin::Every => {
                    "%TypedArray%.prototype.every: the callback is not a function"
                }
                CallbacksBuiltin::Some => {
                    "%TypedArray%.prototype.some: the callback is not a function"
                }
                CallbacksBuiltin::ForEach => {
                    "%TypedArray%.prototype.forEach: the callback is not a function"
                }
                CallbacksBuiltin::Reduce => {
                    "%TypedArray%.prototype.reduce: the callback is not a function"
                }
                CallbacksBuiltin::ReduceRight => {
                    "%TypedArray%.prototype.reduceRight: the callback is not a function"
                }
            };
            return Err(self.throw_error(ErrorKind::TypeError, message));
        }
        match id {
            CallbacksBuiltin::Every => {
                self.typed_array_quantify(object, length, args, Quantifier::Every)
            }
            CallbacksBuiltin::Some => {
                self.typed_array_quantify(object, length, args, Quantifier::Some)
            }
            CallbacksBuiltin::ForEach => {
                self.typed_array_quantify(object, length, args, Quantifier::ForEach)
            }
            CallbacksBuiltin::Reduce => self.typed_array_reduce(object, length, args, true),
            CallbacksBuiltin::ReduceRight => self.typed_array_reduce(object, length, args, false),
        }
    }

    /// Steps 5 to the end of `every`, `some` and `forEach`: for each k below length, Let kValue
    /// be TypedArrayGetElement(obj, 𝔽(k)) and call the callback with « kValue, 𝔽(k), obj »; for
    /// `every` and `some`, ToBoolean of the answer decides whether the walk stops.
    fn typed_array_quantify(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
        quantifier: Quantifier,
    ) -> Completion<Value> {
        let callback = argument(args, 0);
        let this_arg = argument(args, 1);
        // 5. Let k be 0. 6. Repeat, while k < length,
        for index in 0..length {
            self.charge_steps(1)?;
            // a. Let kValue be TypedArrayGetElement(obj, 𝔽(k)), read after the calls before.
            let value = self.typed_array_element_get(object, index)?;
            // b. Let testResult be ToBoolean(? Call(callback, thisArg, « kValue, 𝔽(k), obj »)).
            let answer = self.call_value(
                callback,
                this_arg,
                &[value, Value::Number(index as f64), Value::Object(object)],
            )?;
            match quantifier {
                Quantifier::ForEach => {}
                // c. If testResult is false, return false.
                Quantifier::Every => {
                    if !self.to_boolean(answer)? {
                        return Ok(Value::Boolean(false));
                    }
                }
                // c. If testResult is true, return true.
                Quantifier::Some => {
                    if self.to_boolean(answer)? {
                        return Ok(Value::Boolean(true));
                    }
                }
            }
        }
        // 7. Return true (`every`), false (`some`) or undefined (`forEach`).
        Ok(match quantifier {
            Quantifier::Every => Value::Boolean(true),
            Quantifier::Some => Value::Boolean(false),
            Quantifier::ForEach => Value::Undefined,
        })
    }

    /// Steps 5 to the end of `reduce` (`ascending`) and `reduceRight`: the accumulator is the
    /// initial value when one is present, else the first (last) element; then each element
    /// after it is passed to the callback with the accumulator, which the answer replaces. The
    /// accumulator is kept across every call.
    fn typed_array_reduce(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
        ascending: bool,
    ) -> Completion<Value> {
        let callback = argument(args, 0);
        let initial = args.get(1).copied();
        // 5. If length = 0 and initialValue is not present, throw a TypeError exception.
        if length == 0 && initial.is_none() {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                if ascending {
                    "%TypedArray%.prototype.reduce of no element with no initial value"
                } else {
                    "%TypedArray%.prototype.reduceRight of no element with no initial value"
                },
            ));
        }
        // 6. Let k be 0 (`reduce`) or length - 1 (`reduceRight`): `visited` counts the indices
        // taken, and the index is the count from the start of the direction.
        let index_of = |visited: usize| {
            if ascending {
                visited
            } else {
                length - 1 - visited
            }
        };
        let mut visited = 0;
        // 7. Let accumulator be undefined.
        let accumulator = self.keep(Value::Undefined);
        match initial {
            // 8. If initialValue is present, set accumulator to initialValue.
            Some(initial) => self.set_kept(accumulator, initial)?,
            // 9. Else, set accumulator to TypedArrayGetElement(obj, 𝔽(k)) and set k to k + 1
            // (k - 1).
            None => {
                self.charge_steps(1)?;
                let first = self.typed_array_element_get(object, index_of(visited))?;
                self.set_kept(accumulator, first)?;
                visited += 1;
            }
        }
        // 10. Repeat, while k < length (k ≥ 0),
        while visited < length {
            self.charge_steps(1)?;
            let index = index_of(visited);
            // a. Let kValue be TypedArrayGetElement(obj, 𝔽(k)).
            let value = self.typed_array_element_get(object, index)?;
            // b. Set accumulator to ? Call(callback, undefined, « accumulator, kValue, 𝔽(k),
            // obj »). The accumulator is read from the kept stack, where the last answer is.
            let Some(&previous) = self.kept.get(accumulator) else {
                return Err(self.fault());
            };
            let next = self.call_value(
                callback,
                Value::Undefined,
                &[
                    previous,
                    value,
                    Value::Number(index as f64),
                    Value::Object(object),
                ],
            )?;
            self.set_kept(accumulator, next)?;
            visited += 1;
        }
        // 11. Return accumulator.
        match self.kept.get(accumulator) {
            Some(&value) => Ok(value),
            None => Err(self.fault()),
        }
    }
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made: `every`, `some`, `forEach`, `reduce` and `reduceRight`, each of length 1.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, id) in [
        ("every", CallbacksBuiltin::Every),
        ("some", CallbacksBuiltin::Some),
        ("forEach", CallbacksBuiltin::ForEach),
        ("reduce", CallbacksBuiltin::Reduce),
        ("reduceRight", CallbacksBuiltin::ReduceRight),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            1,
            BuiltinId::TypedArray(TypedArrayBuiltin::Callbacks(id)),
        )?;
    }
    Ok(())
}
