//! `slice` and `subarray` of `%TypedArray.prototype%` (ECMA-262 23.2.3.27,
//! `#sec-%typedarray%.prototype.slice`, and 23.2.3.30, `#sec-%typedarray%.prototype.subarray`),
//! written by `story:typed-array-slice-and-subarray`. The functions are installed on
//! `%TypedArray.prototype%` by [`install`], `slice` then `subarray`, each of length 2.
//!
//! `slice` makes its result with TypedArraySpeciesCreate for the count, then copies: the bytes
//! when the source and the result have one element type (one step per 64 bytes through
//! [`Agent::copy_data_block_bytes`]), element by element otherwise (one step per element). The
//! clause's loop copies the bytes forward one by one, so a result that is a view of the source's
//! own buffer, behind the source, gets the first bytes repeated: that case is copied forward by
//! [`copy_bytes_forward`] and not by the `memmove` of the buffer. `subarray` allocates nothing
//! but what the species constructor makes. Both read the array again after the conversion of an
//! argument and after the species constructor, which run script and may detach, shrink or grow
//! the buffer, and hold the result across what follows. The hold of the result is a `keep` that
//! no test can show: the roots that hold the call (the activation's `this` and arguments) do not
//! hold the new result, but after the species constructor returns nothing in the copy runs script
//! or reaches a safe point; the `keep` stands for the day a safe point moves into the copy.

use swell_num::element::ElementType;

use super::TypedArrayBuiltin;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::array_buffer::BYTES_PER_STEP;
use crate::object::builtin_function::BuiltinId;
use crate::object::typed_array::TypedArray;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SliceSubarrayBuiltin {
    /// `%TypedArray%.prototype.slice ( start, end )` (23.2.3.27).
    Slice,
    /// `%TypedArray%.prototype.subarray ( start, end )` (23.2.3.30).
    Subarray,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file.
    pub(crate) fn run_slice_subarray_builtin(
        &mut self,
        id: SliceSubarrayBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let start = args.first().copied().unwrap_or(Value::Undefined);
        let end = args.get(1).copied().unwrap_or(Value::Undefined);
        match id {
            SliceSubarrayBuiltin::Slice => self.typed_array_slice(this, start, end),
            SliceSubarrayBuiltin::Subarray => self.typed_array_subarray(this, start, end),
        }
    }

    /// `%TypedArray%.prototype.slice ( start, end )` (`#sec-%typedarray%.prototype.slice`).
    fn typed_array_slice(&mut self, this: Value, start: Value, end: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. Let taRecord be ? ValidateTypedArray(O, seq-cst). `this`
        // is held by the activation.
        let witness = self.validate_typed_array(this)?;
        let object = witness.object;
        // 3. Let srcArrayLength be TypedArrayLength(taRecord).
        let length = witness.length();
        // 4. Let startIndex be ? ToClampedIndex(start, srcArrayLength). 5. If end is undefined,
        // let endIndex be srcArrayLength; else let endIndex be ? ToClampedIndex(end,
        // srcArrayLength).
        let start_index = self.relative_index(start, length, 0)?;
        let end_index = self.relative_index(end, length, length)?;
        // 6. Let countBytes be max(endIndex - startIndex, 0).
        let count = end_index.saturating_sub(start_index);
        // 7. Let A be ? TypedArraySpeciesCreate(O, « 𝔽(countBytes) »).
        let result = self.typed_array_species_create(object, &[Value::Number(count as f64)])?;
        // The result is new and no root holds it: hold it across what follows.
        let mark = self.keep(Value::Object(result));
        let copied = self.slice_copy(object, result, start_index, end_index);
        self.release(mark);
        copied?;
        // Return A, the last step.
        Ok(Value::Object(result))
    }

    /// Steps 8 to 14 of `slice`: the copy of the elements `start_index` to `end_index` of
    /// `object` into `result`, after the check of the bounds again.
    fn slice_copy(
        &mut self,
        object: ObjectRef,
        result: ObjectRef,
        start_index: usize,
        end_index: usize,
    ) -> Completion<()> {
        // 8. If countBytes > 0, then. The count is the one of step 6, from the lengths before
        // the conversions.
        if end_index <= start_index {
            return Ok(());
        }
        // a. Set taRecord to ? ValidateTypedArrayBounds(O, seq-cst). The array is read again:
        // the conversions and the species constructor may have changed the buffer.
        let witness = self.validate_typed_array(Value::Object(object))?;
        // b. Set endIndex to min(endIndex, TypedArrayLength(taRecord)). c. Set countBytes to
        // max(endIndex - startIndex, 0).
        let end_index = end_index.min(witness.length());
        let count = end_index.saturating_sub(start_index);
        let (Some(source), Some(target)) = (
            self.typed_array_record(object),
            self.typed_array_record(result),
        ) else {
            return Err(self.fault());
        };
        // d. Let srcType be TypedArrayElementType(O). e. Let targetType be
        // TypedArrayElementType(A).
        if source.element == target.element {
            // i. If srcType is targetType, then: the bytes are transferred as they are. The
            // source byte index is (startIndex × elementSize) + srcByteOffset, the target byte
            // index is A.[[ByteOffset]], and the loop runs countBytes × elementSize bytes.
            let size = source.element.size();
            let from = start_index
                .checked_mul(size)
                .and_then(|bytes| bytes.checked_add(source.byte_offset));
            let bytes = count.checked_mul(size);
            let (Some(from), Some(bytes)) = (from, bytes) else {
                return Err(self.fault());
            };
            return self.copy_slice_bytes(
                source.buffer,
                from,
                target.buffer,
                target.byte_offset,
                bytes,
            );
        }
        // Else (the types differ): let n be 0, let k be startIndex, and while k < endIndex, TypedArrayGetElement
        // then TypedArraySetElement of the element (a step charged before each one).
        for (written, read) in (start_index..end_index).enumerate() {
            self.charge_steps(1)?;
            if source.element.is_bigint() {
                // Both are 64-bit integers (the content types agree, step 4 of
                // TypedArraySpeciesCreate): the conversion of ToBigInt64 and ToBigUint64 keeps the
                // 64 bits, so the 8 bytes are written as they are, with no BigInt made.
                self.copy_element_bits(source, read, target, written)?;
            } else {
                let value = self.typed_array_element_get(object, read)?;
                self.typed_array_element_set(result, written, value)?;
            }
        }
        Ok(())
    }

    /// The element loop of `slice` (the branch of different types) for an element of 8 bytes of
    /// a BigInt array: the bytes of the element `read` of `source` are the bytes of the element
    /// `written` of `target`.
    fn copy_element_bits(
        &mut self,
        source: TypedArray,
        read: usize,
        target: TypedArray,
        written: usize,
    ) -> Completion<()> {
        let size = ElementType::BigInt64.size();
        let from = read
            .checked_mul(size)
            .and_then(|bytes| bytes.checked_add(source.byte_offset));
        let to = written
            .checked_mul(size)
            .and_then(|bytes| bytes.checked_add(target.byte_offset));
        let (Some(from), Some(to)) = (from, to) else {
            return Err(self.fault());
        };
        let mut raw = [0_u8; 8];
        let Some(bytes) = self.read_bytes(source.buffer, from, size) else {
            return Err(self.fault());
        };
        let whole = bytes.len() == raw.len();
        if whole {
            raw.copy_from_slice(bytes);
        }
        if !whole {
            return Err(self.fault());
        }
        if !self.write_bytes(target.buffer, to, &raw) {
            return Err(self.fault());
        }
        Ok(())
    }

    /// The byte copy of `slice` (the branch of equal types): `count` bytes from `from` of
    /// `source` to `to` of `target`, forward as the clause's loop goes. A copy that is a
    /// `memmove` gives the same bytes unless both are one buffer and the target starts inside the
    /// range read; that case is [`copy_bytes_forward`]. A target at the source (`to == from`,
    /// one buffer) copies a byte onto itself, which changes none, so the test is `to > from`.
    fn copy_slice_bytes(
        &mut self,
        source: ObjectRef,
        from: usize,
        target: ObjectRef,
        to: usize,
        count: usize,
    ) -> Completion<()> {
        let overlaps = source == target && to > from && to - from < count;
        if overlaps {
            return copy_bytes_forward(self, source, from, to, count);
        }
        self.copy_data_block_bytes(source, from, target, to, count)
    }

    /// `%TypedArray%.prototype.subarray ( start, end )` (`#sec-%typedarray%.prototype.subarray`).
    fn typed_array_subarray(&mut self, this: Value, start: Value, end: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. Perform ? RequireInternalSlot(O, [[TypedArrayName]]).
        let Value::Object(object) = this else {
            return Err(self.throw_error(ErrorKind::TypeError, "the value is not a TypedArray"));
        };
        let Some(array) = self.typed_array_record(object) else {
            return Err(self.throw_error(ErrorKind::TypeError, "the object is not a TypedArray"));
        };
        // 4. Let buffer be O.[[ViewedArrayBuffer]]. 5. Let srcRecord be
        // MakeTypedArrayWithBufferWitnessRecord(O, seq-cst). 6. If IsTypedArrayOutOfBounds(
        // srcRecord) is true, let srcLength be 0; 7. else let srcLength be
        // TypedArrayLength(srcRecord) (an array out of bounds has the length 0).
        let witness = self.make_typed_array_witness(object)?;
        let length = witness.length();
        // 8. Let startIndex be ? ToClampedIndex(start, srcLength).
        let start_index = self.relative_index(start, length, 0)?;
        // 9. Let elementSize be TypedArrayElementSize(O). 10. Let srcByteOffset be
        // O.[[ByteOffset]]. 11. Let beginByteOffset be srcByteOffset + (startIndex ×
        // elementSize).
        let begin = start_index
            .checked_mul(array.element.size())
            .and_then(|bytes| bytes.checked_add(array.byte_offset));
        let Some(begin) = begin else {
            return Err(self.fault());
        };
        let buffer = Value::Object(array.buffer);
        let begin = Value::Number(begin as f64);
        // 12. If O.[[ArrayLength]] is auto and end is undefined, then a. Let argumentsList be «
        // buffer, 𝔽(beginByteOffset) ».
        if array.array_length.is_none() && end == Value::Undefined {
            let result = self.typed_array_species_create(object, &[buffer, begin])?;
            return Ok(Value::Object(result));
        }
        // 13. Else, a. If end is undefined, let endIndex be srcLength; else let endIndex be ?
        // ToClampedIndex(end, srcLength). b. Let newLength be max(endIndex - startIndex, 0). c.
        // Let argumentsList be « buffer, 𝔽(beginByteOffset), 𝔽(newLength) ».
        let end_index = self.relative_index(end, length, length)?;
        let new_length = end_index.saturating_sub(start_index);
        // Return ? TypedArraySpeciesCreate(O, argumentsList). The arguments are held by the
        // call.
        let result = self.typed_array_species_create(
            object,
            &[buffer, begin, Value::Number(new_length as f64)],
        )?;
        Ok(Value::Object(result))
    }
}

/// Copy `count` bytes of `buffer` from `from` to `to`, `to` above `from` and below `from +
/// count`, forward, as the byte loop of `slice` does: each byte is read after the bytes before it
/// were written. The copy goes in chunks of `min(to - from, 64)` bytes, each by
/// [`Agent::copy_data_block_bytes`]: inside a chunk the range read and the range written do not
/// overlap (the chunk is no longer than the distance), so it equals the byte loop. Each chunk is
/// one call and one step: a step bounds at most 64 bytes moved by one call. At a distance of 64
/// or more that is one step per 64 bytes, as the other byte copies; at a smaller distance the
/// chunks are shorter and the copy charges more (at a distance of 1 one step a byte, the rate of
/// the element branch, whose step is two element helpers that each read the buffer's witness,
/// dearer than one call here), so that no step bounds more than one call.
fn copy_bytes_forward<H: Host>(
    agent: &mut Agent<H>,
    buffer: ObjectRef,
    from: usize,
    to: usize,
    count: usize,
) -> Completion<()> {
    // The caller has checked `to > from`; a distance of 0 would never end, so it counts as 1.
    let chunk = to.saturating_sub(from).clamp(1, BYTES_PER_STEP);
    let mut done = 0_usize;
    while done < count {
        let size = chunk.min(count - done);
        let (Some(read), Some(write)) = (from.checked_add(done), to.checked_add(done)) else {
            return Err(agent.fault());
        };
        agent.copy_data_block_bytes(buffer, read, buffer, write, size)?;
        done += size;
    }
    Ok(())
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made: `slice` then `subarray`, each of length 2.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, id) in [
        ("slice", SliceSubarrayBuiltin::Slice),
        ("subarray", SliceSubarrayBuiltin::Subarray),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            2,
            BuiltinId::TypedArray(TypedArrayBuiltin::from(id)),
        )?;
    }
    Ok(())
}
