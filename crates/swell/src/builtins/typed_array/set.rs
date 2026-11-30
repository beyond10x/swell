//! `set` of `%TypedArray.prototype%` (ECMA-262 23.2.3.26, `#sec-%typedarray%.prototype.set`)
//! with its two paths, SetTypedArrayFromArrayLike (`#sec-settypedarrayfromarraylike`) and
//! SetTypedArrayFromTypedArray (`#sec-settypedarrayfromtypedarray`). The function is installed
//! on `%TypedArray.prototype%` by [`install`].
//!
//! The array-like path converts and writes one element at a time, and the conversion can run
//! script (a `valueOf`, a getter of the source): each element is charged a step before it is
//! read, and the target is checked again by TypedArraySetElement after the conversion, so a
//! buffer that was detached, shrunk or grown is never read past its end. The typed array path
//! runs no script after its checks. It copies the bytes of a source of the same element type
//! (and of the two 64-bit integer types, whose bytes are the same), one step per 64 bytes, in
//! the way of `memmove`, which is what cloning the buffer of a source in the target's own
//! buffer comes to; a source of another type converts element by element, one step each, and
//! one in the target's own buffer is read into a list charged before it is made.

use super::TypedArrayBuiltin;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetBuiltin {
    /// `%TypedArray%.prototype.set ( source [ , offset ] )` (23.2.3.26).
    Set,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file. Named for the typed array: `run_set_builtin`
    /// is the one of the Set collection.
    pub(crate) fn run_typed_array_set_builtin(
        &mut self,
        id: SetBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            SetBuiltin::Set => self.typed_array_prototype_set(this, args),
        }
    }

    /// `%TypedArray%.prototype.set ( source [ , offset ] )` (`#sec-%typedarray%.prototype.set`).
    fn typed_array_prototype_set(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        let source = args.first().copied().unwrap_or(Value::Undefined);
        let offset = args.get(1).copied().unwrap_or(Value::Undefined);
        // 1. Let target be the this value. 2. Perform ? RequireInternalSlot(target,
        // [[TypedArrayName]]).
        let target = match this {
            Value::Object(object) if self.typed_array_record(object).is_some() => object,
            _ => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "TypedArray.prototype.set requires that 'this' be a TypedArray",
                ));
            }
        };
        // The target is the this value of the activation, which the collector reads; it is kept
        // as well, since the conversions below run script.
        let mark = self.keep(Value::Object(target));
        let answer = self.typed_array_set_steps(target, source, offset);
        self.release(mark);
        answer?;
        // 8. Return undefined.
        Ok(Value::Undefined)
    }

    /// Steps 4 to 7 of `set`.
    fn typed_array_set_steps(
        &mut self,
        target: ObjectRef,
        source: Value,
        offset: Value,
    ) -> Completion<()> {
        // 4. Let targetOffset be ? ToIntegerOrInfinity(offset). 5. If targetOffset < 0, throw a
        // RangeError exception.
        let target_offset = self.to_integer_or_infinity(offset)?;
        if target_offset < 0.0 {
            return Err(self.throw_error(ErrorKind::RangeError, "offset is out of bounds"));
        }
        // 6. If source is an Object that has a [[TypedArrayName]] internal slot, then perform ?
        // SetTypedArrayFromTypedArray(target, targetOffset, source). 7. Else, perform ?
        // SetTypedArrayFromArrayLike(target, targetOffset, source).
        match source {
            Value::Object(object) if self.typed_array_record(object).is_some() => {
                set_typed_array_from_typed_array(self, target, target_offset, object)
            }
            _ => set_typed_array_from_array_like(self, target, target_offset, source),
        }
    }
}

/// A target offset or a count that the checks of the caller keep at or below a length: the
/// integer as a `usize`.
fn index_of(value: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "an integer from 0 to a length, which the range checks of the caller give"
    )]
    let index = value as usize;
    index
}

/// SetTypedArrayFromArrayLike ( target, targetOffset, source ) (`#sec-settypedarrayfromarraylike`).
fn set_typed_array_from_array_like<H: Host>(
    agent: &mut Agent<H>,
    target: ObjectRef,
    target_offset: f64,
    source: Value,
) -> Completion<()> {
    // 1. Let targetRecord be ? ValidateTypedArrayBounds(target, seq-cst). 2. Let targetLength be
    // TypedArrayLength(targetRecord).
    let target_length = agent.validate_typed_array(Value::Object(target))?.length();
    // 3. Set source to ? ToObject(source). The new object is kept: a getter of the source runs
    // script.
    let source = agent.to_object(source)?;
    let mark = agent.keep(Value::Object(source));
    let done = copy_from_array_like(agent, target, target_offset, target_length, source);
    agent.release(mark);
    done
}

/// Steps 4 to 10 of SetTypedArrayFromArrayLike: `source` is kept by the caller.
fn copy_from_array_like<H: Host>(
    agent: &mut Agent<H>,
    target: ObjectRef,
    target_offset: f64,
    target_length: usize,
    source: ObjectRef,
) -> Completion<()> {
    // 4. Let sourceLength be ? LengthOfArrayLike(source).
    let source_length = agent.length_of_array_like(source)?;
    // 5. If targetOffset = +∞, throw a RangeError exception. 6. If sourceLength + targetOffset >
    // targetLength, throw a RangeError exception.
    if target_offset == f64::INFINITY || source_length + target_offset > target_length as f64 {
        return Err(agent.throw_error(ErrorKind::RangeError, "offset is out of bounds"));
    }
    // The sum is at most the length of the target, which is a usize.
    let base = index_of(target_offset);
    let count = index_of(source_length);
    // 7. Let k be 0. 8. Repeat, while k < sourceLength,
    for k in 0..count {
        // One step for the read of the element and one for its write, as the element loop of
        // the constructors charges them.
        agent.charge_steps(1)?;
        // a. Let propertyKey be ! ToString(𝔽(k)). b. Let value be ? Get(source, propertyKey).
        let key = agent.index_key(k as f64)?;
        let value = agent.get(source, key)?;
        agent.charge_steps(1)?;
        // c. Let targetIndex be 𝔽(targetOffset + k). d. Perform ? TypedArraySetElement(target,
        // targetIndex, value). The conversion of the value runs script: the value is kept, and
        // the target is looked at again after it.
        let mark = agent.keep(value);
        let set = agent.typed_array_element_set(target, base + k, value);
        agent.release(mark);
        set?;
    }
    // 9. Return unused.
    Ok(())
}

/// SetTypedArrayFromTypedArray ( target, targetOffset, source )
/// (`#sec-settypedarrayfromtypedarray`). No script runs between the checks and the copy: the
/// two witnesses stay current.
fn set_typed_array_from_typed_array<H: Host>(
    agent: &mut Agent<H>,
    target: ObjectRef,
    target_offset: f64,
    source: ObjectRef,
) -> Completion<()> {
    // 1. Let targetBuffer be target.[[ViewedArrayBuffer]]. 2. Let targetRecord be ?
    // ValidateTypedArrayBounds(target, seq-cst). 3. Let targetLength be
    // TypedArrayLength(targetRecord).
    let target_record = agent.validate_typed_array(Value::Object(target))?;
    let target_length = target_record.length();
    // 4. Let sourceBuffer be source.[[ViewedArrayBuffer]]. 5. Let sourceRecord be ?
    // ValidateTypedArrayBounds(source, seq-cst). 6. Let sourceLength be
    // TypedArrayLength(sourceRecord).
    let source_record = agent.validate_typed_array(Value::Object(source))?;
    let source_length = source_record.length();
    // 7 to 12. The element types, their sizes and the byte offsets.
    let (target_slots, source_slots) = (target_record.array, source_record.array);
    // 13. If targetOffset = +∞, throw a RangeError exception. 14. If sourceLength + targetOffset
    // > targetLength, throw a RangeError exception.
    if target_offset == f64::INFINITY || source_length as f64 + target_offset > target_length as f64
    {
        return Err(agent.throw_error(ErrorKind::RangeError, "offset is out of bounds"));
    }
    // 15. If target.[[ContentType]] is not source.[[ContentType]], throw a TypeError exception.
    if target_slots.element.is_bigint() != source_slots.element.is_bigint() {
        return Err(agent.throw_error(
            ErrorKind::TypeError,
            "cannot mix BigInt and other types, use explicit conversions",
        ));
    }
    // 18. Let targetByteIndex be (targetOffset × targetElementSize) + targetByteOffset. The
    // offset is at most the length of the target.
    let target_size = target_slots.element.size();
    let source_size = source_slots.element.size();
    let Some(target_byte_index) = index_of(target_offset)
        .checked_mul(target_size)
        .and_then(|bytes| bytes.checked_add(target_slots.byte_offset))
    else {
        return Err(agent.fault());
    };
    // 16. If source and target share a buffer, the spec reads from a clone of the source: the
    // byte copy below is overlap-safe and the list further down is read before it is written,
    // which come to the same. 20. If sourceType is targetType, transfer the bytes (the two
    // 64-bit integer types have one byte pattern, so their transfer is the same).
    let same_bytes =
        source_slots.element == target_slots.element || source_slots.element.is_bigint();
    if same_bytes {
        let Some(byte_count) = source_length.checked_mul(source_size) else {
            return Err(agent.fault());
        };
        // `copy_data_block_bytes` is overlap-safe, so a source in the target's own buffer needs
        // no clone, and it charges one step per 64 bytes.
        return agent.copy_data_block_bytes(
            source_slots.buffer,
            source_slots.byte_offset,
            target_slots.buffer,
            target_byte_index,
            byte_count,
        );
    }
    // 21. Else, convert element by element.
    let shared_buffer = source_slots.buffer == target_slots.buffer;
    let mut read = ElementCursor {
        buffer: source_slots.buffer,
        byte_index: source_slots.byte_offset,
        element: source_slots.element,
    };
    if shared_buffer && source_length > 0 {
        // The values are read before any is written: the ranges may overlap.
        let mut values = agent.new_charged_vec::<f64>(source_length)?;
        for _ in 0..source_length {
            agent.charge_steps(1)?;
            let number = read.next_number(agent)?;
            agent.push_vec(&mut values, number)?;
        }
        let mut write = target_byte_index;
        for &number in &values {
            agent.charge_steps(1)?;
            agent.set_value_in_buffer(
                target_slots.buffer,
                write,
                target_slots.element,
                Value::Number(number),
                true,
            )?;
            write += target_size;
        }
        return Ok(());
    }
    let mut write = target_byte_index;
    for _ in 0..source_length {
        agent.charge_steps(1)?;
        let number = read.next_number(agent)?;
        agent.set_value_in_buffer(
            target_slots.buffer,
            write,
            target_slots.element,
            Value::Number(number),
            true,
        )?;
        write += target_size;
    }
    Ok(())
}

/// The next element of a typed array's bytes, a Number: GetValueFromBuffer at a byte index that
/// moves by the element size.
struct ElementCursor {
    buffer: ObjectRef,
    byte_index: usize,
    element: swell_num::element::ElementType,
}

impl ElementCursor {
    /// The Number at the cursor, and the cursor moved on; a value that is no Number is a broken
    /// invariant (the content types matched).
    fn next_number<H: Host>(&mut self, agent: &mut Agent<H>) -> Completion<f64> {
        let value =
            agent.get_value_from_buffer(self.buffer, self.byte_index, self.element, true)?;
        self.byte_index += self.element.size();
        match value {
            Value::Number(number) => Ok(number),
            _ => Err(agent.fault()),
        }
    }
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made: `set`, of length 1.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    agent.define_builtin_method(
        making,
        target,
        "set",
        1,
        BuiltinId::TypedArray(TypedArrayBuiltin::Set(SetBuiltin::Set)),
    )?;
    Ok(())
}
