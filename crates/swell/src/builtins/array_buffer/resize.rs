//! `ArrayBuffer.prototype.resize ( newLength )` (`#sec-arraybuffer.prototype.resize`).

use crate::host::agent::Agent;
use crate::host::hooks::Handled;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// `ArrayBuffer.prototype.resize ( newLength )`.
    pub(super) fn array_buffer_resize(
        &mut self,
        this: Value,
        new_length: Value,
    ) -> Completion<Value> {
        // 1. Let O be the this value. 2. Perform ? RequireInternalSlot(O,
        // [[ArrayBufferMaxByteLength]]).
        let buffer = self.array_buffer_of(this, "ArrayBuffer.prototype.resize")?;
        let max = match self
            .array_buffer_ref(buffer)
            .and_then(|record| record.max_byte_length)
        {
            Some(max) => max,
            None => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "ArrayBuffer.prototype.resize requires a resizable ArrayBuffer",
                ));
            }
        };
        // 3. If IsSharedArrayBuffer(O) is true, throw a TypeError exception.
        if self.is_shared_array_buffer(buffer) {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "ArrayBuffer.prototype.resize requires a resizable ArrayBuffer",
            ));
        }
        // 4. Let newByteLength be ? ToIndex(newLength).
        let new_byte_length = self.to_index(new_length)?;
        // 5. If IsDetachedBuffer(O) is true, throw a TypeError exception.
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        // 6. If newByteLength > O.[[ArrayBufferMaxByteLength]], throw a RangeError exception.
        let in_range = usize::try_from(new_byte_length).is_ok_and(|length| length <= max);
        if !in_range {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the new length is above the maxByteLength of the ArrayBuffer",
            ));
        }
        // 7. Let hostHandled be ? HostResizeArrayBuffer(O, newByteLength). 8. If hostHandled is
        // handled, return undefined.
        if self.call_host_resize_array_buffer(buffer, new_byte_length)? == Handled::Handled {
            return Ok(Value::Undefined);
        }
        // 9-14. Let oldBlock be O.[[ArrayBufferData]], newBlock a Data Block of newByteLength
        // bytes of which the first min(newByteLength, oldByteLength) are the old ones and the
        // rest zeros; set O.[[ArrayBufferData]] to newBlock. The host may have detached the
        // buffer while it ran, which is a `TypeError` here as at step 5.
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        // `new_byte_length <= max`, which is a `usize`.
        let target = usize::try_from(new_byte_length).unwrap_or(max);
        if !self.resize_array_buffer_data(buffer, target)? {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "an ArrayBuffer of this byte length cannot be allocated",
            ));
        }
        // 15. Return undefined.
        Ok(Value::Undefined)
    }
}
