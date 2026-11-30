//! The ArrayBuffer record and the abstract operations of its data block (ECMA-262 25.1,
//! `#sec-arraybuffer-objects`), written by `story:array-buffer`.
//!
//! [[ArrayBufferData]] is a [`ChargedVec`] of bytes, charged to the memory budget by its capacity
//! before it is made or grows and credited when it drops (`heap/accounting.rs`); `None` is
//! "null", a detached buffer, whose [[ArrayBufferByteLength]] reads 0. For an attached buffer
//! [[ArrayBufferByteLength]] is the length of the list, so the two cannot differ. [[ArrayBufferMaxByteLength]]
//! is `Some` for a resizable buffer and [[ArrayBufferDetachKey]] is `undefined` (the spec's
//! "empty"): no `$262.agent`, no host sets a key.
//!
//! [`Agent::allocate_array_buffer`] (AllocateArrayBuffer, `#sec-allocatearraybuffer`) is the one
//! constructor of the record: no other code writes `ArrayBuffer { .. }`, so a flag a later slice
//! adds (a shared buffer) is added in one place. The data block is made by
//! [`Agent::create_byte_data_block`] (CreateByteDataBlock, `#sec-createbytedatablock`), which
//! answers `None` where the spec throws a `RangeError` ("if it is impossible to create such a
//! Data Block"): a length over 2^53 - 1, the memory budget and the allocator refuse alike, with
//! nothing charged. The caller throws; the run does not end in `Terminated(MemoryBudget)` and
//! the agent stays `Alive` (HOST-11, HOST-231).
//!
//! A zero-fill and a copy of bytes charge one step per 64 bytes, before the work
//! ([`BYTES_PER_STEP`]): the block of `new ArrayBuffer(2 ** 50)` is refused by the allocator
//! before any step is charged, and a copy of 2^30 bytes ends in the step budget and not in a long
//! stall. [`Agent::copy_data_block_bytes`] (CopyDataBlockBytes, `#sec-copydatablockbytes`) is the
//! one byte copy: `slice` and `transfer` of `%ArrayBuffer.prototype%` and the typed array
//! methods of later stories call it.

use alloc::boxed::Box;

use super::{ObjectKind, ObjectRecord};
use crate::heap::accounting::{ChargedVec, Full};
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::hooks::Handled;
use crate::host::outcome::Completion;
use crate::host::{Abrupt, ErrorKind, HookCx, Host, Termination};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Value};

/// The bytes one step covers when a block is filled or copied.
pub(crate) const BYTES_PER_STEP: usize = 64;

/// 2^53 - 1, the largest byte length (`#sec-toindex`).
const MAX_BYTE_LENGTH: u64 = 9_007_199_254_740_991;

/// An ArrayBuffer instance (`#sec-properties-of-arraybuffer-instances`).
pub(crate) struct ArrayBuffer {
    /// [[ArrayBufferData]]: `None` once detached (null).
    pub(crate) data: Option<ChargedVec<u8>>,
    /// [[ArrayBufferMaxByteLength]]: `Some` for a resizable buffer, `None` for a fixed-length one.
    pub(crate) max_byte_length: Option<usize>,
    /// [[ArrayBufferDetachKey]]: `undefined` for "empty".
    pub(crate) detach_key: Value,
}

impl ArrayBuffer {
    /// Mark what the record keeps alive: the detach key.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("object/array_buffer.rs ArrayBuffer::trace");
        mark.value(self.detach_key);
    }

    /// The bytes of the box of the record, charged with the object.
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<ArrayBuffer>()).unwrap_or(u64::MAX)
    }
}

impl<H: Host> Agent<H> {
    /// CreateByteDataBlock ( size ) (`#sec-createbytedatablock`): a block of `length` zero bytes
    /// with room for `capacity` (at least `length`), `None` where the spec throws a `RangeError`:
    /// `length` over 2^53 - 1, or a refusal of the memory budget or of the allocator
    /// ([`Agent::try_new_charged_vec`]), with nothing charged. After the allocation and before the
    /// fill, `length / 64` rounded up steps are charged: a block no allocator can make is refused
    /// with no step charged.
    pub(crate) fn create_byte_data_block(
        &mut self,
        length: u64,
        capacity: u64,
    ) -> Completion<Option<ChargedVec<u8>>> {
        if length > MAX_BYTE_LENGTH {
            return Ok(None);
        }
        let (Ok(length), Ok(capacity)) = (usize::try_from(length), usize::try_from(capacity))
        else {
            return Ok(None);
        };
        let Ok(mut block) = self.try_new_charged_vec::<u8>(capacity.max(length)) else {
            return Ok(None);
        };
        self.charge_bytes_steps(length)?;
        block.extend_zeroed(length).map_err(|Full| self.fault())?;
        Ok(Some(block))
    }

    /// Charge the steps of `bytes` bytes of a fill or a copy: one per 64 bytes, rounded up.
    pub(crate) fn charge_bytes_steps(&mut self, bytes: usize) -> Completion<()> {
        let steps = bytes.div_ceil(BYTES_PER_STEP);
        self.charge_steps(u64::try_from(steps).unwrap_or(u64::MAX))
    }

    /// AllocateArrayBuffer ( constructor, byteLength [ , maxByteLength ] )
    /// (`#sec-allocatearraybuffer`): the one constructor of the record. `max_byte_length` is
    /// `Some` for a resizable buffer. A refusal of the memory is a `RangeError`, steps 3.a, 6 and
    /// 9.a, never a termination.
    pub(crate) fn allocate_array_buffer(
        &mut self,
        constructor: ObjectRef,
        byte_length: u64,
        max_byte_length: Option<u64>,
    ) -> Completion<ObjectRef> {
        // 2. If maxByteLength is present and not empty, let allocatingResizableBuffer be true.
        // 3. If allocatingResizableBuffer is true, a. If byteLength > maxByteLength, throw a
        // RangeError exception.
        if let Some(max) = max_byte_length
            && byte_length > max
        {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the byte length of an ArrayBuffer is above its maxByteLength",
            ));
        }
        // 5. Let obj be ? OrdinaryCreateFromConstructor(constructor, "%ArrayBuffer.prototype%",
        // slots): the prototype is read here, and the record made after the block, with no
        // difference a script can observe.
        let prototype =
            self.get_prototype_from_constructor(constructor, Intrinsic::ArrayBufferPrototype)?;
        // 10. If allocatingResizableBuffer is true, a. If it is not possible to create a Data
        // Block block consisting of maxByteLength bytes, throw a RangeError exception. The room
        // is asked of the budget and of the allocator and given back at once, before the block
        // of the length is made, so the peak is one block of `max`, not two: nothing is held for
        // the bytes a resize may add, which a resize charges when it grows. Both refusals are a
        // `RangeError`, so the order of steps 6 and 10 shows to no script.
        let max = match max_byte_length {
            Some(max) => {
                let Some(max) = self.probe_data_block(max) else {
                    return Err(self.throw_error(
                        ErrorKind::RangeError,
                        "the maxByteLength of an ArrayBuffer cannot be allocated",
                    ));
                };
                Some(max)
            }
            None => None,
        };
        // 6. Let block be ? CreateByteDataBlock(byteLength).
        let Some(block) = self.create_byte_data_block(byte_length, byte_length)? else {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "an ArrayBuffer of this byte length cannot be allocated",
            ));
        };
        // 7. Set obj.[[ArrayBufferData]] to block. 9. Set obj.[[ArrayBufferDetachKey]] to empty.
        // 10.b. Set obj.[[ArrayBufferMaxByteLength]] to maxByteLength. The block is made by now
        // and its bytes are charged; the record of the object is charged as every object is, and
        // the budget refusing it ends the run in `Terminated(MemoryBudget)` here as it does for
        // every object of the engine (a data block is the one allocation a script can size, and
        // its refusal is the `RangeError`).
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::ArrayBuffer(Box::new(ArrayBuffer {
                data: Some(block),
                max_byte_length: max,
                detach_key: Value::Undefined,
            })),
        );
        match self.heap.new_object(record, ArrayBuffer::box_bytes()) {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// Whether a block of `bytes` bytes could be made now: the budget and the allocator are
    /// asked, and the room given back before anything is written to it. Answers `bytes` as a
    /// `usize`.
    fn probe_data_block(&mut self, bytes: u64) -> Option<usize> {
        let bytes = usize::try_from(bytes).ok()?;
        let probe = self.try_new_charged_vec::<u8>(bytes).ok()?;
        drop(probe);
        Some(bytes)
    }

    /// The [[ArrayBufferData]] of `buffer`, borrowed: `None` for a detached buffer, a handle
    /// that is not an ArrayBuffer and a range outside it. `byte_index` and `len` select the
    /// bytes read.
    pub(crate) fn read_bytes(
        &self,
        buffer: ObjectRef,
        byte_index: usize,
        len: usize,
    ) -> Option<&[u8]> {
        let record = self.heap.objects.get(buffer.handle).ok()?;
        let ObjectKind::ArrayBuffer(buffer) = &record.kind else {
            return None;
        };
        let end = byte_index.checked_add(len)?;
        buffer.data.as_ref()?.get(byte_index..end)
    }

    /// Write `bytes` into [[ArrayBufferData]] of `buffer` from `byte_index` on; `false`, with
    /// nothing written, for a detached buffer, a handle that is not an ArrayBuffer and a range
    /// outside it.
    pub(crate) fn write_bytes(
        &mut self,
        buffer: ObjectRef,
        byte_index: usize,
        bytes: &[u8],
    ) -> bool {
        let Ok(record) = self.heap.objects.get_mut(buffer.handle) else {
            return false;
        };
        let ObjectKind::ArrayBuffer(buffer) = &mut record.kind else {
            return false;
        };
        let Some(end) = byte_index.checked_add(bytes.len()) else {
            return false;
        };
        let Some(target) = buffer
            .data
            .as_mut()
            .and_then(|data| data.get_mut(byte_index..end))
        else {
            return false;
        };
        target.copy_from_slice(bytes);
        true
    }

    /// CopyDataBlockBytes ( toBlock, toIndex, fromBlock, fromIndex, count )
    /// (`#sec-copydatablockbytes`) between the data blocks of the buffers `src` and `dst`, with
    /// the semantics of `memmove`: right when both are one buffer and the ranges overlap. The
    /// bytes go through a chunk of 64 on the stack, since [`Agent::read_bytes`] borrows the agent
    /// while [`Agent::write_bytes`] needs it mutably, from the end when the target starts above
    /// the source. One step is charged before each chunk. A range outside a block or a detached
    /// buffer is a broken invariant of the caller: the run ends in `Terminated(EngineFault)`.
    pub(crate) fn copy_data_block_bytes(
        &mut self,
        src: ObjectRef,
        src_at: usize,
        dst: ObjectRef,
        dst_at: usize,
        count: usize,
    ) -> Completion<()> {
        let backward = src == dst && dst_at > src_at;
        let mut chunk = [0_u8; BYTES_PER_STEP];
        let mut left = count;
        let mut done = 0;
        while left > 0 {
            let size = left.min(BYTES_PER_STEP);
            self.charge_steps(1)?;
            let offset = if backward { left - size } else { done };
            let from = src_at.checked_add(offset);
            let to = dst_at.checked_add(offset);
            let (Some(from), Some(to)) = (from, to) else {
                return Err(self.fault());
            };
            let piece = chunk.get_mut(..size);
            let bytes = self.read_bytes(src, from, size);
            let (Some(piece), Some(bytes)) = (piece, bytes) else {
                return Err(self.fault());
            };
            piece.copy_from_slice(bytes);
            if !self.write_bytes(dst, to, piece) {
                return Err(self.fault());
            }
            left -= size;
            done += size;
        }
        Ok(())
    }
}

/// The `preserveResizability` of ArrayBufferCopyAndDetach (`#sec-arraybuffercopyanddetach`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Resizability {
    /// `preserve-resizability`: a resizable buffer makes a resizable one.
    Preserve,
    /// `fixed-length`: the new buffer is fixed-length.
    FixedLength,
}

impl<H: Host> Agent<H> {
    /// The record of `buffer` when it is an ArrayBuffer, that is, has an [[ArrayBufferData]]
    /// internal slot (RequireInternalSlot, `#sec-requireinternalslot`).
    pub(crate) fn array_buffer_ref(&self, buffer: ObjectRef) -> Option<&ArrayBuffer> {
        match &self.heap.objects.get(buffer.handle).ok()?.kind {
            ObjectKind::ArrayBuffer(record) => Some(record),
            _ => None,
        }
    }

    /// [`Agent::array_buffer_ref`], to change.
    fn array_buffer_mut(&mut self, buffer: ObjectRef) -> Option<&mut ArrayBuffer> {
        match &mut self.heap.objects.get_mut(buffer.handle).ok()?.kind {
            ObjectKind::ArrayBuffer(record) => Some(record),
            _ => None,
        }
    }

    /// `value` as an ArrayBuffer, or the `TypeError` of `? RequireInternalSlot(value,
    /// [[ArrayBufferData]])`; `method` names the caller in the message.
    pub(crate) fn array_buffer_of(&mut self, value: Value, method: &str) -> Completion<ObjectRef> {
        if let Value::Object(object) = value
            && self.array_buffer_ref(object).is_some()
        {
            return Ok(object);
        }
        let message = alloc::format!("{method} requires that 'this' be an ArrayBuffer");
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// The record of `buffer`, which the caller has checked is an ArrayBuffer: a handle that is
    /// not one is a broken invariant and ends the run in `Terminated(EngineFault)`.
    fn engine_array_buffer(&mut self, buffer: ObjectRef) -> Completion<&ArrayBuffer> {
        if self.array_buffer_ref(buffer).is_none() {
            return Err(self.fault());
        }
        self.array_buffer_ref(buffer)
            .ok_or(Abrupt::Terminated(Termination::EngineFault))
    }

    /// IsSharedArrayBuffer ( obj ) (`#sec-issharedarraybuffer`): false, every buffer of this
    /// slice being an ArrayBuffer. Every clause that asks answers through this one function, so
    /// that the slice of shared memory changes it alone.
    pub(crate) fn is_shared_array_buffer(&self, _buffer: ObjectRef) -> bool {
        false
    }

    /// IsDetachedBuffer ( arrayBuffer ) (`#sec-isdetachedbuffer`): [[ArrayBufferData]] is null.
    pub(crate) fn is_detached_buffer(&mut self, buffer: ObjectRef) -> Completion<bool> {
        Ok(self.engine_array_buffer(buffer)?.data.is_none())
    }

    /// ArrayBufferByteLength ( arrayBuffer, order ) (`#sec-arraybufferbytelength`) of a buffer
    /// that is not shared: [[ArrayBufferByteLength]], which is the length of the data block and 0
    /// once the buffer is detached.
    pub(crate) fn array_buffer_byte_length(&mut self, buffer: ObjectRef) -> Completion<usize> {
        Ok(self
            .engine_array_buffer(buffer)?
            .data
            .as_ref()
            .map_or(0, |data| data.len()))
    }

    /// IsFixedLengthArrayBuffer ( arrayBuffer ) (`#sec-isfixedlengtharraybuffer`): there is no
    /// [[ArrayBufferMaxByteLength]] internal slot.
    pub(crate) fn is_fixed_length_array_buffer(&mut self, buffer: ObjectRef) -> Completion<bool> {
        Ok(self.engine_array_buffer(buffer)?.max_byte_length.is_none())
    }

    /// DetachArrayBuffer ( arrayBuffer [ , key ] ) (`#sec-detacharraybuffer`) of a buffer that
    /// is not shared (step 1: the assertion). `key` is `None` where the caller passes none. The
    /// detach key of every buffer is `undefined`, the spec's empty: a key is a `TypeError`, no
    /// key is accepted. The data block drops, which gives its bytes back to the budget at once.
    pub(crate) fn detach_array_buffer(
        &mut self,
        buffer: ObjectRef,
        key: Option<Value>,
    ) -> Completion<()> {
        // 1. Assert: IsSharedArrayBuffer(arrayBuffer) is false.
        if self.is_shared_array_buffer(buffer) {
            return Err(self.fault());
        }
        // 2. Let expectedKey be arrayBuffer.[[ArrayBufferDetachKey]].
        let expected = self.engine_array_buffer(buffer)?.detach_key;
        let empty = expected == Value::Undefined;
        // 3. If key is present, then a. If expectedKey is empty or SameValue(key, expectedKey)
        // is false, throw a TypeError exception. 4. Else, a. If expectedKey is not empty, throw
        // a TypeError exception.
        let refused = match key {
            Some(key) => empty || !self.same_value(key, expected)?,
            None => !empty,
        };
        if refused {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the detach key does not match the ArrayBuffer's",
            ));
        }
        // 5. Set arrayBuffer.[[ArrayBufferData]] to null. 6. Set
        // arrayBuffer.[[ArrayBufferByteLength]] to 0.
        match self.array_buffer_mut(buffer) {
            Some(record) => record.data = None,
            None => return Err(self.fault()),
        }
        Ok(())
    }

    /// What `Cx::detach_array_buffer` does: DetachArrayBuffer ( buffer ) with no key, after a
    /// `TypeError` for an object that is not an ArrayBuffer (HOST-230).
    pub(crate) fn host_detach_array_buffer(&mut self, buffer: ObjectRef) -> Completion<()> {
        if self.array_buffer_ref(buffer).is_none() || self.is_shared_array_buffer(buffer) {
            return Err(self.throw_error(ErrorKind::TypeError, "the object is not an ArrayBuffer"));
        }
        self.detach_array_buffer(buffer, None)
    }

    /// ArrayBufferCopyAndDetach ( arrayBuffer, newLength, preserveResizability )
    /// (`#sec-arraybuffercopyanddetach`): the new buffer is allocated, filled and charged before
    /// the old one is detached, so a refusal leaves the old buffer as it was. `method` names the
    /// caller in the message of a `TypeError`.
    pub(crate) fn array_buffer_copy_and_detach(
        &mut self,
        array_buffer: Value,
        new_length: Value,
        preserve_resizability: Resizability,
        method: &str,
    ) -> Completion<ObjectRef> {
        // 1. Perform ? RequireInternalSlot(arrayBuffer, [[ArrayBufferData]]).
        let buffer = self.array_buffer_of(array_buffer, method)?;
        // 2. If IsSharedArrayBuffer(arrayBuffer) is true, throw a TypeError exception.
        if self.is_shared_array_buffer(buffer) {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "a SharedArrayBuffer cannot be transferred",
            ));
        }
        // 3. If newLength is undefined, then a. Let newByteLength be
        // arrayBuffer.[[ArrayBufferByteLength]]. 4. Else, a. Let newByteLength be ?
        // ToIndex(newLength).
        let new_byte_length = if new_length == Value::Undefined {
            u64::try_from(self.array_buffer_byte_length(buffer)?).unwrap_or(u64::MAX)
        } else {
            self.to_index(new_length)?
        };
        // 5. If IsDetachedBuffer(arrayBuffer) is true, throw a TypeError exception.
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer is detached"));
        }
        // 6. If preserveResizability is preserve-resizability and
        // IsFixedLengthArrayBuffer(arrayBuffer) is false, then a. Let newMaxByteLength be
        // arrayBuffer.[[ArrayBufferMaxByteLength]]. 7. Else, a. Let newMaxByteLength be empty.
        let max = self.engine_array_buffer(buffer)?.max_byte_length;
        let new_max = match (preserve_resizability, max) {
            (Resizability::Preserve, Some(max)) => Some(u64::try_from(max).unwrap_or(u64::MAX)),
            _ => None,
        };
        // 8. If arrayBuffer.[[ArrayBufferDetachKey]] is not empty, throw a TypeError exception.
        if self.engine_array_buffer(buffer)?.detach_key != Value::Undefined {
            return Err(self.throw_error(ErrorKind::TypeError, "the ArrayBuffer has a detach key"));
        }
        // 9. Let newBuffer be ? AllocateArrayBuffer(%ArrayBuffer%, newByteLength,
        // newMaxByteLength).
        let constructor = self.current_intrinsic(Intrinsic::ArrayBuffer)?;
        let new_buffer = self.allocate_array_buffer(constructor, new_byte_length, new_max)?;
        // 10. Let copyLength be min(newByteLength, arrayBuffer.[[ArrayBufferByteLength]]). 11-13.
        // Perform CopyDataBlockBytes(toBlock, 0, fromBlock, 0, copyLength). The block has
        // `new_byte_length` bytes, which fits a `usize`.
        let old_length = self.array_buffer_byte_length(buffer)?;
        let copy_length =
            usize::try_from(new_byte_length).map_or(old_length, |n| n.min(old_length));
        self.copy_data_block_bytes(buffer, 0, new_buffer, 0, copy_length)?;
        // 15. Perform ! DetachArrayBuffer(arrayBuffer). 16. Return newBuffer.
        self.detach_array_buffer(buffer, None)?;
        Ok(new_buffer)
    }

    /// Steps 11 to 15 of `ArrayBuffer.prototype.resize` (`#sec-arraybuffer.prototype.resize`):
    /// the data block of `buffer` takes the length `new_byte_length`, which the caller has
    /// checked is at most [[ArrayBufferMaxByteLength]]. A shrink keeps the room and the charge;
    /// a growth asks the budget and the allocator for the bytes it adds (and gives them back),
    /// charges a step per 64 bytes, reserves exactly those bytes, charged before they are
    /// reserved, and fills them with zeros. `false` when the budget or the allocator refuses the
    /// growth, with the block as it was and nothing charged: the caller throws the `RangeError`.
    /// A growth the step budget cuts leaves the block as it was too, with nothing reserved. The
    /// block is taken out of the record while it grows, which runs no code.
    pub(crate) fn resize_array_buffer_data(
        &mut self,
        buffer: ObjectRef,
        new_byte_length: usize,
    ) -> Completion<bool> {
        let taken = self
            .array_buffer_mut(buffer)
            .and_then(|record| record.data.take());
        let Some(mut data) = taken else {
            return Err(self.fault());
        };
        let length = data.len();
        let grown = if new_byte_length <= length {
            data.truncate(new_byte_length);
            Ok(true)
        } else {
            let more = new_byte_length - length;
            // The room the growth needs beyond the capacity is asked of the budget and of the
            // allocator and given back (`probe_data_block`) before any step is charged, so a
            // growth no memory allows is the `RangeError` and not a step termination, and a
            // growth the step budget cuts has reserved nothing.
            let beyond = new_byte_length.saturating_sub(data.capacity());
            if beyond > 0
                && self
                    .probe_data_block(u64::try_from(beyond).unwrap_or(u64::MAX))
                    .is_none()
            {
                Ok(false)
            } else {
                match self.charge_bytes_steps(more) {
                    Err(abrupt) => Err(abrupt),
                    Ok(()) => match self.try_reserve_vec_exact(&mut data, more) {
                        Err(_) => Ok(false),
                        Ok(()) => data
                            .extend_zeroed(more)
                            .map(|()| true)
                            .map_err(|Full| self.fault()),
                    },
                }
            }
        };
        match self.array_buffer_mut(buffer) {
            Some(record) => record.data = Some(data),
            None => return Err(self.fault()),
        }
        grown
    }

    /// HostResizeArrayBuffer ( buffer, newByteLength ) (`#sec-hostresizearraybuffer`), HOST-122:
    /// the hook's answer. The values the hook handed out leave the scope when it returns; a
    /// terminated run ignores its answer; a `Throw` whose value holds a stale handle faults the
    /// agent; a termination the hook answered ends the run; then the interrupt flag is read.
    pub(crate) fn call_host_resize_array_buffer(
        &mut self,
        buffer: ObjectRef,
        new_byte_length: u64,
    ) -> Completion<Handled> {
        let start = self.scope.len();
        let answer =
            H::host_resize_array_buffer(&mut HookCx { agent: self }, buffer, new_byte_length);
        self.scope.truncate(start);
        self.running()?;
        let answer = match answer {
            Ok(handled) => Ok(handled),
            Err(Abrupt::Throw(value)) => {
                if self.heap.check_value(value).is_err() {
                    return Err(self.fault());
                }
                Err(Abrupt::Throw(value))
            }
            Err(Abrupt::Terminated(termination)) => return Err(self.terminate(termination)),
        };
        self.check_interrupt()?;
        answer
    }
}

/// The data block against a model on a `Vec<u8>`: the byte copy in both directions at the edges
/// of a 64-byte step, a copy past the end, the zero-fill after a shrink and a growth, the prefix
/// a transfer keeps, and the detach key.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::agent::AgentState;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
    use alloc::vec;
    use alloc::vec::Vec;

    fn entered() -> Agent<NoHooks> {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        agent
    }

    fn make(agent: &mut Agent<NoHooks>, bytes: &[u8]) -> ObjectRef {
        let constructor = agent.current_intrinsic(Intrinsic::ArrayBuffer).unwrap();
        let buffer = agent
            .allocate_array_buffer(constructor, bytes.len() as u64, None)
            .unwrap();
        assert!(agent.write_bytes(buffer, 0, bytes));
        buffer
    }

    fn contents(agent: &Agent<NoHooks>, buffer: ObjectRef, len: usize) -> Vec<u8> {
        agent.read_bytes(buffer, 0, len).unwrap().to_vec()
    }

    fn pattern(len: usize, seed: u8) -> Vec<u8> {
        (0..len)
            .map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed) | 1)
            .collect()
    }

    #[test]
    fn copy_within_one_buffer_matches_memmove() {
        let len = 200;
        let mut agent = entered();
        let b = make(&mut agent, &pattern(len, 3));
        let mut checked = 0;
        for count in [0_usize, 1, 2, 63, 64, 65, 100, 127, 128, 129, 150, 200] {
            let last = len - count;
            let mut starts: Vec<usize> = (0..=last).step_by(11).collect();
            starts.push(last);
            starts.push(last.saturating_sub(1));
            for &src in &starts {
                for &dst in &starts {
                    let mut model = pattern(len, 3);
                    model.copy_within(src..src + count, dst);
                    assert!(agent.write_bytes(b, 0, &pattern(len, 3)));
                    agent.copy_data_block_bytes(b, src, b, dst, count).unwrap();
                    assert_eq!(
                        contents(&agent, b, len),
                        model,
                        "src {src} dst {dst} count {count}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 500);
    }

    #[test]
    fn copy_between_two_buffers_and_to_the_end() {
        let mut agent = entered();
        let a = make(&mut agent, &pattern(130, 5));
        let z = make(&mut agent, &[0; 130]);
        agent.copy_data_block_bytes(a, 3, z, 0, 127).unwrap();
        let mut model = vec![0_u8; 130];
        model[..127].copy_from_slice(&pattern(130, 5)[3..130]);
        assert_eq!(contents(&agent, z, 130), model);
        agent.copy_data_block_bytes(a, 130, z, 130, 0).unwrap();
        assert_eq!(agent.state(), AgentState::Alive);
    }

    #[test]
    fn copy_past_the_end_is_a_fault_not_a_panic() {
        for (src_at, dst_at, count) in [
            (0, 0, 65),
            (1, 0, 64),
            (0, 1, 64),
            (130, 0, 1),
            (usize::MAX, 0, 2),
            (0, usize::MAX, 2),
        ] {
            let mut agent = entered();
            let a = make(&mut agent, &pattern(64, 1));
            let z = make(&mut agent, &[0; 64]);
            let answer = agent.copy_data_block_bytes(a, src_at, z, dst_at, count);
            assert!(
                matches!(answer, Err(Abrupt::Terminated(Termination::EngineFault))),
                "{src_at} {dst_at} {count}: {answer:?}"
            );
            assert_eq!(agent.state(), AgentState::Faulted);
        }
    }

    #[test]
    fn grown_block_is_zero_and_shrink_then_grow_shows_zeros() {
        let mut agent = entered();
        let constructor = agent.current_intrinsic(Intrinsic::ArrayBuffer).unwrap();
        let b = agent
            .allocate_array_buffer(constructor, 100, Some(1000))
            .unwrap();
        assert_eq!(contents(&agent, b, 100), vec![0; 100]);
        assert!(agent.write_bytes(b, 0, &pattern(100, 9)));
        assert!(agent.resize_array_buffer_data(b, 40).unwrap());
        assert_eq!(contents(&agent, b, 40), pattern(100, 9)[..40].to_vec());
        assert!(agent.resize_array_buffer_data(b, 300).unwrap());
        let mut model = pattern(100, 9)[..40].to_vec();
        model.resize(300, 0);
        assert_eq!(contents(&agent, b, 300), model);
        assert!(agent.resize_array_buffer_data(b, 0).unwrap());
        assert!(agent.resize_array_buffer_data(b, 64).unwrap());
        assert_eq!(contents(&agent, b, 64), vec![0; 64]);
    }

    #[test]
    fn transfer_keeps_the_prefix_and_zero_fills() {
        for (old, new) in [
            (100_usize, 150_usize),
            (100, 40),
            (100, 100),
            (100, 0),
            (0, 10),
        ] {
            let mut agent = entered();
            let b = make(&mut agent, &pattern(old, 2));
            let t = agent
                .array_buffer_copy_and_detach(
                    Value::Object(b),
                    Value::Number(new as f64),
                    Resizability::Preserve,
                    "t",
                )
                .unwrap();
            let mut model = pattern(old, 2);
            model.resize(new, 0);
            assert_eq!(contents(&agent, t, new), model, "{old} -> {new}");
            assert!(agent.is_detached_buffer(b).unwrap());
            assert_eq!(agent.array_buffer_byte_length(b).unwrap(), 0);
            assert_eq!(agent.read_bytes(b, 0, 0), None);
        }
    }

    /// The detach key of the record is the one thing no script or host sets yet: set one by hand
    /// and check the key tests of DetachArrayBuffer and ArrayBufferCopyAndDetach.
    #[test]
    fn detach_key_clauses() {
        let mut agent = entered();
        let b = make(&mut agent, &[1, 2, 3]);
        let key = Value::Number(7.0);
        agent.array_buffer_mut(b).unwrap().detach_key = key;
        // A key present and the buffer's is not empty: equal keys detach; no key, or a wrong
        // one, is a TypeError.
        assert!(agent.detach_array_buffer(b, None).is_err());
        assert!(
            agent
                .detach_array_buffer(b, Some(Value::Number(8.0)))
                .is_err()
        );
        assert!(
            agent
                .array_buffer_copy_and_detach(
                    Value::Object(b),
                    Value::Undefined,
                    Resizability::Preserve,
                    "t"
                )
                .is_err()
        );
        assert!(!agent.is_detached_buffer(b).unwrap());
        assert!(agent.detach_array_buffer(b, Some(key)).is_ok());
        assert!(agent.is_detached_buffer(b).unwrap());
        // An empty key: a key is a TypeError.
        let c = make(&mut agent, &[1]);
        assert!(agent.detach_array_buffer(c, Some(key)).is_err());
        assert!(!agent.is_detached_buffer(c).unwrap());
        assert!(agent.detach_array_buffer(c, None).is_ok());
    }
}
