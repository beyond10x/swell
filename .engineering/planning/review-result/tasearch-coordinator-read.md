---
format: aep.planning-md/3
id: review-result:tasearch-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tasearch after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-search-and-join
revision: 1
---
Coordinator's read of the unit `tasearch` (`story:typed-array-search-and-join`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and
`toString` of `%TypedArray%.prototype`, in `builtins/typed_array/search.rs`, on the typed
array ground of the wave. Commits on the base `faebee43` (the wave branch at `1844b324`
with the ground before its correction): `c9910d20` (the unit), `c6aada28` (the correction)
and `b55a80d4` (the corrected ground and the wave branch taken).

Pass 1 with its addendum (on `c9910d20`): 9 cases and then one more, 2 red.

- A defect of the code: `includes`, `indexOf`, `lastIndexOf`, `join` and `toLocaleString`
  on a `BigInt64Array` or a `BigUint64Array` made one BigInt an element in a loop that
  reaches no safe point. A search of 2^19 elements ended in `Terminated(MemoryBudget)` at
  64 MiB; the addendum's case ended there for all five methods at 65,536 elements under
  4 MiB above the array.
- Ten mutants passed the unit's two tests: `lastIndexOf` taking `undefined` as absent,
  `at` with the index clamped, `at` without the negative check, the answer for length 0
  given after the conversion (three methods), `includes` and `indexOf` starting at 0,
  `lastIndexOf` without `min(…, length − 1)`, `join(undefined)` with the separator text
  "undefined".
- The story's sentence on the length read again after the conversion of `fromIndex`: the
  pinned draft reads the length once, before. The code follows the draft.

Attacked and not broken: 24 scripts with the answers of another engine; a resize, a
shrink, a growth and a detach inside a conversion; `join` with a long separator against
the array's; the steps `join` charges; the charge given back on every way out; the kept
values with a collection at every safe point; `toString` as the function object of
`Array.prototype.toString` in two realms.

Correction (`c6aada28`), read in the diff of `search.rs` (277 lines).

- The three searches of a BigInt array work the 64 bits of the search value out once
  (`bigint_bits`: a range check, then `swell_num::element::encode_bigint`) and compare
  them with the 64 bits of each element read from the buffer; a value that is no BigInt
  and a BigInt outside the range of the type equal no element. The range check reads as
  the two ranges: for `BigInt64Array` at most 63 bits or the one value -2^63, for
  `BigUint64Array` not negative and at most 64 bits. `includes` answers `true` for
  `undefined` at an index the buffer lost, as the value path did.
- `join` writes the decimal text from the 64 bits (signed for `BigInt64Array`), at the
  charge of a Number element's text. No codec was added.
- `toLocaleString` makes the element (its method is called on it) and looks the method
  up on the prototype of the element's type in the current realm with the element as the
  receiver, which is what GetV finds; the wrapper object GetV made an element is gone.
  The smallest memory budget above an array of 65,536 elements at which the method
  answers went from 11,008 KiB to 5,888 (`BigInt64Array`) and from 10,880 to 3,840
  (`Uint8Array`). The script loop that does the same work needs 5,376 and 4,864 KiB, so
  what is left is the collector's trigger and not the unit's: the trigger counts bytes
  charged, and the arenas charge in doublings.
- The pass's cases are the unit's: 18 tests. Every mutant of the pass and of the
  correction (the comparison through a value again, the range check dropped,
  `BigUint64Array` compared signed, the text signed for `BigUint64Array`, a walk without
  its step, a read without the check of the index) fails a named test in the default
  mode. Two mutants are equivalent and have a sentence each (`at` with `k > length`,
  `lastIndexOf` starting at `length`).

Results the unit reports on `c6aada28`: the filter of `typed_array_search` 18 passed in
each mode, `builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part
run reads `passed 3243 bound 3243 B 3012 F 231 R 0`. CPU seconds of each test alone: at
most 0.52 in the default mode (the file adds about 1.8), at most 1.28 with a collection
at every safe point (four tests over 1 s; the bound is 2). With a collection at every
safe point the tables run on samples (8 of 25 `fromIndex` values, 2 of 11 separators).
The collect rule keeps 653 tests (652 before the correction).

Not done by the unit, and open.

- No test fails when one of the five keeps of the walks is removed (the typed array, the
  separator, the element, the answer of its method, the String made of the answer):
  another root holds each value today. The module's doc comment names the root of each.
- The two answers for `Float16Array` that the pass worked out by hand were checked
  against the clause at the merge of the wave branch, value by value: both stand.
- `task test-realm-sizes` was not run after the correction (no place changed).

Read by the coordinator: the reports, the pass and its addendum, the diff of `search.rs`
of the correction. Not run by the coordinator: the gate and the full run. The places
file, the sizes line and the count of the collect rule are regenerated at the merge into
the wave branch, since eleven units add places beside this one. The seven lines the unit
added to `realm/intrinsics.rs` (the call of `install_to_string`) are kept at a clash.
