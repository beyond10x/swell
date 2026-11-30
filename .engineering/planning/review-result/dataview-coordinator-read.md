---
format: aep.planning-md/3
id: review-result:dataview-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit dataview after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:data-view-ground
revision: 1
---
Coordinator's read of the unit `dataview` (`story:data-view-ground`, wave big-4, slice 13)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. The `DataView` constructor of 25.3 with the length-tracking and
out-of-bounds rules (`GetViewByteLength`, `IsViewOutOfBounds`), the accessors `buffer`,
`byteLength` and `byteOffset`, `@@toStringTag`, and `ArrayBuffer.isView` for a DataView.
The `get` and `set` methods are `story:data-view-get-and-set`; their table is an empty
stub that the constructor already installs. Commits on the base `74d2511e` (the wave head
`b85ae4d1` with the ArrayBuffer unit before its correction): `ec267f42` (the unit),
`182f0e93` (the correction), `1297208a` (the wave branch at `e3c45084` taken) and
`3f1b7c87` (the ArrayBuffer trace site).

Pass 1 (on `ec267f42`): no wrong answer in 20 cases (15 through script, 5 in the
library). Two findings.

- The unit had no test of its own: the story's acceptance was the part run of test262
  alone. 19 mutants of the constructor's steps, the accessors, the two view functions,
  the charge of the box and `DataView::trace` passed every test of the gate and failed
  only the pass's cases.
- The collector's layout test (`mark_phase_calls_every_site_of_the_layout`, `KIND_SITES`)
  listed no trace site for the new kind: an emptied `DataView::trace` failed no library
  test.

Attacked and not broken: the order of effects of the constructor (offset, detach,
length, the prototype read and the second round of checks after it, with a Proxy, a
bound function and a non-object prototype as NewTarget); every kind of length and offset
value; views at and past the end of the buffer, a sum past the word size; views of a
resizable buffer through a shrink, a growth and a detach; 11 kinds of `this` on the 3
accessors; two realms; a collection during the prototype read; the bytes of dropped
views; sweeps of the memory budget and the step budget.

Correction (`182f0e93`, 4 files, 862 added lines): the pass's cases are the unit's
(`crates/swell/tests/builtins_data_view.rs`, 15 tests; a module of 6 library tests in
`object/data_view.rs`), cut to the weight bounds (the loop of views is 1,000 views in the
default mode and 12 with a collection at every safe point, where 1,000 took 107 CPU
seconds); the site of `DataView::trace` is in the layout test; a library test tells a
fixed-length view from an `auto` view through the stored length, the one mutant the pass
called equivalent. `3f1b7c87` adds the site of the ArrayBuffer kind, which had a trace
function and no site. 21 of the pass's 21 mutants and the removed ArrayBuffer count each
fail a named test; the mutants ran on the tree before the merge.

The merge of the wave branch (`1297208a`): nine files in conflict, settled by the unit in
the commit's body: the shared lists take the unit's entries after the wave's last entry
(`object/array.rs`, `object/mod.rs`, `realm/global_object.rs`, `realm/intrinsics.rs`,
`heap/collect.rs`), the wave's file whole for `conformance/host/requirements.txt` and
`crates/test262/src/host.rs`, the places regenerated (406: the wave's 402 and the 4 of
DataView) and the sizes line set from the test's print (`[207, 199]`). A DataView holds
its buffer through its trace and has no entry in `AfterMark`.

Results the unit reports on `3f1b7c87`: default mode, the main filter 53 passed, the
library filter 57 passed, `swell-test262` 99 passed; with a collection at every safe
point 52, 50 and 99 passed; `cargo fmt` and clippy exit 0; the part run reads `passed
4588 bound 4588 B 4517 F 71 R 0`. CPU seconds of each case alone: at most 0.86 in the
default mode and 0.99 with a collection at every safe point, read before the merge.

Not done by the unit: the per-test CPU after the merge; one library test's CPU in the
default mode; `task gate-selftest-check`, a full run of test262 and `task
test-realm-sizes` (ordered not to run them).

Outside the story's writes: one line removed in `object/builtin_function.rs` (an
`expect(dead_code)` that names this story and is unfulfilled once the variant is made);
the count of the ArrayBuffer site in `object/array_buffer.rs` and `heap/collect.rs`.

Read by the coordinator on `3f1b7c87`: the reports, the pass, the diff stat against the
wave head. Not run by the coordinator: the gate and the full run. For the merge: the
wave moved after `e3c45084` (two merges that add no place); the sizes line and the
places are checked on the merged tree. The changelog line is the coordinator's to write.
