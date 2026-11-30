//! `filter` and `map` of `%TypedArray.prototype%` (ECMA-262 23.2.3.10,
//! `#sec-%typedarray%.prototype.filter`, and 23.2.3.22, `#sec-%typedarray%.prototype.map`), the
//! group of `story:typed-array-map-and-filter`. The functions are installed on
//! `%TypedArray.prototype%` by [`install`], `filter` first.
//!
//! Both read the length once, from the witness of ValidateTypedArray, and then read each
//! element with TypedArrayGetElement, which answers `undefined` for an index that is no longer
//! valid: a callback may detach, shrink or grow the buffer, and the array is read again at every
//! element. Every element a loop visits charges a step before it is read, holes of a shrunk
//! buffer included; the element helpers charge nothing.
//!
//! What a method holds across a call into script is on the agent's kept stack. Three keeps are
//! held by a test: the result of `map` from its creation on (a species result nothing else
//! holds, which a collection during a callback would free), the value `filter` reads before the
//! callback (a BigInt made from the bytes, which nothing else holds) and the values it takes,
//! which are the slots of the kept stack from `base` on, each charged by [`Agent::reserve_kept`]
//! before it grows. Two keeps no test can hold, since no safe point separates them from the
//! holder that already has the value: the result of `filter` across the copy, where only
//! primitives are converted and no script runs, and the answer of `map` across its conversion,
//! where the `valueOf` or getter that runs holds the object as its `this` in its activation;
//! they stand for the day a safe point moves. The reservation of the slot of the result of
//! `filter` is not held by a test either: it matters only when the values taken fill the
//! capacity of the kept stack to the slot, and a memory budget that refuses that one growth
//! and no other cannot be set without a search over many agents, which exceeds the bound of
//! a test; the line stays.

use crate::builtins::object::argument;
use crate::builtins::typed_array::TypedArrayBuiltin;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapFilterBuiltin {
    /// `%TypedArray%.prototype.filter ( callback [ , thisArg ] )` (23.2.3.10).
    Filter,
    /// `%TypedArray%.prototype.map ( callback [ , thisArg ] )` (23.2.3.22).
    Map,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file; not inlined, so that the frame of
    /// `run_typed_array_builtin` does not grow with its arms.
    #[inline(never)]
    pub(crate) fn run_map_filter_builtin(
        &mut self,
        id: MapFilterBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            MapFilterBuiltin::Filter => self.typed_array_filter(this, args),
            MapFilterBuiltin::Map => self.typed_array_map(this, args),
        }
    }

    /// `%TypedArray%.prototype.filter ( callback [ , thisArg ] )` (23.2.3.10). The callback and
    /// thisArg are held by this builtin's activation.
    fn typed_array_filter(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        let callback = argument(args, 0);
        let this_arg = argument(args, 1);
        // 1, 2. Let obj be the this value. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        let witness = self.validate_typed_array(this)?;
        let object = witness.object;
        // 3. Let length be TypedArrayLength(taRecord).
        let length = witness.length();
        // 4. If IsCallable(callback) is false, throw a TypeError exception.
        if !self.is_callable(callback)? {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "%TypedArray%.prototype.filter: the callback is not a function",
            ));
        }
        self.with_kept_room(|agent, room| {
            // The values kept are the slots of the kept stack from `base` on: a value read stays
            // there when the callback selects it and is released when it does not.
            let base = agent.kept.len();
            // 5, 6, 7. Let kept be a new empty List. Let captured be 0. Let k be 0.
            let mut captured = 0_usize;
            let mut index = 0_usize;
            // 8. Repeat, while k < length,
            while index < length {
                agent.charge_steps(1)?;
                // a. Let kValue be TypedArrayGetElement(obj, 𝔽(k)).
                let value = agent.typed_array_element_get(object, index)?;
                agent.reserve_kept(room, 1)?;
                let mark = agent.keep(value);
                // b. Let selected be ToBoolean(? Call(callback, thisArg, « kValue, 𝔽(k), obj »)).
                // An index of a loop over a length below 2^53, so the conversion is exact.
                let answer = agent.call_value(
                    callback,
                    this_arg,
                    &[value, Value::Number(index as f64), Value::Object(object)],
                )?;
                // c. If selected is true, then i. Append kValue to kept. ii. Set captured to
                // captured + 1.
                if agent.to_boolean(answer)? {
                    captured += 1;
                } else {
                    agent.release(mark);
                }
                // d. Set k to k + 1.
                index += 1;
            }
            // 9. Let result be ? TypedArraySpeciesCreate(obj, « 𝔽(captured) »). A count of
            // elements of a typed array is below 2^53, so the conversion is exact.
            let result =
                agent.typed_array_species_create(object, &[Value::Number(captured as f64)])?;
            agent.reserve_kept(room, 1)?;
            agent.keep(Value::Object(result));
            // 10, 11. Let n be 0. For each element element of kept, do
            for n in 0..captured {
                agent.charge_steps(1)?;
                let Some(&element) = agent.kept.get(base + n) else {
                    return Err(agent.fault());
                };
                // a. Perform ? TypedArraySetElement(result, 𝔽(n), element). b. Set n to n + 1.
                agent.typed_array_element_set(result, n, element)?;
            }
            // 12. Return result.
            Ok(Value::Object(result))
        })
    }

    /// `%TypedArray%.prototype.map ( callback [ , thisArg ] )` (23.2.3.22). The callback and
    /// thisArg are held by this builtin's activation.
    fn typed_array_map(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        let callback = argument(args, 0);
        let this_arg = argument(args, 1);
        // 1, 2. Let obj be the this value. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        let witness = self.validate_typed_array(this)?;
        let object = witness.object;
        // 3. Let length be TypedArrayLength(taRecord).
        let length = witness.length();
        // 4. If IsCallable(callback) is false, throw a TypeError exception.
        if !self.is_callable(callback)? {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "%TypedArray%.prototype.map: the callback is not a function",
            ));
        }
        // 5. Let result be ? TypedArraySpeciesCreate(obj, « 𝔽(length) »). It is kept until the
        // method answers. A length is below 2^53, so the conversion is exact.
        let result = self.typed_array_species_create(object, &[Value::Number(length as f64)])?;
        let mark = self.keep(Value::Object(result));
        let answer = self.typed_array_map_elements(object, result, length, callback, this_arg);
        self.release(mark);
        answer.map(|()| Value::Object(result))
    }

    /// Steps 6 to 7 of `map`: for each k below length, the mapped value of `object`'s element
    /// written to `result`.
    fn typed_array_map_elements(
        &mut self,
        object: ObjectRef,
        result: ObjectRef,
        length: usize,
        callback: Value,
        this_arg: Value,
    ) -> Completion<()> {
        // 6. Let k be 0. 7. Repeat, while k < length,
        let mut index = 0_usize;
        while index < length {
            self.charge_steps(1)?;
            // a. Let kValue be TypedArrayGetElement(obj, 𝔽(k)).
            let value = self.typed_array_element_get(object, index)?;
            // b. Let mappedValue be ? Call(callback, thisArg, « kValue, 𝔽(k), obj »). An index
            // of a loop over a length below 2^53, so the conversion is exact.
            let mapped = self.call_value(
                callback,
                this_arg,
                &[value, Value::Number(index as f64), Value::Object(object)],
            )?;
            // c. Perform ? TypedArraySetElement(result, 𝔽(k), mappedValue): the conversion of
            // the mapped value may run script, so it is kept across it.
            let mark = self.keep(mapped);
            let written = self.typed_array_element_set(result, index, mapped);
            self.release(mark);
            written?;
            // d. Set k to k + 1.
            index += 1;
        }
        // 8. Return result.
        Ok(())
    }
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made: `filter` and `map`, each of length 1, in this order.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, id) in [
        ("filter", MapFilterBuiltin::Filter),
        ("map", MapFilterBuiltin::Map),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            1,
            BuiltinId::TypedArray(TypedArrayBuiltin::MapFilter(id)),
        )?;
    }
    Ok(())
}
