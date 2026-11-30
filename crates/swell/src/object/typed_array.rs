//! TypedArray exotic objects (ECMA-262 10.4.5, `#sec-typedarray-exotic-objects`), written by
//! `story:typed-array-ground`: the record of a TypedArray, its TypedArray With Buffer Witness
//! Record (`#sec-typedarray-with-buffer-witness-records`) with IsTypedArrayOutOfBounds,
//! TypedArrayLength and TypedArrayByteLength, IsValidIntegerIndex, TypedArrayGetElement and
//! TypedArraySetElement, and the eight internal methods of 10.4.5 over
//! CanonicalNumericIndexString.
//!
//! A TypedArray holds [[ViewedArrayBuffer]] (`buffer`), the element type, which stands for
//! [[TypedArrayName]] and [[ContentType]], [[ByteOffset]], [[ArrayLength]] and [[ByteLength]]
//! (`None` for the spec's `auto`). No slot changes after the object is made. Out of bounds is
//! derived, never stored: the witness reads the buffer's byte length now.
//!
//! No integer-indexed property is ever in the property list of a TypedArray: a canonical numeric
//! key is answered by the exotic methods and never reaches the ordinary ones, so the list holds
//! the other String keys and the Symbol keys.
//!
//! Each internal method charges one step. The element helpers charge nothing: they are called
//! inside loops that charge. A canonical numeric key is found without a String when the key is
//! an array index, and a key that no canonical numeric string can be (a first code unit that is
//! no digit, `-`, `I` or `N`, or more than 24 code units) is found without the computation of
//! `CanonicalNumericIndexString`.

use alloc::boxed::Box;

use swell_num::element::ElementType;

use super::property::{Descriptor, Key, Property};
use super::{KeyList, ObjectKind, ObjectRecord};
use crate::builtins::bigint::BigIntValue;
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{Host, Termination};
use crate::value::{ObjectRef, Value};

/// The most code units of a canonical numeric string: `-1.7976931348623157e+308`.
const LONGEST_NUMERIC_STRING: usize = 24;

/// A TypedArray (`#sec-properties-of-typedarray-instances`): the slots of 10.4.5.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TypedArray {
    /// [[ViewedArrayBuffer]].
    pub(crate) buffer: ObjectRef,
    /// [[TypedArrayName]] and [[ContentType]]: the element type names both.
    pub(crate) element: ElementType,
    /// [[ByteOffset]].
    pub(crate) byte_offset: usize,
    /// [[ArrayLength]]: `None` is the spec's `auto`, a length-tracking array.
    pub(crate) array_length: Option<usize>,
    /// [[ByteLength]]: `None` is the spec's `auto`.
    pub(crate) byte_length: Option<usize>,
}

impl TypedArray {
    /// Mark what the record keeps alive: the buffer.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.object(self.buffer);
    }

    /// The bytes of the box of the record, charged with the object.
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<TypedArray>()).unwrap_or(u64::MAX)
    }
}

/// A TypedArray With Buffer Witness Record (`#sec-typedarray-with-buffer-witness-records`):
/// the array, which no operation changes, and the byte length its buffer had when the record was
/// made (`None` for the spec's `detached`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TypedArrayWitness {
    /// [[Object]].
    pub(crate) object: ObjectRef,
    /// The slots of [[Object]], read when the record was made.
    pub(crate) array: TypedArray,
    /// [[CachedBufferByteLength]]: `None` for detached.
    pub(crate) cached_buffer_byte_length: Option<usize>,
}

impl TypedArrayWitness {
    /// IsTypedArrayOutOfBounds ( taRecord ) (`#sec-istypedarrayoutofbounds`).
    pub(crate) fn is_out_of_bounds(&self) -> bool {
        // 3. If IsDetachedBuffer(obj.[[ViewedArrayBuffer]]) is true, return true.
        let Some(buffer_byte_length) = self.cached_buffer_byte_length else {
            return true;
        };
        // 5. Let byteOffsetStart be obj.[[ByteOffset]]. 6. If obj.[[ArrayLength]] is auto, let
        // byteOffsetEnd be bufferByteLength; 7. else it is byteOffsetStart + [[ArrayLength]] ×
        // elementSize. A sum no usize holds is above the buffer's length.
        let start = self.array.byte_offset;
        let end = match self.array.array_length {
            None => Some(buffer_byte_length),
            Some(length) => length
                .checked_mul(self.array.element.size())
                .and_then(|bytes| start.checked_add(bytes)),
        };
        // 8. If byteOffsetStart > bufferByteLength or byteOffsetEnd > bufferByteLength, return
        // true. 9. Return false. (A 0-length array at the end of the buffer is in bounds.)
        match end {
            Some(end) => start > buffer_byte_length || end > buffer_byte_length,
            None => true,
        }
    }

    /// TypedArrayLength ( taRecord ) (`#sec-typedarraylength`). The caller has checked that the
    /// array is not out of bounds (step 1); one that is answers 0.
    pub(crate) fn length(&self) -> usize {
        if self.is_out_of_bounds() {
            return 0;
        }
        // 3. If obj.[[ArrayLength]] is not auto, return obj.[[ArrayLength]].
        if let Some(length) = self.array.array_length {
            return length;
        }
        // 7. Let byteLength be taRecord.[[CachedBufferByteLength]]. 9. Return floor((byteLength
        // - byteOffset) / elementSize).
        let buffer_byte_length = self.cached_buffer_byte_length.unwrap_or(0);
        buffer_byte_length.saturating_sub(self.array.byte_offset) / self.array.element.size()
    }

    /// TypedArrayByteLength ( taRecord ) (`#sec-typedarraybytelength`). The caller has checked
    /// that the array is not out of bounds (step 1); one that is answers 0.
    pub(crate) fn byte_length(&self) -> usize {
        if self.is_out_of_bounds() {
            return 0;
        }
        // 3. If obj.[[ByteLength]] is not auto, return obj.[[ByteLength]]. 4 to 6. Return
        // TypedArrayLength(taRecord) × elementSize, a multiple of the element size even when the
        // buffer was resized to another multiple.
        match self.array.byte_length {
            Some(bytes) => bytes,
            None => self.length().saturating_mul(self.array.element.size()),
        }
    }
}

impl<H: Host> Agent<H> {
    /// The slots of `object` when it is a TypedArray, that is, has a [[TypedArrayName]] internal
    /// slot; `None` for any other object.
    pub(crate) fn typed_array_record(&self, object: ObjectRef) -> Option<TypedArray> {
        match &self.heap.objects.get(object.handle).ok()?.kind {
            ObjectKind::TypedArray(array) => Some(**array),
            _ => None,
        }
    }

    /// The slots of `object`, which the caller has checked is a TypedArray: a handle that is not
    /// one is a broken invariant and ends the run in `Terminated(EngineFault)`.
    fn engine_typed_array(&mut self, object: ObjectRef) -> Completion<TypedArray> {
        match self.typed_array_record(object) {
            Some(array) => Ok(array),
            None => Err(self.fault()),
        }
    }

    /// The TypedArray exotic object of `array` with the prototype `prototype` (the allocation of
    /// TypedArrayCreate, `#sec-typedarraycreate`): the record is charged with the object; over
    /// the budget the run ends in `Terminated(MemoryBudget)`. The buffer is the caller's, and
    /// is kept alive by the new object.
    pub(crate) fn allocate_typed_array(
        &mut self,
        prototype: ObjectRef,
        array: TypedArray,
    ) -> Completion<ObjectRef> {
        let record = ObjectRecord::new(Some(prototype), ObjectKind::TypedArray(Box::new(array)));
        match self.heap.new_object(record, TypedArray::box_bytes()) {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// MakeTypedArrayWithBufferWitnessRecord ( obj, order ) (`#sec-maketypedarraywithbufferwitnessrecord`)
    /// for a buffer that is not shared: the byte length of the buffer now, `None` once detached.
    pub(crate) fn make_typed_array_witness(
        &mut self,
        object: ObjectRef,
    ) -> Completion<TypedArrayWitness> {
        let array = self.engine_typed_array(object)?;
        // 2. If IsDetachedBuffer(buffer) is true, let byteLength be detached. 3. Else, let
        // byteLength be ArrayBufferByteLength(buffer, order).
        let cached_buffer_byte_length = if self.is_detached_buffer(array.buffer)? {
            None
        } else {
            Some(self.array_buffer_byte_length(array.buffer)?)
        };
        Ok(TypedArrayWitness {
            object,
            array,
            cached_buffer_byte_length,
        })
    }

    /// IsTypedArrayFixedLength ( obj ) (`#sec-istypedarrayfixedlength`).
    pub(crate) fn is_typed_array_fixed_length(&mut self, object: ObjectRef) -> Completion<bool> {
        let array = self.engine_typed_array(object)?;
        // 1. If obj.[[ArrayLength]] is auto, return false.
        if array.array_length.is_none() {
            return Ok(false);
        }
        // 3. If IsFixedLengthArrayBuffer(buffer) is false and IsSharedArrayBuffer(buffer) is
        // false, return false. 4. Return true.
        if !self.is_fixed_length_array_buffer(array.buffer)?
            && !self.is_shared_array_buffer(array.buffer)
        {
            return Ok(false);
        }
        Ok(true)
    }

    /// IsValidIntegerIndex ( obj, index ) (`#sec-isvalidintegerindex`).
    pub(crate) fn is_valid_integer_index(
        &mut self,
        object: ObjectRef,
        index: f64,
    ) -> Completion<bool> {
        // 2. If index is not an integral Number, return false. 3. If index is -0 or less than
        // 0, return false.
        if !index.is_finite() || swell_num::fmath::trunc(index) != index || index.is_sign_negative()
        {
            return Ok(false);
        }
        // 1. If IsDetachedBuffer(obj.[[ViewedArrayBuffer]]) is true, return false. 4. Let
        // taRecord be MakeTypedArrayWithBufferWitnessRecord(obj, unordered). 5. If
        // IsTypedArrayOutOfBounds(taRecord) is true, return false. 6. Let length be
        // TypedArrayLength(taRecord). 7. If index ≥ length, return false.
        let witness = self.make_typed_array_witness(object)?;
        if witness.is_out_of_bounds() {
            return Ok(false);
        }
        // `length` fits a Number exactly: a byte length is below 2^53.
        Ok(index < witness.length() as f64)
    }

    /// The byte index in the buffer of the element `index`, which IsValidIntegerIndex has
    /// accepted: (index × elementSize) + offset.
    fn element_byte_index(&mut self, array: TypedArray, index: f64) -> Completion<usize> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an integral index from 0 below the length of the array"
        )]
        let index = index as usize;
        index
            .checked_mul(array.element.size())
            .and_then(|bytes| bytes.checked_add(array.byte_offset))
            .ok_or_else(|| self.fault())
    }

    /// TypedArrayGetElement ( obj, index ) (`#sec-typedarraygetelement`): `undefined` for an
    /// index that is not valid. A BigInt element makes a BigInt, which is charged.
    pub(crate) fn typed_array_get_element(
        &mut self,
        object: ObjectRef,
        index: f64,
    ) -> Completion<Value> {
        // 1. If IsValidIntegerIndex(obj, index) is false, return undefined.
        if !self.is_valid_integer_index(object, index)? {
            return Ok(Value::Undefined);
        }
        // 2 to 6. Return GetValueFromBuffer(obj.[[ViewedArrayBuffer]], byteIndexInBuffer,
        // elementType, true, unordered).
        let array = self.engine_typed_array(object)?;
        let byte_index = self.element_byte_index(array, index)?;
        self.get_value_from_buffer(array.buffer, byte_index, array.element, true)
    }

    /// TypedArraySetElement ( obj, index, value ) (`#sec-typedarraysetelement`): the conversion
    /// of `value` runs first and may run script, so `object` and `value` are held by the caller;
    /// the index is checked after it.
    pub(crate) fn typed_array_set_element(
        &mut self,
        object: ObjectRef,
        index: f64,
        value: Value,
    ) -> Completion<()> {
        let array = self.engine_typed_array(object)?;
        // 1. If obj.[[ContentType]] is bigint, let number be ? ToBigInt(value). 2. Else, let
        // number be ? ToNumber(value). The BigInt is used before any code can run. A BigInt
        // made of a Boolean or a String has no record (`to_bigint_value`): a loop over the
        // elements runs no collection, and a record for each element would pile up.
        if array.element.is_bigint() {
            let bigint = self.to_bigint_value(value)?;
            // 3. If IsValidIntegerIndex(obj, index) is true, then perform SetValueInBuffer(...).
            if self.is_valid_integer_index(object, index)? {
                let byte_index = self.element_byte_index(array, index)?;
                match bigint {
                    BigIntValue::Record(record) => self.set_value_in_buffer(
                        array.buffer,
                        byte_index,
                        array.element,
                        Value::BigInt(record),
                        true,
                    )?,
                    BigIntValue::Owned(owned) => self.set_bigint_value_in_buffer(
                        array.buffer,
                        byte_index,
                        array.element,
                        &owned,
                        true,
                    )?,
                }
            }
            return Ok(());
        }
        let number = Value::Number(self.to_number(value)?);
        if self.is_valid_integer_index(object, index)? {
            let byte_index = self.element_byte_index(array, index)?;
            self.set_value_in_buffer(array.buffer, byte_index, array.element, number, true)?;
        }
        Ok(())
    }

    /// CanonicalNumericIndexString ( propertyKey ) for a property key: `Some(n)` when the key is a
    /// canonical numeric string, `None` for the rest and for a Symbol.
    fn numeric_index_of_key(&mut self, key: Key) -> Completion<Option<f64>> {
        match key {
            // The canonical decimal form of an integer, which is its own ToString.
            Key::Index(index) => Ok(Some(f64::from(index))),
            Key::Symbol(_) => Ok(None),
            Key::String(string) => {
                let length = self.string_length(string)?;
                if length == 0 || length > LONGEST_NUMERIC_STRING {
                    return Ok(None);
                }
                let first = self.code_unit_at(string, 0)?;
                // A digit, `-`, `I` (Infinity) or `N` (NaN).
                let may_be_numeric =
                    first.is_some_and(|unit| matches!(unit, 0x30..=0x39 | 0x2d | 0x49 | 0x4e));
                if !may_be_numeric {
                    return Ok(None);
                }
                self.canonical_numeric_index_string(string)
            }
        }
    }

    /// [[PreventExtensions]] ( ) of a TypedArray (`#sec-typedarray-preventextensions`): false
    /// unless the array has a fixed length, then OrdinaryPreventExtensions.
    pub(crate) fn typed_array_prevent_extensions(&mut self, object: ObjectRef) -> Completion<bool> {
        self.charge_steps(1)?;
        // 2. If IsTypedArrayFixedLength(obj) is false, return false.
        if !self.is_typed_array_fixed_length(object)? {
            return Ok(false);
        }
        // 3. Return OrdinaryPreventExtensions(obj).
        self.ordinary_prevent_extensions(object)
    }

    /// [[GetOwnProperty]] ( propertyKey ) of a TypedArray (`#sec-typedarray-getownproperty`).
    pub(crate) fn typed_array_get_own_property(
        &mut self,
        object: ObjectRef,
        key: Key,
    ) -> Completion<Option<Property>> {
        self.charge_steps(1)?;
        // 1. If propertyKey is a String, then a. Let numericIndex be
        // CanonicalNumericIndexString(propertyKey). b. If numericIndex is not undefined, then
        // i. Let value be TypedArrayGetElement(O, numericIndex). ii. If value is undefined,
        // return undefined. iii. Return { [[Value]]: value, [[Writable]]: true, [[Enumerable]]:
        // true, [[Configurable]]: true }.
        if let Some(index) = self.numeric_index_of_key(key)? {
            let value = self.typed_array_get_element(object, index)?;
            if value == Value::Undefined {
                return Ok(None);
            }
            return Ok(Some(Property::data(value, true, true, true)));
        }
        // 2. Return OrdinaryGetOwnProperty(O, propertyKey).
        self.ordinary_get_own_property(object, key)
    }

    /// [[HasProperty]] ( propertyKey ) of a TypedArray (`#sec-typedarray-hasproperty`).
    pub(crate) fn typed_array_has_property(
        &mut self,
        object: ObjectRef,
        key: Key,
    ) -> Completion<bool> {
        self.charge_steps(1)?;
        // 1.b. If numericIndex is not undefined, return IsValidIntegerIndex(O, numericIndex).
        if let Some(index) = self.numeric_index_of_key(key)? {
            return self.is_valid_integer_index(object, index);
        }
        // 2. Return ? OrdinaryHasProperty(O, propertyKey).
        self.ordinary_has_property(object, key)
    }

    /// [[DefineOwnProperty]] ( propertyKey, Desc ) of a TypedArray
    /// (`#sec-typedarray-defineownproperty`).
    pub(crate) fn typed_array_define_own_property(
        &mut self,
        object: ObjectRef,
        key: Key,
        descriptor: Descriptor,
    ) -> Completion<bool> {
        self.charge_steps(1)?;
        if let Some(index) = self.numeric_index_of_key(key)? {
            // 1.b.i. If IsValidIntegerIndex(O, numericIndex) is false, return false.
            if !self.is_valid_integer_index(object, index)? {
                return Ok(false);
            }
            // ii. If Desc has a [[Configurable]] field and Desc.[[Configurable]] is false,
            // return false. iii. If Desc has an [[Enumerable]] field and Desc.[[Enumerable]] is
            // false, return false. iv. If IsAccessorDescriptor(Desc) is true, return false. v.
            // If Desc has a [[Writable]] field and Desc.[[Writable]] is false, return false.
            if descriptor.configurable == Some(false)
                || descriptor.enumerable == Some(false)
                || descriptor.is_accessor()
                || descriptor.writable == Some(false)
            {
                return Ok(false);
            }
            // vi. If Desc has a [[Value]] field, perform ? TypedArraySetElement(O,
            // numericIndex, Desc.[[Value]]). vii. Return true.
            if let Some(value) = descriptor.value {
                self.typed_array_set_element(object, index, value)?;
            }
            return Ok(true);
        }
        // 2. Return ! OrdinaryDefineOwnProperty(O, P, Desc).
        self.ordinary_define_own_property(object, key, descriptor)
    }

    /// [[Get]] ( propertyKey, Receiver ) of a TypedArray (`#sec-typedarray-get`).
    pub(crate) fn typed_array_get(
        &mut self,
        object: ObjectRef,
        key: Key,
        receiver: Value,
    ) -> Completion<Value> {
        self.charge_steps(1)?;
        // 1.b.i. Return TypedArrayGetElement(O, numericIndex).
        if let Some(index) = self.numeric_index_of_key(key)? {
            return self.typed_array_get_element(object, index);
        }
        // 2. Return ? OrdinaryGet(O, P, Receiver).
        self.ordinary_get(object, key, receiver)
    }

    /// [[Set]] ( propertyKey, V, Receiver ) of a TypedArray (`#sec-typedarray-set`).
    pub(crate) fn typed_array_set(
        &mut self,
        object: ObjectRef,
        key: Key,
        value: Value,
        receiver: Value,
    ) -> Completion<bool> {
        self.charge_steps(1)?;
        if let Some(index) = self.numeric_index_of_key(key)? {
            // 1.b.i. If SameValue(O, Receiver) is true, then 1. Perform ?
            // TypedArraySetElement(O, numericIndex, V). 2. Return true.
            if receiver == Value::Object(object) {
                self.typed_array_set_element(object, index, value)?;
                return Ok(true);
            }
            // ii. If IsValidIntegerIndex(O, numericIndex) is false, return true.
            if !self.is_valid_integer_index(object, index)? {
                return Ok(true);
            }
        }
        // 2. Return ? OrdinarySet(O, P, V, Receiver).
        self.ordinary_set(object, key, value, receiver)
    }

    /// [[Delete]] ( propertyKey ) of a TypedArray (`#sec-typedarray-delete`).
    pub(crate) fn typed_array_delete(&mut self, object: ObjectRef, key: Key) -> Completion<bool> {
        self.charge_steps(1)?;
        // 1.b.i. If IsValidIntegerIndex(O, numericIndex) is false, return true. ii. Return
        // false.
        if let Some(index) = self.numeric_index_of_key(key)? {
            return Ok(!self.is_valid_integer_index(object, index)?);
        }
        // 2. Return ! OrdinaryDelete(O, P).
        self.ordinary_delete(object, key)
    }

    /// [[OwnPropertyKeys]] ( ) of a TypedArray (`#sec-typedarray-ownpropertykeys`): a step per
    /// key, counted from the length of the array and of the property list before anything is
    /// allocated, then the list's bytes before it is reserved (`object/mod.rs`).
    ///
    /// An index key is a `u32` ([`Key::Index`]), so the list can name at most the 2^32 - 1
    /// indices below `u32::MAX`. No limit of the engine keeps a typed array's length under 2^32:
    /// the buffer's byte length is capped at 2^53 - 1 (`MAX_BYTE_LENGTH` in
    /// `object/array_buffer.rs`) and the host sets the memory budget. A length of 2^32 or more
    /// ends the run in `Terminated(EngineFault)` before anything is charged, never in a list
    /// that names too few indices.
    pub(crate) fn typed_array_own_property_keys(
        &mut self,
        object: ObjectRef,
    ) -> Completion<KeyList> {
        // 1. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(O, seq-cst). 3. If
        // IsTypedArrayOutOfBounds(taRecord) is false, then a. Let length be
        // TypedArrayLength(taRecord).
        let witness = self.make_typed_array_witness(object)?;
        let length = witness.length();
        let Ok(to) = u32::try_from(length) else {
            return Err(self.fault());
        };
        let listed = self.engine_object(object)?.properties.len();
        let count = length.saturating_add(listed);
        self.charge_steps(u64::try_from(count).unwrap_or(u64::MAX))?;
        // 3.b. For each integer i such that 0 ≤ i < length, in ascending order, append !
        // ToString(𝔽(i)) to keys. 4 and 5. The String keys that are not integer indices, then
        // the Symbol keys, each in creation order.
        self.own_key_list(count, |agent, keys| {
            keys.extend((0..to).map(Key::Index));
            agent.push_own_keys(object, 0, keys)
        })
    }
}
