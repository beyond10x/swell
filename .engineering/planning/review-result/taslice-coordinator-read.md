---
format: aep.planning-md/3
id: review-result:taslice-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit taslice after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-slice-and-subarray
revision: 1
---
Coordinator's read of the unit `taslice` (`story:typed-array-slice-and-subarray`, wave
big-4, slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. `slice` and `subarray` of `%TypedArray%.prototype`, in
`builtins/typed_array/slice_subarray.rs`, on the typed array ground of the wave. Commits on
the base `faebee43` (the wave branch at `1844b324` with the ground before its correction):
`da5794e5` (the unit), `840fda92` (the correction) and `d2582990` (the corrected ground and
the wave branch taken).

Pass 1 (on `da5794e5`): 21 cases, none red; 13 mutants planted.

- 4 behaviour mutants failed one of the unit's four tests.
- 7 failed only a case of the pass: no out-of-bounds check at the second validation, the
  source's byte offset dropped, the overlap test without the comparison of the buffers
  (the bytes of a result in another buffer went into the source's buffer), the form of
  three arguments for a length-tracking source, the element branch taken for equal types,
  the second check made for a count of 0, the byte offset of `subarray` dropped.
- 2 cannot go red: the keep of the result, and `to >= from` for `to > from` (a copy onto
  itself changes no byte).
- A boundary finding: the forward copy of an overlapping `slice` charged one step per 64
  bytes and made 64 reads and 64 writes for it, about 9 microseconds a step against 0.3
  on the branch that moves the block (wall time).
- Two notes: a doc comment that named the wrong branch; the story's counts (one test with
  2^24 bytes, `F 167`) against the unit's (four tests with 2^22, `F 169`).

Attacked and not broken: the twelve fault sites (none reachable); five runs of 150
generated scenarios with shrink, grow and detach inside the conversions and the species
constructor; the clause order; the arguments `subarray` gives the species constructor;
handles with a collection at every safe point; the four budgets; the shape.

Correction (`840fda92`). The forward copy runs in chunks of the smaller of 64 and the
distance between the ranges, through `copy_data_block_bytes`, and charges one step a
chunk; a test counts 1,024, 8,192 and 65,536 steps for 2^16 bytes at the distances 64, 8
and 1. The pass's cases are the unit's (17 tests; its three measurements dropped, two
cases joined with the unit's). 15 mutants each fail a named test; the two that cannot are
named in doc comments.

Results the unit reports on `840fda92`: the filter of the typed array tests and
`builtins_symbol_values` 41 passed in the default mode and 40 with a collection at every
safe point; clippy and `cargo fmt` exit 0; the part run reads
`passed 3181 bound 3181 B 3012 F 169 R 0`. CPU seconds of each test alone (user plus
system): at most 0.90 in the default mode, about 3.2 for the file; at most 1.78 with a
collection at every safe point (the model of two types; the bound is 2). The collect rule
keeps 652 tests, as before the correction.

One difference from the correction's text, taken: the charge is one step a chunk where
the correction offered one step per 64 bytes started; the unit gives the reason (a step
bounds one call) and did not time the distances 1 to 7 against the element branch.

`task test-realm-sizes` on `da5794e5` (the realm with 2 places more): red runs only in
tests older than the unit.

Not done by the unit: the part run for each mutant; `task test-realm-sizes` after the
correction (no place changed).

Read by the coordinator: the reports, the pass, the diff stat of the correction (2 files).
Not run by the coordinator: the gate and the full run. The places file and the sizes line
are regenerated at the merge into the wave branch, since eleven units add places beside
this one.
