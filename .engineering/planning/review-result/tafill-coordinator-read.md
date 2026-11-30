---
format: aep.planning-md/3
id: review-result:tafill-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tafill after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-fill-copywithin-reverse
revision: 1
---
Coordinator's read of the unit `tafill` (`story:typed-array-fill-copywithin-reverse`, wave
big-4, slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. `copyWithin`, `fill` and `reverse` of `%TypedArray%.prototype`, in
`builtins/typed_array/fill_copy_reverse.rs`, on the typed array ground of the wave.
Commits on the base `faebee43` (the wave branch at `1844b324` with the ground before its
correction): `70522245` (the unit), `bad0fc50` (the correction) and `469fc9af` (the
corrected ground and the wave branch taken).

Pass 1 (on `70522245`): 15 cases in both modes, none red; verdict green with three notes.

- 1,872 model cases for 12 element types agree with the bytes of a model; no fault is
  reachable by a script; no BigInt is made an element (65,536 elements answer under
  4 MiB above the array for the three methods).
- Eight of 16 mutants passed the unit's four tests: `reverse` over one pair too many, the
  count not clamped by the target, the offset dropped in `fill` and twice in `reverse`,
  `fill` converting its value after `start` and `end`, `copyWithin` validating also at a
  count of 0, the count not clamped by the start.
- The keep of the array is held by no test: the activation holds `this`.
- `cargo fmt` differences in the pass's own files.

Correction (`bad0fc50`). The source file changes in comments only (16 lines): the keep
and each checked product or sum of a fault path say what holds them or that no script
reaches them. The pass's cases are the unit's: 13 tests. 18 mutants each fail a named
test in the default mode, the copy forward only (in `object/array_buffer.rs`) among them;
the keep of the array has none and is named in the module's doc comment.

Results the unit reports on `bad0fc50`: the unit's filter 13 passed in the default mode,
`builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part run reads
`passed 3155 bound 3155 B 3012 F 143 R 0`. CPU seconds of each test alone: at most 0.58
in the default mode (the file adds 2.0), at most 1.18 with a collection at every safe
point (one test over 1 s; the bound is 2), where the model tests run a smaller sample.
The collect rule keeps 653 tests (652 before the correction).

Not done by the unit: the mutants were not planted with a collection at every safe
point. `task test-realm-sizes` was not run after the correction (no place changed).

Read by the coordinator: the reports, the pass, the diff stat of the correction (3 files).
Not run by the coordinator: the gate and the full run. The places file, the sizes line
and the count of the collect rule are regenerated at the merge into the wave branch,
since eleven units add places beside this one.
