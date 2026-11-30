---
format: aep.planning-md/3
id: review-result:taset-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit taset after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-set
revision: 1
---
Coordinator's read of the unit `taset` (`story:typed-array-set`, wave big-4, slice 13)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. `set` of `%TypedArray%.prototype`, in `builtins/typed_array/set.rs`, on
the typed array ground of the wave. Commits on the base `faebee43` (the wave branch at
`1844b324` with the ground before its correction): `248fac08` (the unit), `4fe30076` (the
correction) and `d02d8569` (the corrected ground and the wave branch taken).

Pass 1 (on `248fac08`): 13 cases, 1 red; the bytes of 520 generated cases equalled a
model and no fault was reachable.

- A source of another element type on the target's own buffer was read into a list of 8
  bytes an element, and a list over the budget ended the agent in
  `Terminated(MemoryBudget)`; the clause clones the source's bytes, and a clone that
  cannot be made is a `RangeError`.
- The array-like loop charged two steps an element where the story orders one.
- An array-like of 65,536 Strings or Booleans into a `BigInt64Array` ended in the memory
  budget at 4 MiB above the arrays: the ground's element write made one BigInt record an
  element (the red case). The cause was the ground's, and its correction removes it.
- Eight mutants no test of the unit failed (the target's byte offset dropped, the list
  skipped for a source before the target, the source's length read twice, the two errors
  swapped, the index built with the source's size, the list only for a source at or
  before the target, the list not given back, a byte copy for types of equal size).
- The keep of the object ToObject makes of a primitive source can be held by a test,
  against the unit's first report.

Correction (`4fe30076`), read in the diff of `set.rs` (81 lines).

- A source of another type on the target's own buffer is cloned as the clause says: its
  bytes are charged through `try_new_charged_vec::<u8>` before the clone is made, a
  refused clone is a `RangeError` with the agent alive, and the loop decodes each element
  from the clone. A step is charged for each 64 bytes of the clone and for each element.
- The array-like loop charges one step an element, before the read. The counts are
  pinned: 2 an element for a plain object (the loop's step and the prototype hop of
  `Get`), 1 for a filled Array.
- 17 tests. 18 mutants each fail a named test (17 in the default mode, the keep of the
  wrapper object with a collection at every safe point). Two keeps (of an element's
  value, of the target) are held by no test and say so in the module's doc comment; the
  two comparisons with `+Infinity` are the clause's own steps and equivalent when removed.
- The String and the Boolean source left the BigInt test on the unit's base; they come
  back with the merge of the corrected ground (`d02d8569`).

Results the unit reports on `4fe30076`: the filter of `typed_array_set` 17 passed in each
mode, `builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part run
reads `passed 3114 bound 3114 B 3012 F 102 R 0`. CPU seconds of each test alone: at most
0.57 in the default mode (the file adds about 3.5), at most 1.54 with a collection at
every safe point (one test over 1 s; the bound is 2). The collect rule keeps 653 tests
(652 before the correction).

Not done by the unit: the pass's two cases that measure the story's budget are not taken
in (they are measurements). `task test-realm-sizes` was not run after the correction (no
place changed).

Read by the coordinator: the reports, the pass, the diff of `set.rs` of the correction.
Not run by the coordinator: the gate and the full run. The places file, the sizes line
and the count of the collect rule are regenerated at the merge into the wave branch,
since eleven units add places beside this one.
