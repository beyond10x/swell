//! The TypedArray constructors (ECMA-262 23.2.5, `#sec-typedarray-constructors`): `TypedArray (
//! ...args )` (`#sec-typedarray`) with its five argument forms, AllocateTypedArray
//! (`#sec-allocatetypedarray`), InitializeTypedArrayFromTypedArray, ...FromArrayBuffer,
//! ...FromElements (`#sec-initializetypedarrayfromtypedarray`,
//! `#sec-initializetypedarrayfromarraybuffer`, `#sec-initializetypedarrayfromlist`,
//! `#sec-initializetypedarrayfromarraylike`) and AllocateTypedArrayBuffer
//! (`#sec-allocatetypedarraybuffer`).
//!
//! The spec makes the object first, with no buffer, and the Initialize operations then set its
//! slots; no code can reach the object before it is answered, so here the prototype is read
//! first (AllocateTypedArray, step 1, where the spec reads it, kept while code runs) and the
//! object is made when its buffer and its layout are known. A buffer is made by
//! [`Agent::allocate_array_buffer`], which charges a step per 64 bytes and answers a
//! `RangeError` where the budget or the allocator refuses it (HOST-232); the copy loops charge a
//! step per element.

use swell_num::element::{ElementType, decode_number, encode_number};

use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::property::Key;
use crate::object::typed_array::TypedArray;
use crate::ops::iteration::IteratorRecord;
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Value};

impl<H: Host> Agent<H> {
    /// `TypedArray ( ...args )` (`#sec-typedarray`) of the constructor of `element`.
    pub(super) fn typed_array_constructor(
        &mut self,
        element: ElementType,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is undefined, throw a TypeError exception.
        let Some(new_target) = new_target else {
            let message = alloc::format!("Constructor {} requires 'new'", element.name());
            return Err(self.throw_error(ErrorKind::TypeError, &message));
        };
        // 3. Let proto be "%TypedArray.prototype%": the prototype of the constructor.
        let default = Intrinsic::TypedArrayConstructorPrototype(element);
        let object = match args.first().copied() {
            // 5. If numberOfArgs = 0, return ? AllocateTypedArray(constructorName, NewTarget,
            // proto, 0).
            None => {
                let prototype = self.get_prototype_from_constructor(new_target, default)?;
                self.typed_array_with_length(element, prototype, 0)?
            }
            // 7. If firstArgument is an Object, then a. Let O be ?
            // AllocateTypedArray(constructorName, NewTarget, proto). The prototype is kept
            // while the rest runs.
            Some(Value::Object(first)) => {
                let prototype = self.get_prototype_from_constructor(new_target, default)?;
                let mark = self.keep(Value::Object(prototype));
                let made = self.typed_array_from_object(element, prototype, first, args);
                self.release(mark);
                made?
            }
            // 8. Else, a. Let elementLength be ? ToIndex(firstArgument). b. Return ?
            // AllocateTypedArray(constructorName, NewTarget, proto, elementLength).
            Some(first) => {
                let length = self.to_index(first)?;
                let prototype = self.get_prototype_from_constructor(new_target, default)?;
                self.typed_array_with_length(element, prototype, length)?
            }
        };
        Ok(Value::Object(object))
    }

    /// Step 7 of `TypedArray ( ...args )` after AllocateTypedArray: the object `first`, whose
    /// kind picks the Initialize operation. `first` is an argument of the activation, and the
    /// caller keeps `prototype`; what is kept here is released by the caller.
    fn typed_array_from_object(
        &mut self,
        element: ElementType,
        prototype: ObjectRef,
        first: ObjectRef,
        args: &[Value],
    ) -> Completion<ObjectRef> {
        // b. If firstArgument has a [[TypedArrayName]] internal slot, then i. Perform ?
        // InitializeTypedArrayFromTypedArray(O, firstArgument).
        if self.typed_array_record(first).is_some() {
            return self.typed_array_from_typed_array(element, prototype, first);
        }
        // c. Else if firstArgument has an [[ArrayBufferData]] internal slot, then i. If
        // numberOfArgs > 1, let byteOffset be args[1]; else let byteOffset be undefined. ii. If
        // numberOfArgs > 2, let length be args[2]; else let length be undefined.
        if self.array_buffer_ref(first).is_some() {
            let byte_offset = args.get(1).copied().unwrap_or(Value::Undefined);
            let length = args.get(2).copied().unwrap_or(Value::Undefined);
            return self.typed_array_from_array_buffer(
                element,
                prototype,
                first,
                byte_offset,
                length,
            );
        }
        // d. Else, perform ? InitializeTypedArrayFromElements(O, firstArgument).
        self.typed_array_from_elements(element, prototype, first)
    }

    /// AllocateTypedArrayBuffer ( obj, length ) (`#sec-allocatetypedarraybuffer`), step 3, for a
    /// buffer of `byte_length` bytes: ? AllocateArrayBuffer(%ArrayBuffer%, byteLength).
    fn allocate_typed_array_buffer(&mut self, byte_length: u64) -> Completion<ObjectRef> {
        let constructor = self.current_intrinsic(Intrinsic::ArrayBuffer)?;
        self.allocate_array_buffer(constructor, byte_length, None)
    }

    /// The `RangeError` of a length, an offset or a byte length no `usize` holds.
    fn typed_array_too_long<T>(&mut self) -> Completion<T> {
        Err(self.throw_error(
            ErrorKind::RangeError,
            "the length of the typed array is out of range",
        ))
    }

    /// AllocateTypedArray ( constructorName, newTarget, defaultProto, length )
    /// (`#sec-allocatetypedarray`) with a length: a TypedArray of `element` over a new buffer of
    /// `length` elements, AllocateTypedArrayBuffer (`#sec-allocatetypedarraybuffer`): byteLength
    /// is elementSize × length; ArrayLength is `length`, ByteLength the byte length and
    /// ByteOffset 0. `prototype` is the one the caller read from NewTarget.
    fn typed_array_with_length(
        &mut self,
        element: ElementType,
        prototype: ObjectRef,
        length: u64,
    ) -> Completion<ObjectRef> {
        let size = u64::try_from(element.size()).unwrap_or(8);
        let Some(byte_length) = length.checked_mul(size) else {
            return self.typed_array_too_long();
        };
        let buffer = self.allocate_typed_array_buffer(byte_length)?;
        let (Ok(array_length), Ok(byte_length)) =
            (usize::try_from(length), usize::try_from(byte_length))
        else {
            return self.typed_array_too_long();
        };
        self.allocate_typed_array(
            prototype,
            TypedArray {
                buffer,
                element,
                byte_offset: 0,
                array_length: Some(array_length),
                byte_length: Some(byte_length),
            },
        )
    }

    /// InitializeTypedArrayFromTypedArray ( obj, sourceArray )
    /// (`#sec-initializetypedarrayfromtypedarray`): a new buffer of `source`'s elements
    /// converted to `element`, a step per element charged before it is converted; the buffer of
    /// a source of the same type is cloned (CloneArrayBuffer, `#sec-clonearraybuffer`).
    fn typed_array_from_typed_array(
        &mut self,
        element: ElementType,
        prototype: ObjectRef,
        source: ObjectRef,
    ) -> Completion<ObjectRef> {
        // 7. Let sourceRecord be ? ValidateTypedArrayBounds(sourceArray, seq-cst). 8. Let
        // elementLength be TypedArrayLength(sourceRecord). 9. Let byteLength be elementSize ×
        // elementLength.
        let witness = self.validate_typed_array(Value::Object(source))?;
        let from = witness.array;
        let length = witness.length();
        let Some(byte_length) = length.checked_mul(element.size()) else {
            return self.typed_array_too_long();
        };
        let wanted = u64::try_from(byte_length).unwrap_or(u64::MAX);
        // 10.a. Let data be ? CloneArrayBuffer(sourceData, sourceByteOffset, byteLength). 11.a.
        // Let data be ? AllocateArrayBuffer(%ArrayBuffer%, byteLength).
        let data = self.allocate_typed_array_buffer(wanted)?;
        if element == from.element {
            self.copy_data_block_bytes(from.buffer, from.byte_offset, data, 0, byte_length)?;
        } else {
            // 11.b. If sourceArray.[[ContentType]] is not obj.[[ContentType]], throw a
            // TypeError exception.
            if from.element.is_bigint() != element.is_bigint() {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "the source TypedArray has the other content type",
                ));
            }
            // 11.c to 11.h. For each element: GetValueFromBuffer, then SetValueInBuffer.
            self.convert_typed_array_elements(from, data, element, length)?;
        }
        // 12. Set obj.[[ViewedArrayBuffer]] to data. 13. Set obj.[[ByteLength]] to byteLength.
        // 14. Set obj.[[ByteOffset]] to 0. 15. Set obj.[[ArrayLength]] to elementLength.
        self.allocate_typed_array(
            prototype,
            TypedArray {
                buffer: data,
                element,
                byte_offset: 0,
                array_length: Some(length),
                byte_length: Some(byte_length),
            },
        )
    }

    /// The loop of InitializeTypedArrayFromTypedArray, step 11.e to 11.h, for `length` elements
    /// of `from`, to `element` in the buffer `data`: a step per element, then the value is
    /// read and written. Between two BigInt types the 64 bits are copied: NumericToRawBytes of
    /// the BigInt a BigInt64 read gives is the same 64 bits for both types, and no BigInt is
    /// made. No script runs, so the buffer `data` needs no root.
    fn convert_typed_array_elements(
        &mut self,
        from: TypedArray,
        data: ObjectRef,
        element: ElementType,
        length: usize,
    ) -> Completion<()> {
        let from_size = from.element.size();
        let size = element.size();
        for index in 0..length {
            self.charge_steps(1)?;
            let (Some(source_at), Some(target_at)) = (
                index
                    .checked_mul(from_size)
                    .and_then(|bytes| bytes.checked_add(from.byte_offset)),
                index.checked_mul(size),
            ) else {
                return Err(self.fault());
            };
            let mut raw = [0_u8; 8];
            let Some(bytes) = self.read_bytes(from.buffer, source_at, from_size) else {
                return Err(self.fault());
            };
            let converted = if element.is_bigint() {
                raw.get_mut(..bytes.len())
                    .map(|room| room.copy_from_slice(bytes))
            } else {
                decode_number(from.element, bytes, true)
                    .and_then(|number| encode_number(element, number, true, &mut raw))
            };
            let written = match (converted, raw.get(..size)) {
                (Some(()), Some(out)) => self.write_bytes(data, target_at, out),
                _ => false,
            };
            if !written {
                return Err(self.fault());
            }
        }
        Ok(())
    }

    /// InitializeTypedArrayFromArrayBuffer ( obj, buffer, byteOffset, length )
    /// (`#sec-initializetypedarrayfromarraybuffer`): a view over `buffer`, with the checks of
    /// the offset and of the length; a resizable buffer without a length makes a length-tracking
    /// array (ByteLength and ArrayLength `auto`).
    fn typed_array_from_array_buffer(
        &mut self,
        element: ElementType,
        prototype: ObjectRef,
        buffer: ObjectRef,
        byte_offset: Value,
        length: Value,
    ) -> Completion<ObjectRef> {
        // 1. Let elementSize be TypedArrayElementSize(obj). 2. Let offset be ?
        // ToIndex(byteOffset).
        let size = u64::try_from(element.size()).unwrap_or(8);
        let offset = self.to_index(byte_offset)?;
        // 3. If offset modulo elementSize ≠ 0, throw a RangeError exception.
        if offset % size != 0 {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the start offset of the typed array is not a multiple of its element size",
            ));
        }
        // 4. Let bufferIsFixedLength be IsFixedLengthArrayBuffer(buffer). 5. If length is not
        // undefined, then a. Let newLength be ? ToIndex(length).
        let fixed = self.is_fixed_length_array_buffer(buffer)?;
        let new_length = if length == Value::Undefined {
            None
        } else {
            Some(self.to_index(length)?)
        };
        // 6. If IsDetachedBuffer(buffer) is true, throw a TypeError exception. 7. Let
        // bufferByteLength be ArrayBufferByteLength(buffer, seq-cst).
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        let buffer_byte_length =
            u64::try_from(self.array_buffer_byte_length(buffer)?).unwrap_or(u64::MAX);
        let out_of_range = |agent: &mut Self| {
            agent.throw_error(
                ErrorKind::RangeError,
                "the typed array does not fit in its ArrayBuffer",
            )
        };
        let (array_length, byte_length) = match new_length {
            // 8. If length is undefined and bufferIsFixedLength is false, then a. If offset >
            // bufferByteLength, throw a RangeError exception. b. Set obj.[[ByteLength]] to auto.
            // c. Set obj.[[ArrayLength]] to auto.
            None if !fixed => {
                if offset > buffer_byte_length {
                    return Err(out_of_range(self));
                }
                (None, None)
            }
            // 9.a. If length is undefined, then i. If bufferByteLength modulo elementSize ≠ 0,
            // throw a RangeError exception. ii. Let newByteLength be bufferByteLength - offset.
            // iii. If newByteLength < 0, throw a RangeError exception.
            None => {
                if buffer_byte_length % size != 0 {
                    return Err(out_of_range(self));
                }
                let Some(new_byte_length) = buffer_byte_length.checked_sub(offset) else {
                    return Err(out_of_range(self));
                };
                (Some(new_byte_length / size), Some(new_byte_length))
            }
            // 9.b. Else, i. Let newByteLength be newLength × elementSize. ii. If offset +
            // newByteLength > bufferByteLength, throw a RangeError exception.
            Some(new_length) => {
                let new_byte_length = new_length.saturating_mul(size);
                if offset.saturating_add(new_byte_length) > buffer_byte_length {
                    return Err(out_of_range(self));
                }
                (Some(new_length), Some(new_byte_length))
            }
        };
        // 9.c. Set obj.[[ByteLength]] to newByteLength. d. Set obj.[[ArrayLength]] to
        // newByteLength / elementSize. 10. Set obj.[[ViewedArrayBuffer]] to buffer. 11. Set
        // obj.[[ByteOffset]] to offset.
        let (Ok(byte_offset), Ok(array_length), Ok(byte_length)) = (
            usize::try_from(offset),
            array_length.map(usize::try_from).transpose(),
            byte_length.map(usize::try_from).transpose(),
        ) else {
            return self.typed_array_too_long();
        };
        self.allocate_typed_array(
            prototype,
            TypedArray {
                buffer,
                element,
                byte_offset,
                array_length,
                byte_length,
            },
        )
    }

    /// InitializeTypedArrayFromElements ( obj, source ) (`#sec-initializetypedarrayfromlist`,
    /// `#sec-initializetypedarrayfromarraylike`): the elements of `source`, an iterable's list
    /// or an array-like's `length` properties, written by TypedArraySetElement into a new
    /// buffer, a step per element. The list, the new array and `source` are kept across the
    /// conversions, which may run script; the caller releases them.
    fn typed_array_from_elements(
        &mut self,
        element: ElementType,
        prototype: ObjectRef,
        source: ObjectRef,
    ) -> Completion<ObjectRef> {
        let Some(symbols) = self.well_known() else {
            return Err(self.fault());
        };
        // 1. Let usingIterator be ? GetMethod(source, %Symbol.iterator%).
        let using_iterator =
            self.get_method(Value::Object(source), Key::Symbol(symbols.iterator))?;
        if let Some(method) = using_iterator {
            // 2.a. Let list be ? IteratorToList(? GetIteratorFromMethod(source, usingIterator)).
            self.keep(method);
            let record = self.get_iterator_from_method(Value::Object(source), method)?;
            let list = self.iterator_record_to_array(record)?;
            self.keep(Value::Object(list));
            // b. Let length be the number of elements in list.
            let length = self.length_of_array_like(list)?;
            let length = self.typed_array_length_from(length)?;
            // 3. Perform ? AllocateTypedArrayBuffer(obj, length).
            let array = self.typed_array_with_length(element, prototype, length)?;
            self.keep(Value::Object(array));
            // 5. Repeat, while k < length: a. Let kValue be list[k]. b. Perform ?
            // TypedArraySetElement(obj, 𝔽(k), kValue).
            for index in 0..length {
                self.charge_steps(1)?;
                let key = self.index_key(index as f64)?;
                let value = self.get(list, key)?;
                self.typed_array_set_element(array, index as f64, value)?;
            }
            return Ok(array);
        }
        // 2.b. Else, NOTE: source is not iterable, so assume it is an array-like object. Let
        // length be ? LengthOfArrayLike(source).
        let length = self.length_of_array_like(source)?;
        let length = self.typed_array_length_from(length)?;
        // 3. Perform ? AllocateTypedArrayBuffer(obj, length).
        let array = self.typed_array_with_length(element, prototype, length)?;
        self.keep(Value::Object(array));
        // 5. Repeat, while k < length: a. Let Pk be ! ToString(𝔽(k)). b. Let kValue be ?
        // Get(source, Pk). c. Perform ? TypedArraySetElement(obj, 𝔽(k), kValue).
        for index in 0..length {
            self.charge_steps(1)?;
            let key = self.index_key(index as f64)?;
            let value = self.get(source, key)?;
            self.typed_array_set_element(array, index as f64, value)?;
        }
        Ok(array)
    }

    /// The length LengthOfArrayLike answered, 0 to 2^53 - 1, as an integer.
    fn typed_array_length_from(&mut self, length: f64) -> Completion<u64> {
        if !(0.0..=9_007_199_254_740_991.0).contains(&length) {
            return Err(self.fault());
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an integer from 0 to 2^53 - 1"
        )]
        Ok(length as u64)
    }

    /// IteratorToList ( iteratorRecord ) (`#sec-iteratortolist`) into an Array that no script
    /// can reach: the values the record answers, appended as they are read; the Array grows as
    /// an Array does, charged before it grows. The record's [[Iterator]] and [[NextMethod]] and
    /// the Array are kept while the iterator runs.
    fn iterator_record_to_array(&mut self, mut record: IteratorRecord) -> Completion<ObjectRef> {
        let mark = self.keep(Value::Object(record.iterator));
        self.keep(record.next_method);
        let answer = self.array_create(0.0, None).and_then(|array| {
            self.keep(Value::Object(array));
            let mut index: u32 = 0;
            while let Some(value) = self.iterator_step_value(&mut record)? {
                // An Array holds at most 2^32 - 1 elements.
                if index == u32::MAX {
                    return Err(self.throw_error(ErrorKind::RangeError, "Invalid array length"));
                }
                self.create_data_property_or_throw(array, Key::Index(index), value)?;
                index += 1;
            }
            Ok(array)
        });
        self.release(mark);
        answer
    }
}
