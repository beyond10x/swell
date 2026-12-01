---
format: aep.planning-md/3
id: review-result:tafrom-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tafrom after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-from-and-of
revision: 1
---
Coordinator's read of the unit `tafrom` (`story:typed-array-from-and-of`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `from` and `of` of `%TypedArray%`, in
`builtins/typed_array/from_of.rs`, on the typed array ground of the wave. Commits on the
base `faebee43`: `b643650b` (the unit), `6dde1477` (the wave branch taken at `1820d214`),
`52cf8854` (the correction), `7e07be5e` (the test of the catch-up's call) and `413affe5`
(the wave branch taken at `a0ef91ca`, with the generated values written again).

Pass 1 (on `b643650b`): 25 cases in both modes, none red; verdict green with four notes.

- No defect of the code and no fault a script reaches; nests 100 deep through the mapper,
  `next`, `valueOf`, `of` and a getter of an array-like end without a fault.
- Seven mutants passed the unit's four tests: `thisArg` dropped, the mapper called while
  the values are collected, a `null` `@@iterator` taken as not callable, `return` called
  when `next` throws, the length of the array-like read after the target is made,
  `from.length` 0, `of.length` 1.
- The charge of the list was held with a collection at every safe point only.
- `LIST_MARGIN` is 64 and a margin of 2 passed every test.
- Two keeps are held by no test.

Correction (`52cf8854` and `7e07be5e`).

- The pass's cases are the unit's: 27 tests in `typed_array_from_of.rs` and three library
  tests. 16 behaviour mutants and 7 keep mutants each fail a named test, the seven of the
  pass among them.
- The margin. The unit found that a call of `next` that keeps more slots than the margin
  pushes into a full kept stack, which grows by doubling and charges nothing: the list of
  `from` could grow into room no budget saw. `Agent::charge_kept_capacity`, private to the
  file, runs after every call of `next` and charges the room for the slots the stack grew
  by. Two library tests hold the function (the charge, once; the refusal in the memory
  budget), and a third holds its call in the loop by a counter of the test build: a `next`
  that recurses 100 deep through `String.prototype.replace` charges more slots than the
  margin, one that does not recurse charges none; with the call removed it reads
  `0 slots charged`. It runs in the default mode only. No memory budget tells the call
  apart: the builtins of the nest charge rooms of their own while they run, and that peak
  is the one the budget sees.
- With the catch-up no answer changes with the value of the margin, so the seven margin
  and reservation mutants are equivalent; the constant's doc comment says so. Two keeps
  (of the iterator method, of the mapped value) are named in the module's doc comment with
  the root that holds the value: the activation.
- The case past `reentry_depth` runs on `on_bounded_stack` of the test support.

Results the unit reports on `413affe5`: the unit's filter 27 passed in both modes; the
library tests 3 passed; clippy and `cargo fmt` exit 0; the collect step 716 passed, the
count 716; the part run reads `passed 3123 bound 3123 B 3012 F 111 R 0`. CPU seconds of
each test alone: at most 0.30 in the default mode (the file adds 2.3), at most 1.28 with a
collection at every safe point (four tests over 1 s; the bound is 2).

The generated values, written by the unit as the last of the slice: 519 places, the sizes
of the two parts of the walk 267 and 252, the count of the collect rule 716, the digest of
the gate's planted scripts. The parts of the walk, each alone, two runs, the higher kept:
0.032 and 0.031 CPU seconds in the default mode, 0.075 and 0.068 with a collection at
every safe point at the gate count, 0.134 and 0.093 there at the full count; the bounds
are 1.2, 1.6 and 2.0, so the walk stays at two parts.

Red on the merged tree, not the unit's code: `--test main` in the default mode 3,017
passed and 1 failed, `typed_array_map_filter::the_heap_after_many_calls_is_where_it_was`
(the heap reads 1,161,843 where 1,104,499 is expected: 57,344 bytes, a growth of an arena
at the realm's size of 519 places). The test of `bigint_arithmetic` that was red at 517
places passes at 519. Both go to the story of the tests that read the realm's room.

Not done by the unit: the mutant table was not run again after the last doc change and
the counter. `task test-realm-sizes` was not run (the lane runs on the wave).

Read by the coordinator: the reports, the pass, and the diff of the correction in
`from_of.rs`. The catch-up is the unit's own finding, made while it answered the pass's
note on the margin; it is additive (a charge that was missing) and no second pass was run
on it. Not run by the coordinator: the gate and the full run.
