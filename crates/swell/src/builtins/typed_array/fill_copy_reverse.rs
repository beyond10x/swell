//! `copyWithin`, `fill` and `reverse` of `%TypedArray.prototype%` (ECMA-262 23.2.3.6, 23.2.3.9 and
//! 23.2.3.25, `#sec-%typedarray%.prototype.copywithin`, `#sec-%typedarray%.prototype.fill` and
//! `#sec-%typedarray%.prototype.reverse`), written by `story:typed-array-fill-copywithin-reverse`.
//! The functions are installed on `%TypedArray.prototype%` by [`install`].
//!
//! The three methods change a typed array in place without a callback. A conversion of an
//! argument (ToNumber, ToBigInt, ToIntegerOrInfinity) runs script, which can detach the buffer,
//! shrink it or grow it, so each method reads the length again with ValidateTypedArrayBounds
//! after its conversions, as the clauses say, and no index is read past the buffer.
//!
//! The steps: `fill` charges one step for each element it writes and `reverse` one for each pair
//! it swaps, each before the bytes are touched; `copyWithin` moves its bytes with
//! [`Agent::copy_data_block_bytes`], which charges one step for each 64 bytes and moves them
//! as `memmove` does.
//!
//! The array is kept for the length of the steps; the activation of the call already holds `this`
//! and the arguments across the conversions, so no test can turn that keep red, and it stands for
//! the day a safe point moves.

use swell_num::element::{ElementType, encode_bigint, encode_number};

use super::TypedArrayBuiltin;
use crate::builtins::object::argument;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::BuiltinId;
use crate::object::typed_array::TypedArrayWitness;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The most bytes of an element: a 64-bit integer or a Float64.
const MOST_ELEMENT_BYTES: usize = 8;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FillCopyReverseBuiltin {
    /// `%TypedArray%.prototype.copyWithin ( target, start [ , end ] )` (23.2.3.6).
    CopyWithin,
    /// `%TypedArray%.prototype.fill ( value [ , start [ , end ] ] )` (23.2.3.9).
    Fill,
    /// `%TypedArray%.prototype.reverse ( )` (23.2.3.25).
    Reverse,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file.
    pub(crate) fn run_fill_copy_reverse_builtin(
        &mut self,
        id: FillCopyReverseBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        let witness = self.validate_typed_array(this)?;
        // The array is held while the steps run script. The activation of the call already holds
        // `this` and the arguments, so no test can turn this keep red; it stands for the day a
        // safe point moves.
        let mark = self.keep(Value::Object(witness.object));
        let answer = match id {
            FillCopyReverseBuiltin::CopyWithin => copy_within_steps(self, witness, args),
            FillCopyReverseBuiltin::Fill => fill_steps(self, witness, args),
            FillCopyReverseBuiltin::Reverse => reverse_steps(self, witness),
        };
        self.release(mark);
        answer
    }
}

/// Steps 3 to 21 of `copyWithin` (`#sec-%typedarray%.prototype.copywithin`) after the validation
/// of the this value.
fn copy_within_steps<H: Host>(
    agent: &mut Agent<H>,
    witness: TypedArrayWitness,
    args: &[Value],
) -> Completion<Value> {
    let object = witness.object;
    // 3. Let length be TypedArrayLength(taRecord).
    let length = witness.length();
    // 4. Let targetIndex be ? ToClampedIndex(target, length). 5. Let startIndex be ?
    // ToClampedIndex(start, length). 6. If end is undefined, let endIndex be length; else let
    // endIndex be ? ToClampedIndex(end, length).
    let target_index = agent.relative_index(argument(args, 0), length, 0)?;
    let start_index = agent.relative_index(argument(args, 1), length, 0)?;
    let end_index = agent.relative_index(argument(args, 2), length, length)?;
    // 7. Let count be min(endIndex - startIndex, length - targetIndex).
    let count = end_index
        .saturating_sub(start_index)
        .min(length - target_index);
    // 8. If count > 0, then
    if count > 0 {
        // b. Let buffer be obj.[[ViewedArrayBuffer]]. c. Set taRecord to ?
        // ValidateTypedArrayBounds(obj, seq-cst). d. Set length to TypedArrayLength(taRecord).
        let witness = agent.validate_typed_array(Value::Object(object))?;
        let length = witness.length();
        // f. Set count to min(count, length - startIndex, length - targetIndex): the side effects
        // may have reduced the size of obj, and the longest prefix that is still there is moved.
        let count = count
            .min(length.saturating_sub(start_index))
            .min(length.saturating_sub(target_index));
        // g to j. Let elementSize be TypedArrayElementSize(obj); let byteOffset be
        // obj.[[ByteOffset]]; let toByteIndex be (targetIndex × elementSize) + byteOffset; let
        // fromByteIndex be (startIndex × elementSize) + byteOffset; let countBytes be count ×
        // elementSize. The array is in bounds, so none of the products leaves the buffer.
        let size = witness.array.element.size();
        let offset = witness.array.byte_offset;
        // Unreachable by any script: the indices are at most `length`, the array is in bounds,
        // so `length × size + offset` is at most the length of the buffer and the products and
        // sums here neither saturate nor overflow; the fault guards a broken invariant.
        let to_byte = offset.checked_add(target_index.saturating_mul(size));
        let from_byte = offset.checked_add(start_index.saturating_mul(size));
        let (Some(to_byte), Some(from_byte)) = (to_byte, from_byte) else {
            return Err(agent.fault());
        };
        let count_bytes = count.saturating_mul(size);
        // 8.l to p: the bytes move forward or backward as `memmove` does, one step for each 64.
        if count_bytes > 0 {
            agent.copy_data_block_bytes(
                witness.array.buffer,
                from_byte,
                witness.array.buffer,
                to_byte,
                count_bytes,
            )?;
        }
    }
    // 9. Return obj.
    Ok(Value::Object(object))
}

/// The bytes of `value` as an element of `element`, little-endian, after the conversion of 3 and
/// 4 of `fill`: ToBigInt for a BigInt array, ToNumber for the others. The value is encoded
/// before any other code can run, so no BigInt is held across a call.
fn converted_element<H: Host>(
    agent: &mut Agent<H>,
    element: ElementType,
    value: Value,
) -> Completion<[u8; MOST_ELEMENT_BYTES]> {
    let mut raw = [0_u8; MOST_ELEMENT_BYTES];
    let encoded = if element.is_bigint() {
        // 4. If obj.[[ContentType]] is bigint, set value to ? ToBigInt(value).
        let bigint = agent.to_bigint(value)?;
        match agent.heap.bigint(bigint) {
            Ok(number) => encode_bigint(element, number, true, &mut raw),
            Err(_) => None,
        }
    } else {
        // 5. Else, set value to ? ToNumber(value).
        let number = agent.to_number(value)?;
        encode_number(element, number, true, &mut raw)
    };
    match encoded {
        Some(()) => Ok(raw),
        None => Err(agent.fault()),
    }
}

/// Steps 3 to 14 of `fill` (`#sec-%typedarray%.prototype.fill`) after the validation of the
/// this value.
fn fill_steps<H: Host>(
    agent: &mut Agent<H>,
    witness: TypedArrayWitness,
    args: &[Value],
) -> Completion<Value> {
    let object = witness.object;
    let element = witness.array.element;
    // 3. Let length be TypedArrayLength(taRecord).
    let length = witness.length();
    // 4, 5. The value, converted once; its bytes are written to every element.
    let raw = converted_element(agent, element, argument(args, 0))?;
    // 6. Let startIndex be ? ToClampedIndex(start, length). 7. If end is undefined, let endIndex
    // be length; else let endIndex be ? ToClampedIndex(end, length).
    let start_index = agent.relative_index(argument(args, 1), length, 0)?;
    let end_index = agent.relative_index(argument(args, 2), length, length)?;
    // 8. Set taRecord to ? ValidateTypedArrayBounds(obj, seq-cst). 9. Set length to
    // TypedArrayLength(taRecord). 10. Set endIndex to min(endIndex, length).
    let witness = agent.validate_typed_array(Value::Object(object))?;
    let end_index = end_index.min(witness.length());
    let size = element.size();
    let Some(bytes) = raw.get(..size) else {
        return Err(agent.fault());
    };
    // 11. Let k be startIndex. 12. Repeat, while k < endIndex: perform ! TypedArraySetElement(obj,
    // 𝔽(k), value). The value is a Number or a BigInt already, so the set converts nothing and
    // no script runs: the array stays in bounds. One step is charged for each element.
    let mut index = start_index;
    while index < end_index {
        agent.charge_steps(1)?;
        // Unreachable by any script: the array is in bounds and no script ran since, so the sum
        // is at most the length of the buffer; the fault guards a broken invariant.
        let written = index
            .checked_mul(size)
            .and_then(|bytes_in| bytes_in.checked_add(witness.array.byte_offset))
            .is_some_and(|byte_index| agent.write_bytes(witness.array.buffer, byte_index, bytes));
        if !written {
            return Err(agent.fault());
        }
        index += 1;
    }
    // 13. Return obj.
    Ok(Value::Object(object))
}

/// Steps 3 to 7 of `reverse` (`#sec-%typedarray%.prototype.reverse`) after the validation of the
/// this value. The elements are swapped as bytes, which is what TypedArrayGetElement and
/// TypedArraySetElement of the same type come to; no script runs, so the array stays in bounds.
/// One step is charged for each pair.
fn reverse_steps<H: Host>(agent: &mut Agent<H>, witness: TypedArrayWitness) -> Completion<Value> {
    let object = witness.object;
    let buffer = witness.array.buffer;
    let size = witness.array.element.size();
    let offset = witness.array.byte_offset;
    // 3. Let length be TypedArrayLength(taRecord). 4. Let middle be floor(length / 2). 5. Let
    // lower be 0.
    let length = witness.length();
    let middle = length / 2;
    // 6. Repeat, while lower ≠ middle: let upper be length - lower - 1, swap the elements at
    // lower and upper, and set lower to lower + 1.
    for lower in 0..middle {
        agent.charge_steps(1)?;
        let upper = length - lower - 1;
        // Unreachable by any script: the array is in bounds and no script ran since, so every
        // product and sum below is at most the length of the buffer; the fault guards a broken
        // invariant.
        let low_at = lower
            .checked_mul(size)
            .and_then(|at| at.checked_add(offset));
        let high_at = upper
            .checked_mul(size)
            .and_then(|at| at.checked_add(offset));
        let (Some(low_at), Some(high_at)) = (low_at, high_at) else {
            return Err(agent.fault());
        };
        let mut low = [0_u8; MOST_ELEMENT_BYTES];
        let mut high = [0_u8; MOST_ELEMENT_BYTES];
        let read = (
            agent.read_bytes(buffer, low_at, size),
            agent.read_bytes(buffer, high_at, size),
        );
        let (Some(from_low), Some(from_high)) = read else {
            return Err(agent.fault());
        };
        let (Some(low), Some(high)) = (low.get_mut(..size), high.get_mut(..size)) else {
            return Err(agent.fault());
        };
        low.copy_from_slice(from_low);
        high.copy_from_slice(from_high);
        if !(agent.write_bytes(buffer, low_at, high) && agent.write_bytes(buffer, high_at, low)) {
            return Err(agent.fault());
        }
    }
    // 7. Return obj.
    Ok(Value::Object(object))
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made, in the order `copyWithin`, `fill`, `reverse`.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, length, id) in [
        ("copyWithin", 2, FillCopyReverseBuiltin::CopyWithin),
        ("fill", 1, FillCopyReverseBuiltin::Fill),
        ("reverse", 0, FillCopyReverseBuiltin::Reverse),
    ] {
        let id = BuiltinId::TypedArray(TypedArrayBuiltin::FillCopyReverse(id));
        agent.define_builtin_method(making, target, name, length, id)?;
    }
    Ok(())
}
