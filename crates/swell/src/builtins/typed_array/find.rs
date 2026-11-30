//! `find`, `findIndex`, `findLast` and `findLastIndex` of `%TypedArray.prototype%` (ECMA-262
//! 23.2.3.11, 23.2.3.12, 23.2.3.13 and 23.2.3.14, `#sec-%typedarray%.prototype.find`,
//! `#sec-%typedarray%.prototype.findindex`, `#sec-%typedarray%.prototype.findlast` and
//! `#sec-%typedarray%.prototype.findlastindex`) with FindViaPredicate (`#sec-findviapredicate`).
//! The functions are installed on `%TypedArray.prototype%` by [`install`].
//!
//! The walk charges one step per index before it reads it, holes of a buffer that shrank
//! included, so a typed array of 2^22 elements under a small budget ends in
//! `Terminated(StepBudget)`. The length is read once, before the walk, as the clause says; the
//! element of each index is read again from the array after the predicate has run
//! (TypedArrayGetElement answers `undefined` for an index the buffer no longer holds), so no
//! index is read past the buffer. The typed array is kept from ValidateTypedArray to the end,
//! and each element across its predicate call: a BigInt element is made by the read and held by
//! nothing else, and it is the answer of `find` and `findLast`.

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FindBuiltin {
    /// `%TypedArray%.prototype.find ( predicate [ , thisArg ] )` (23.2.3.11).
    Find,
    /// `%TypedArray%.prototype.findIndex ( predicate [ , thisArg ] )` (23.2.3.12).
    FindIndex,
    /// `%TypedArray%.prototype.findLast ( predicate [ , thisArg ] )` (23.2.3.13).
    FindLast,
    /// `%TypedArray%.prototype.findLastIndex ( predicate [ , thisArg ] )` (23.2.3.14).
    FindLastIndex,
}

/// The four functions, in the order of their clauses: name and builtin; each has length 1.
const METHODS: [(&str, FindBuiltin); 4] = [
    ("find", FindBuiltin::Find),
    ("findIndex", FindBuiltin::FindIndex),
    ("findLast", FindBuiltin::FindLast),
    ("findLastIndex", FindBuiltin::FindLastIndex),
];

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file: 1. Let O be the this value. 2. Let taRecord be
    /// ? ValidateTypedArray(O, seq-cst). 3. Let len be TypedArrayLength(taRecord). 4. Let
    /// findRec be ? FindViaPredicate(O, len, ascending, predicate, thisArg). 5. Return the index
    /// (`findIndex`, `findLastIndex`) or the value (`find`, `findLast`) of findRec.
    pub(crate) fn run_find_builtin(
        &mut self,
        id: FindBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let witness = self.validate_typed_array(this)?;
        let object = witness.object;
        // The witness is not read again: the length it holds is the one of step 3.
        let length = witness.length() as u64;
        let mark = self.keep(Value::Object(object));
        let (ascending, answer_index) = match id {
            FindBuiltin::Find => (true, false),
            FindBuiltin::FindIndex => (true, true),
            FindBuiltin::FindLast => (false, false),
            FindBuiltin::FindLastIndex => (false, true),
        };
        // The predicate and thisArg are held by the activation of this builtin.
        let found = find_via_predicate(
            self,
            object,
            length,
            argument(args, 0),
            argument(args, 1),
            ascending,
        );
        self.release(mark);
        let (index, value) = found?;
        Ok(if answer_index {
            Value::Number(index)
        } else {
            value
        })
    }
}

/// FindViaPredicate ( O, len, direction, predicate, thisArg ) (`#sec-findviapredicate`) over a
/// TypedArray `object` that the caller keeps: answers the index and the value of the first
/// element, in the order of `ascending`, for which `predicate` answers a value ToBoolean makes
/// true, and `-1` with `undefined` when there is none. The element of each index is `Get(O,
/// Pk)`, read after the previous predicate call has returned.
fn find_via_predicate<H: Host>(
    agent: &mut Agent<H>,
    object: ObjectRef,
    length: u64,
    predicate: Value,
    this_arg: Value,
    ascending: bool,
) -> Completion<(f64, Value)> {
    // 1. If IsCallable(predicate) is false, throw a TypeError exception.
    if !agent.is_callable(predicate)? {
        return Err(agent.throw_error(ErrorKind::TypeError, "the predicate is not a function"));
    }
    // 2, 3. The integers from 0 below len, in ascending or descending order; the List is not
    // made, a counter walks it.
    // 4. For each integer k of indices.
    for visited in 0..length {
        agent.charge_steps(1)?;
        let index = if ascending {
            visited
        } else {
            length - 1 - visited
        };
        let Ok(at) = usize::try_from(index) else {
            return Err(agent.fault());
        };
        // a, b, c. Let Pk be ! ToString(𝔽(k)); let kValue be ? Get(O, Pk). The index is below
        // the length read before the walk, and below 2^53.
        let value = agent.typed_array_element_get(object, at)?;
        let mark = agent.keep(value);
        // d. Let testResult be ? Call(predicate, thisArg, « kValue, 𝔽(k), O »).
        let index = index as f64;
        let result = agent.call_value(
            predicate,
            this_arg,
            &[value, Value::Number(index), Value::Object(object)],
        )?;
        // e. If ToBoolean(testResult) is true, return the Record { [[Index]]: 𝔽(k), [[Value]]:
        // kValue }. The value stays kept until the caller releases its mark.
        if agent.to_boolean(result)? {
            return Ok((index, value));
        }
        agent.release(mark);
    }
    // 5. Return the Record { [[Index]]: -1𝔽, [[Value]]: undefined }.
    Ok((-1.0, Value::Undefined))
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made, in the order of [`METHODS`].
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, id) in METHODS {
        agent.define_builtin_method(making, target, name, 1, BuiltinId::TypedArray(id.into()))?;
    }
    Ok(())
}
