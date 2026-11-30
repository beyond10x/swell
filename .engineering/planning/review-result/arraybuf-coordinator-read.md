---
format: aep.planning-md/3
id: review-result:arraybuf-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit arraybuf after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:array-buffer
revision: 1
---
Coordinator's read of the unit `arraybuf` (`story:array-buffer`, wave big-4, slice 13)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. `ArrayBuffer` in full: the record of a buffer with its data block
(`object/array_buffer.rs`), `%ArrayBuffer%` with `maxByteLength`, `isView` and
`@@species`, the accessors `byteLength`, `maxByteLength`, `resizable` and `detached`,
`slice`, `resize`, `transfer`, `transferToFixedLength`, detaching, the hook
`host_resize_array_buffer`, and `Cx::detach_array_buffer` with the runner's
`$262.detachArrayBuffer`. A data block that the memory budget or the allocator refuses is
a `RangeError` the script can catch, with the agent `Alive`; a zero-fill and a copy
charge one step per 64 bytes before the work. The unit lays the empty groups of
`builtins/typed_array/` and `builtins/data_view/`. Two commits on the base `46146a3f`:
`e4a47b63` and `cb167e36` (the correction). 24 files, 2785 added lines, 17 removed.

Pass 1 (on `e4a47b63`): two defects, one decision, one note on the record's charge, five
mutants no test caught.

- Defect: the probe of `maxByteLength` ran after the block of the length was made, so a
  resizable buffer at its max needed room for two blocks, and a transfer for three.
- Defect: a resize that the step budget cut left its reserved capacity charged (heap
  bytes after a collection 1,453,525 where 404,949 were read before).
- Decision asked for: `host_resize_array_buffer` answering `Handled` leaves `byteLength`
  as it was, because a hook has no method that sets a buffer's length.
- Note: for 72 budgets under the edge of `new ArrayBuffer(4096)` the run ends in
  `Terminated(MemoryBudget)`, because the record of the object is charged after the block.
- Mutants that passed the unit's tests: no zero-fill; no backward copy; the check of the
  max after the prototype read; a resize working below the max only; a transfer of a
  fixed buffer keeping a max.

Correction (`cb167e36`): the probe of the max runs before the block of the length, so the
peak is one block of `max`, and a transfer needs the old block and one more. Both
refusals are a `RangeError`, so the order of the two steps shows to no script. A resize
probes the bytes beyond its capacity, then charges its steps, then reserves; a run cut
by the step budget in `resize`, `transfer`, `transferToFixedLength` or `slice` leaves the
lengths and the heap bytes as before. `Handled` is decided by the coordinator: the engine
leaves the buffer as it was and adds no method to the hook's context; the doc comment of
the hook and the test of HOST-122 say so. The record's refusal stays a termination, as
for every object, and the text of HOST-232 says so. The pass's cases are the unit's
(one dropped as a repeat), six of them as lib tests of `object/array_buffer.rs`. The five
mutants each fail a named test.

Results the unit reports on `cb167e36`: its filter 42 passed in the default mode and 41
with a collection at every safe point; `swell-test262` 87 passed; `cargo fmt` and clippy
exit 0. The slowest case takes 0.756 s in the default mode and 1.727 s with a collection
at every safe point. The part run: `passed 8415 bound 8415 B 8268 F 147 R 0`.

Read by the coordinator on `cb167e36`: the diff of `object/array_buffer.rs`,
`host/hooks.rs` and `heap/accounting.rs` between the two commits, and the reports. Not
run by the coordinator: the gate and the full run. For the merge: the lines of HOST-230
and HOST-231 need their text in the host interface, which the coordinator writes with
HOST-232 and the note on HOST-122; the two ground stories of the typed arrays were
started on `e4a47b63` and take the correction through the wave branch. Kept for those
stories: the bytes of a buffer cannot be read from a script before them, so the checks
of bytes are lib tests until then.
