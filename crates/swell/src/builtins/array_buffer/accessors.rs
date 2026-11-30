//! The accessor properties of `%ArrayBuffer.prototype%` (`#sec-get-arraybuffer.prototype.bytelength`,
//! `#sec-get-arraybuffer.prototype.detached`, `#sec-get-arraybuffer.prototype.maxbytelength`,
//! `#sec-get-arraybuffer.prototype.resizable`).

use super::ArrayBufferBuiltin;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::object::property::{Property, Slot};
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

impl<H: Host> Agent<H> {
    /// The accessors of `%ArrayBuffer.prototype%`, in the order of the clauses: each has a set
    /// accessor function of undefined, { [[Enumerable]]: false, [[Configurable]]: true }.
    pub(super) fn define_array_buffer_accessors(
        &mut self,
        making: Making,
        prototype: ObjectRef,
    ) -> Completion<()> {
        for (name, getter, id) in [
            (
                "byteLength",
                "get byteLength",
                ArrayBufferBuiltin::ByteLength,
            ),
            ("detached", "get detached", ArrayBufferBuiltin::Detached),
            (
                "maxByteLength",
                "get maxByteLength",
                ArrayBufferBuiltin::MaxByteLength,
            ),
            ("resizable", "get resizable", ArrayBufferBuiltin::Resizable),
        ] {
            let function = self.create_builtin(making, getter, 0, BuiltinId::ArrayBuffer(id))?;
            let key = self.name_key(name)?;
            self.add_property(
                prototype,
                key,
                Property {
                    slot: Slot::Accessor {
                        get: Some(function),
                        set: None,
                    },
                    enumerable: false,
                    configurable: true,
                },
            )?;
        }
        Ok(())
    }

    /// Steps 1 to 3 the four getters share: `? RequireInternalSlot(O, [[ArrayBufferData]])`, and a
    /// `TypeError` if `IsSharedArrayBuffer(O)` is true.
    fn array_buffer_getter_this(&mut self, this: Value, method: &str) -> Completion<ObjectRef> {
        let buffer = self.array_buffer_of(this, method)?;
        if self.is_shared_array_buffer(buffer) {
            let message = alloc::format!("{method} requires that 'this' be an ArrayBuffer");
            return Err(self.throw_error(ErrorKind::TypeError, &message));
        }
        Ok(buffer)
    }

    /// `get ArrayBuffer.prototype.byteLength` (`#sec-get-arraybuffer.prototype.bytelength`).
    pub(super) fn array_buffer_byte_length_getter(&mut self, this: Value) -> Completion<Value> {
        let buffer = self.array_buffer_getter_this(this, "ArrayBuffer.prototype.byteLength")?;
        // 4. If IsDetachedBuffer(O) is true, return +0𝔽. 5. Let length be
        // O.[[ArrayBufferByteLength]]. 6. Return 𝔽(length).
        let length = self.array_buffer_byte_length(buffer)?;
        Ok(Value::Number(length as f64))
    }

    /// `get ArrayBuffer.prototype.maxByteLength`
    /// (`#sec-get-arraybuffer.prototype.maxbytelength`).
    pub(super) fn array_buffer_max_byte_length_getter(&mut self, this: Value) -> Completion<Value> {
        let buffer = self.array_buffer_getter_this(this, "ArrayBuffer.prototype.maxByteLength")?;
        // 4. If IsDetachedBuffer(O) is true, return +0𝔽.
        if self.is_detached_buffer(buffer)? {
            return Ok(Value::Number(0.0));
        }
        // 5. If IsFixedLengthArrayBuffer(O) is true, then a. Let length be
        // O.[[ArrayBufferByteLength]]. 6. Else, a. Let length be O.[[ArrayBufferMaxByteLength]].
        let length = if self.is_fixed_length_array_buffer(buffer)? {
            self.array_buffer_byte_length(buffer)?
        } else {
            match self
                .array_buffer_ref(buffer)
                .and_then(|record| record.max_byte_length)
            {
                Some(max) => max,
                None => return Err(self.fault()),
            }
        };
        // 7. Return 𝔽(length).
        Ok(Value::Number(length as f64))
    }

    /// `get ArrayBuffer.prototype.resizable` (`#sec-get-arraybuffer.prototype.resizable`).
    pub(super) fn array_buffer_resizable_getter(&mut self, this: Value) -> Completion<Value> {
        let buffer = self.array_buffer_getter_this(this, "ArrayBuffer.prototype.resizable")?;
        // 4. If IsFixedLengthArrayBuffer(O) is false, return true; otherwise return false.
        Ok(Value::Boolean(!self.is_fixed_length_array_buffer(buffer)?))
    }

    /// `get ArrayBuffer.prototype.detached` (`#sec-get-arraybuffer.prototype.detached`).
    pub(super) fn array_buffer_detached_getter(&mut self, this: Value) -> Completion<Value> {
        let buffer = self.array_buffer_getter_this(this, "ArrayBuffer.prototype.detached")?;
        // 4. Return IsDetachedBuffer(O).
        Ok(Value::Boolean(self.is_detached_buffer(buffer)?))
    }
}
