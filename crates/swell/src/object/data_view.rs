//! The DataView record and its view records (ECMA-262 25.3, `#sec-dataview-objects`), written by
//! `story:data-view-ground`.
//!
//! A DataView is an ordinary object with the internal slots [[DataView]], [[ViewedArrayBuffer]],
//! [[ByteLength]] and [[ByteOffset]] (`#sec-properties-of-dataview-instances`); it has no
//! exotic internal method. The record is boxed in [`ObjectKind::DataView`], as an ArrayBuffer's
//! is, so the kind adds no bytes to every object.
//!
//! Whether the view is out of bounds, and its length, are never stored: they are read from the
//! buffer's current length each time, through the DataView With Buffer Witness Record
//! (`#sec-dataview-with-buffer-witness-records`) that [`Agent::view_byte_length`] and
//! [`Agent::is_view_out_of_bounds`] make from one read of the buffer. The lengths and offsets
//! are `usize`; the constructor refuses what does not fit with the `RangeError` the clause
//! names.

use super::ObjectKind;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::value::ObjectRef;

/// A DataView instance (`#sec-properties-of-dataview-instances`).
pub(crate) struct DataView {
    /// [[ViewedArrayBuffer]]: an ArrayBuffer, kept alive by [`DataView::trace`].
    pub(crate) buffer: ObjectRef,
    /// [[ByteOffset]].
    pub(crate) byte_offset: usize,
    /// [[ByteLength]]: `None` is `auto`, a view of a resizable buffer made without a length.
    pub(crate) byte_length: Option<usize>,
}

impl DataView {
    /// Mark what the record keeps alive: the buffer.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.object(self.buffer);
    }

    /// The bytes of the box of the record, charged with the object.
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<DataView>()).unwrap_or(u64::MAX)
    }
}

impl<H: Host> Agent<H> {
    /// The record of `view` when it is a DataView, that is, has a [[DataView]] internal slot
    /// (RequireInternalSlot, `#sec-requireinternalslot`).
    pub(crate) fn data_view_ref(&self, view: ObjectRef) -> Option<&DataView> {
        match &self.heap.objects.get(view.handle).ok()?.kind {
            ObjectKind::DataView(record) => Some(record),
            _ => None,
        }
    }

    /// The length of the buffer a witness record caches: `None` is "detached".
    fn data_view_buffer_length(&self, buffer: ObjectRef) -> Option<usize> {
        let record = self.array_buffer_ref(buffer)?;
        record.data.as_ref().map(|data| data.len())
    }

    /// MakeDataViewWithBufferWitnessRecord ( obj, order ) (`#sec-makedataviewwithbufferwitnessrecord`),
    /// as the pair of the record's [[Object]] fields that the other operations read:
    /// the DataView and [[CachedBufferByteLength]] (`None` for detached). `None` for a handle
    /// that is not a DataView.
    fn data_view_witness(&self, view: ObjectRef) -> Option<(&DataView, Option<usize>)> {
        let record = self.data_view_ref(view)?;
        Some((record, self.data_view_buffer_length(record.buffer)))
    }

    /// IsViewOutOfBounds ( viewRecord ) (`#sec-isviewoutofbounds`) of a record made now. A
    /// handle that is not a DataView is out of bounds: the callers have checked the slot, so
    /// the answer there only keeps a broken invariant from reading a byte.
    pub(crate) fn is_view_out_of_bounds(&self, view: ObjectRef) -> bool {
        let Some((record, cached)) = self.data_view_witness(view) else {
            return true;
        };
        // 2. Let bufferByteLength be viewRecord.[[CachedBufferByteLength]]. 3. If
        // IsDetachedBuffer(view.[[ViewedArrayBuffer]]) is true, return true.
        let Some(buffer_length) = cached else {
            return true;
        };
        // 5. Let byteOffsetStart be view.[[ByteOffset]]. 6. If view.[[ByteLength]] is auto, let
        // byteOffsetEnd be bufferByteLength; 7. else let it be byteOffsetStart +
        // view.[[ByteLength]]. A sum that does not fit a usize is above every length.
        let start = record.byte_offset;
        let end = match record.byte_length {
            None => Some(buffer_length),
            Some(length) => start.checked_add(length),
        };
        // 8. If byteOffsetStart > bufferByteLength or byteOffsetEnd > bufferByteLength, return
        // true. (A 0-length view at bufferByteLength is in bounds: the NOTE of the clause.)
        match end {
            Some(end) => start > buffer_length || end > buffer_length,
            None => true,
        }
    }

    /// GetViewByteLength ( viewRecord ) (`#sec-getviewbytelength`) of a record made now, whose
    /// first step asserts that the view is in bounds: `None` where it is out of bounds, so that
    /// a caller that has checked [`Agent::is_view_out_of_bounds`] reads one length and a caller
    /// that has not cannot read past the buffer.
    pub(crate) fn view_byte_length(&self, view: ObjectRef) -> Option<usize> {
        if self.is_view_out_of_bounds(view) {
            return None;
        }
        let (record, cached) = self.data_view_witness(view)?;
        // 3. If view.[[ByteLength]] is not auto, return view.[[ByteLength]].
        if let Some(length) = record.byte_length {
            return Some(length);
        }
        // 5. Let byteOffset be view.[[ByteOffset]]. 6. Let byteLength be
        // viewRecord.[[CachedBufferByteLength]]. 8. Return byteLength - byteOffset. In bounds
        // means byteOffset is at most byteLength, so the subtraction cannot underflow.
        cached?.checked_sub(record.byte_offset)
    }
}
