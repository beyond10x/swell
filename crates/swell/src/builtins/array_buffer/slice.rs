//! `ArrayBuffer.prototype.slice ( start, end )` (`#sec-arraybuffer.prototype.slice`).

use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// `ArrayBuffer.prototype.slice ( start, end )`.
    pub(super) fn array_buffer_slice(
        &mut self,
        this: Value,
        start: Value,
        end: Value,
    ) -> Completion<Value> {
        // 1. Let O be the this value. 2. Perform ? RequireInternalSlot(O, [[ArrayBufferData]]).
        let buffer = self.array_buffer_of(this, "ArrayBuffer.prototype.slice")?;
        // 3. If IsSharedArrayBuffer(O) is true, throw a TypeError exception.
        if self.is_shared_array_buffer(buffer) {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "ArrayBuffer.prototype.slice requires that 'this' be an ArrayBuffer",
            ));
        }
        // 4. If IsDetachedBuffer(O) is true, throw a TypeError exception.
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        // 5. Let len be O.[[ArrayBufferByteLength]].
        let length = self.array_buffer_byte_length(buffer)? as f64;
        // 6-8. Let first be ? ToClampedIndex(start, len)'s integer from 0 to len.
        let first = self.to_clamped_index(start, length)?;
        // 9-11. If end is undefined, let final be len; else ? ToClampedIndex(end, len).
        let last = if end == Value::Undefined {
            length
        } else {
            self.to_clamped_index(end, length)?
        };
        // 12. Let newLen be max(final - first, 0).
        let new_length = (last - first).max(0.0);
        // 13. Let ctor be ? SpeciesConstructor(O, %ArrayBuffer%).
        let default = self.default_array_buffer_constructor()?;
        let constructor = self.species_constructor(buffer, default)?;
        // 14. Let new be ? Construct(ctor, « 𝔽(newLen) »).
        let new = self.construct_value(constructor, &[Value::Number(new_length)], None)?;
        // 15. Perform ? RequireInternalSlot(new, [[ArrayBufferData]]).
        let new = self.array_buffer_of(new, "ArrayBuffer.prototype.slice")?;
        // 16. If IsSharedArrayBuffer(new) is true, throw a TypeError exception.
        if self.is_shared_array_buffer(new) {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the species constructor of the ArrayBuffer made a SharedArrayBuffer",
            ));
        }
        // 17. If IsDetachedBuffer(new) is true, throw a TypeError exception.
        if self.is_detached_buffer(new)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the new ArrayBuffer is detached"));
        }
        // 18. If SameValue(new, O) is true, throw a TypeError exception.
        if new == buffer {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the species constructor of the ArrayBuffer returned the ArrayBuffer itself",
            ));
        }
        // 19. If new.[[ArrayBufferByteLength]] < newLen, throw a TypeError exception.
        if (self.array_buffer_byte_length(new)? as f64) < new_length {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the species constructor of the ArrayBuffer made a buffer that is too small",
            ));
        }
        // 20. NOTE: Side-effects of the above steps may have detached or resized O. 21. If
        // IsDetachedBuffer(O) is true, throw a TypeError exception.
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        // 22-24. Let currentLen be O.[[ArrayBufferByteLength]]. 25. If first < currentLen, then
        // a. Let count be min(newLen, currentLen - first). b. Perform CopyDataBlockBytes(toBuf,
        // 0, fromBuf, first, count). `first` and `count` are integers below the length of the
        // block, which is a `usize`.
        let current = self.array_buffer_byte_length(buffer)?;
        let first = first as usize;
        if first < current {
            let count = (new_length as usize).min(current - first);
            self.copy_data_block_bytes(buffer, first, new, 0, count)?;
        }
        // 26. Return new.
        Ok(Value::Object(new))
    }
}
