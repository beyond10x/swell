//! The accessor properties of `%TypedArray.prototype%` (`#sec-get-%typedarray%.prototype.buffer`,
//! `#sec-get-%typedarray%.prototype.bytelength`, `#sec-get-%typedarray%.prototype.byteoffset`,
//! `#sec-get-%typedarray%.prototype.length`, `#sec-get-%typedarray%.prototype-%symbol.tostringtag%`).

use super::TypedArrayBuiltin;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::object::property::{Key, Property, Slot};
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

impl<H: Host> Agent<H> {
    /// The accessors of `%TypedArray.prototype%`, in the order of the clauses: each has a set
    /// accessor function of undefined, { [[Enumerable]]: false, [[Configurable]]: true }. The
    /// four named ones, then `[ %Symbol.toStringTag% ]` (named "get [Symbol.toStringTag]").
    pub(super) fn define_typed_array_accessors(
        &mut self,
        making: Making,
        prototype: ObjectRef,
    ) -> Completion<()> {
        for (name, getter, id) in [
            ("buffer", "get buffer", TypedArrayBuiltin::Buffer),
            (
                "byteLength",
                "get byteLength",
                TypedArrayBuiltin::ByteLength,
            ),
            (
                "byteOffset",
                "get byteOffset",
                TypedArrayBuiltin::ByteOffset,
            ),
            ("length", "get length", TypedArrayBuiltin::Length),
        ] {
            let function = self.create_builtin(making, getter, 0, BuiltinId::TypedArray(id))?;
            let key = self.name_key(name)?;
            self.define_getter(prototype, key, function)?;
        }
        let tag = self.create_builtin(
            making,
            "get [Symbol.toStringTag]",
            0,
            BuiltinId::TypedArray(TypedArrayBuiltin::ToStringTag),
        )?;
        self.define_getter(prototype, Key::Symbol(making.symbols.to_string_tag), tag)
    }

    /// An accessor property `key` of `object` with the get accessor function `getter` and no
    /// set accessor function, { [[Enumerable]]: false, [[Configurable]]: true }.
    fn define_getter(&mut self, object: ObjectRef, key: Key, getter: ObjectRef) -> Completion<()> {
        self.add_property(
            object,
            key,
            Property {
                slot: Slot::Accessor {
                    get: Some(getter),
                    set: None,
                },
                enumerable: false,
                configurable: true,
            },
        )
    }

    /// `? RequireInternalSlot(O, [[TypedArrayName]])` of the this value of a getter: the
    /// TypedArray, or a `TypeError` naming `method`.
    fn typed_array_getter_this(&mut self, this: Value, method: &str) -> Completion<ObjectRef> {
        if let Value::Object(object) = this
            && self.typed_array_record(object).is_some()
        {
            return Ok(object);
        }
        let message = alloc::format!("{method} requires that 'this' be a TypedArray");
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// `%TypedArray% ( )` (`#sec-%typedarray%`): "Throw a TypeError exception", called or
    /// constructed.
    pub(super) fn typed_array_abstract_constructor(&mut self) -> Completion<Value> {
        Err(self.throw_error(
            ErrorKind::TypeError,
            "Abstract class TypedArray not directly constructable",
        ))
    }

    /// `get %TypedArray%.prototype.buffer` (`#sec-get-%typedarray%.prototype.buffer`).
    pub(super) fn typed_array_buffer_getter(&mut self, this: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. Perform ? RequireInternalSlot(O, [[TypedArrayName]]).
        let object = self.typed_array_getter_this(this, "get TypedArray.prototype.buffer")?;
        // 4. Let buffer be O.[[ViewedArrayBuffer]]. 5. Return buffer.
        match self.typed_array_record(object) {
            Some(array) => Ok(Value::Object(array.buffer)),
            None => Err(self.fault()),
        }
    }

    /// `get %TypedArray%.prototype.byteLength` (`#sec-get-%typedarray%.prototype.bytelength`).
    pub(super) fn typed_array_byte_length_getter(&mut self, this: Value) -> Completion<Value> {
        let object = self.typed_array_getter_this(this, "get TypedArray.prototype.byteLength")?;
        // 4. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(O, seq-cst). 5. Let size be
        // TypedArrayByteLength(taRecord). 6. Return 𝔽(size). An array out of bounds has a byte
        // length of 0.
        let witness = self.make_typed_array_witness(object)?;
        Ok(Value::Number(witness.byte_length() as f64))
    }

    /// `get %TypedArray%.prototype.byteOffset` (`#sec-get-%typedarray%.prototype.byteoffset`).
    pub(super) fn typed_array_byte_offset_getter(&mut self, this: Value) -> Completion<Value> {
        let object = self.typed_array_getter_this(this, "get TypedArray.prototype.byteOffset")?;
        // 4. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(O, seq-cst). 5. If
        // IsTypedArrayOutOfBounds(taRecord) is true, return +0𝔽. 6. Let offset be
        // O.[[ByteOffset]]. 7. Return 𝔽(offset).
        let witness = self.make_typed_array_witness(object)?;
        if witness.is_out_of_bounds() {
            return Ok(Value::Number(0.0));
        }
        Ok(Value::Number(witness.array.byte_offset as f64))
    }

    /// `get %TypedArray%.prototype.length` (`#sec-get-%typedarray%.prototype.length`).
    pub(super) fn typed_array_length_getter(&mut self, this: Value) -> Completion<Value> {
        let object = self.typed_array_getter_this(this, "get TypedArray.prototype.length")?;
        // 4. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(O, seq-cst). 5. If
        // IsTypedArrayOutOfBounds(taRecord) is true, return +0𝔽. 6. Let length be
        // TypedArrayLength(taRecord). 7. Return 𝔽(length).
        let witness = self.make_typed_array_witness(object)?;
        Ok(Value::Number(witness.length() as f64))
    }

    /// `get %TypedArray%.prototype [ %Symbol.toStringTag% ]`
    /// (`#sec-get-%typedarray%.prototype-%symbol.tostringtag%`).
    pub(super) fn typed_array_to_string_tag_getter(&mut self, this: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. If O is not an Object, return undefined. 3. If O does
        // not have a [[TypedArrayName]] internal slot, return undefined.
        let Value::Object(object) = this else {
            return Ok(Value::Undefined);
        };
        let Some(array) = self.typed_array_record(object) else {
            return Ok(Value::Undefined);
        };
        // 4. Let name be O.[[TypedArrayName]]. 6. Return name.
        let name = self.new_string_str(array.element.name())?;
        Ok(Value::String(name))
    }
}
