//! `ArrayBuffer.prototype.transfer` and `ArrayBuffer.prototype.transferToFixedLength`
//! (`#sec-arraybuffer.prototype.transfer`, `#sec-arraybuffer.prototype.transfertofixedlength`),
//! over ArrayBufferCopyAndDetach (`object/array_buffer.rs`).

use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::array_buffer::Resizability;
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// `ArrayBuffer.prototype.transfer ( [ newLength ] )`.
    pub(super) fn array_buffer_transfer(
        &mut self,
        this: Value,
        new_length: Value,
    ) -> Completion<Value> {
        // 1. Let O be the this value. 2. Return ? ArrayBufferCopyAndDetach(O, newLength,
        // preserve-resizability).
        let buffer = self.array_buffer_copy_and_detach(
            this,
            new_length,
            Resizability::Preserve,
            "ArrayBuffer.prototype.transfer",
        )?;
        Ok(Value::Object(buffer))
    }

    /// `ArrayBuffer.prototype.transferToFixedLength ( [ newLength ] )`.
    pub(super) fn array_buffer_transfer_to_fixed_length(
        &mut self,
        this: Value,
        new_length: Value,
    ) -> Completion<Value> {
        // 1. Let O be the this value. 2. Return ? ArrayBufferCopyAndDetach(O, newLength,
        // fixed-length).
        let buffer = self.array_buffer_copy_and_detach(
            this,
            new_length,
            Resizability::FixedLength,
            "ArrayBuffer.prototype.transferToFixedLength",
        )?;
        Ok(Value::Object(buffer))
    }
}
