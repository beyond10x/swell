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
        mark.count("object/data_view.rs DataView::trace");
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

#[cfg(test)]
mod tests {
    use super::{DataView, ObjectKind};
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{self, NoHooks};
    use crate::object::ObjectRecord;
    use crate::object::array_buffer::ArrayBuffer;
    use crate::object::ordinary::Ordinary;
    use crate::value::{ObjectRef, Value};
    use crate::{Outcome, Parsed, Source};
    use alloc::boxed::Box;

    /// An agent in an entry of its realm, as the library's tests that call operations directly.
    fn setup() -> (Agent<NoHooks>, crate::Realm) {
        let (mut agent, realm) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        (agent, realm)
    }

    /// An ArrayBuffer of `length` zero bytes, made as the record is made, with no script.
    fn buffer(agent: &mut Agent<NoHooks>, length: u64) -> ObjectRef {
        let Ok(Some(block)) = agent.create_byte_data_block(length, length) else {
            panic!("a block of {length} bytes");
        };
        let record = ObjectRecord::new(
            None,
            ObjectKind::ArrayBuffer(Box::new(ArrayBuffer {
                data: Some(block),
                max_byte_length: None,
                detach_key: Value::Undefined,
            })),
        );
        agent
            .heap
            .new_object(record, ArrayBuffer::box_bytes())
            .unwrap()
    }

    /// A DataView record over `buffer`, made with no script.
    fn view(
        agent: &mut Agent<NoHooks>,
        buffer: ObjectRef,
        byte_offset: usize,
        byte_length: Option<usize>,
    ) -> ObjectRef {
        let record = ObjectRecord::new(
            None,
            ObjectKind::DataView(Box::new(DataView {
                buffer,
                byte_offset,
                byte_length,
            })),
        );
        agent
            .heap
            .new_object(record, DataView::box_bytes())
            .unwrap()
    }

    /// An ordinary object, which is no view and no buffer.
    fn ordinary(agent: &mut Agent<NoHooks>) -> ObjectRef {
        let record = ObjectRecord::new(None, ObjectKind::Ordinary(Ordinary::for_test()));
        agent.heap.new_object(record, 0).unwrap()
    }

    /// Shorten the data block of `buffer` to `to` bytes (what `resize` does to the length).
    fn shrink(agent: &mut Agent<NoHooks>, buffer: ObjectRef, to: usize) {
        match &mut agent.heap.objects.get_mut(buffer.handle).unwrap().kind {
            ObjectKind::ArrayBuffer(record) => record.data.as_mut().unwrap().truncate(to),
            _ => panic!("not a buffer"),
        }
    }

    /// Detach `buffer`.
    fn detach(agent: &mut Agent<NoHooks>, buffer: ObjectRef) {
        match &mut agent.heap.objects.get_mut(buffer.handle).unwrap().kind {
            ObjectKind::ArrayBuffer(record) => record.data = None,
            _ => panic!("not a buffer"),
        }
    }

    /// A record whose `byte_offset + byte_length` passes `usize::MAX`, or whose offset does, is
    /// out of bounds: no panic in a debug build, no wrap that makes it small.
    #[test]
    fn a_sum_past_usize_max_is_out_of_bounds() {
        let (mut agent, _realm) = setup();
        let b = buffer(&mut agent, 8);
        for (offset, length) in [
            (4, Some(usize::MAX)),
            (usize::MAX, Some(1)),
            (usize::MAX, Some(0)),
            (usize::MAX, None),
            (usize::MAX - 3, Some(8)),
            (9, None),
            (9, Some(0)),
        ] {
            let v = view(&mut agent, b, offset, length);
            assert!(agent.is_view_out_of_bounds(v), "{offset} {length:?}");
            assert_eq!(agent.view_byte_length(v), None, "{offset} {length:?}");
        }
    }

    /// The edges of the clause on a buffer of 8 bytes and one of 0 bytes: `auto` at its offset
    /// is in bounds with length 0 (the NOTE of `IsViewOutOfBounds`) and one byte past it is out;
    /// a fixed length reads as stored while the end is inside.
    #[test]
    fn views_at_the_edges_of_the_buffer() {
        let (mut agent, _realm) = setup();
        let eight = buffer(&mut agent, 8);
        let none = buffer(&mut agent, 0);
        for (buffer, offset, length, expected) in [
            (eight, 8, None, Some(0)),
            (eight, 3, None, Some(5)),
            (eight, 0, None, Some(8)),
            (eight, 9, None, None),
            (eight, 8, Some(0), Some(0)),
            (eight, 8, Some(1), None),
            (eight, 7, Some(1), Some(1)),
            (eight, 0, Some(8), Some(8)),
            (eight, 0, Some(9), None),
            (eight, 1, Some(8), None),
            (none, 0, None, Some(0)),
            (none, 0, Some(0), Some(0)),
            (none, 1, None, None),
            (none, 0, Some(1), None),
        ] {
            let v = view(&mut agent, buffer, offset, length);
            assert_eq!(agent.view_byte_length(v), expected, "{offset} {length:?}");
            assert_eq!(
                agent.is_view_out_of_bounds(v),
                expected.is_none(),
                "{offset} {length:?}"
            );
        }
    }

    /// A buffer that shrinks by one byte puts a 0-length view at its end out of bounds, and an
    /// `auto` view at its end too; a buffer that is detached puts every view out.
    #[test]
    fn a_shrunk_or_detached_buffer_puts_views_out() {
        let (mut agent, _realm) = setup();
        let b = buffer(&mut agent, 8);
        let zero = view(&mut agent, b, 8, Some(0));
        let auto = view(&mut agent, b, 8, None);
        let inner = view(&mut agent, b, 4, None);
        let fixed = view(&mut agent, b, 0, Some(8));
        assert_eq!(agent.view_byte_length(zero), Some(0));
        assert_eq!(agent.view_byte_length(auto), Some(0));
        assert_eq!(agent.view_byte_length(inner), Some(4));
        assert_eq!(agent.view_byte_length(fixed), Some(8));
        shrink(&mut agent, b, 7);
        assert_eq!(agent.view_byte_length(zero), None);
        assert_eq!(agent.view_byte_length(auto), None);
        assert_eq!(agent.view_byte_length(inner), Some(3));
        assert_eq!(agent.view_byte_length(fixed), None);
        shrink(&mut agent, b, 3);
        assert_eq!(agent.view_byte_length(inner), None);
        detach(&mut agent, b);
        for v in [zero, auto, inner, fixed] {
            assert!(agent.is_view_out_of_bounds(v));
            assert_eq!(agent.view_byte_length(v), None);
        }
    }

    /// A handle that is not a DataView is out of bounds and has no length; a view whose buffer
    /// handle is no ArrayBuffer (no script makes one) reads as a detached buffer: out of bounds,
    /// no length, no panic.
    #[test]
    fn a_handle_that_is_no_view_or_no_buffer() {
        let (mut agent, _realm) = setup();
        let b = buffer(&mut agent, 8);
        let plain = ordinary(&mut agent);
        for handle in [plain, b] {
            assert!(agent.data_view_ref(handle).is_none());
            assert!(agent.is_view_out_of_bounds(handle));
            assert_eq!(agent.view_byte_length(handle), None);
        }
        let over_plain = view(&mut agent, plain, 0, Some(0));
        let over_view = view(&mut agent, over_plain, 0, None);
        for v in [over_plain, over_view] {
            assert!(agent.is_view_out_of_bounds(v));
            assert_eq!(agent.view_byte_length(v), None);
        }
    }

    /// The DataView that `source` answers, as a record.
    fn made(
        agent: &mut Agent<NoHooks>,
        realm: &crate::Realm,
        source: &str,
    ) -> (usize, Option<usize>) {
        let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        let Ok(Outcome::Normal(root)) = agent.evaluate_script(&script) else {
            panic!("{source} did not complete");
        };
        let Ok(Value::Object(object)) = agent.heap.roots.get(&root) else {
            panic!("{source} did not answer an object");
        };
        let Some(record) = agent.data_view_ref(object) else {
            panic!("{source} did not answer a DataView");
        };
        (record.byte_offset, record.byte_length)
    }

    /// Step 8 of the constructor: [[ByteLength]] is `auto` for a resizable buffer given no
    /// length and the length less the offset for a fixed-length one, which no script can tell
    /// apart (neither length changes, and a detached buffer puts both out of bounds): the stored
    /// forms are read here.
    #[test]
    fn the_constructor_stores_auto_only_for_a_resizable_buffer() {
        let (mut agent, realm) = setup();
        for (source, expected) in [
            ("new DataView(new ArrayBuffer(8), 2)", (2, Some(6))),
            ("new DataView(new ArrayBuffer(8))", (0, Some(8))),
            ("new DataView(new ArrayBuffer(8), 8)", (8, Some(0))),
            (
                "new DataView(new ArrayBuffer(8), 2, undefined)",
                (2, Some(6)),
            ),
            ("new DataView(new ArrayBuffer(8), 2, 3)", (2, Some(3))),
            (
                "new DataView(new ArrayBuffer(8, { maxByteLength: 16 }), 2)",
                (2, None),
            ),
            (
                "new DataView(new ArrayBuffer(8, { maxByteLength: 16 }), 2, undefined)",
                (2, None),
            ),
            (
                "new DataView(new ArrayBuffer(8, { maxByteLength: 16 }), 2, 3)",
                (2, Some(3)),
            ),
        ] {
            assert_eq!(made(&mut agent, &realm, source), expected, "{source}");
        }
    }

    /// The record lies in a box in the kind, so the record of every object keeps its size (the
    /// pin of `object/generator.rs` is 208): `ObjectRecord` and `DataView` in bytes.
    #[test]
    fn a_data_view_keeps_the_object_record_at_its_size() {
        assert_eq!(
            (size_of::<ObjectRecord>(), size_of::<DataView>()),
            (208, 40)
        );
    }
}
