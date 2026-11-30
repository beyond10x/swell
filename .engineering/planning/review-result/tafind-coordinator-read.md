---
format: aep.planning-md/3
id: review-result:tafind-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tafind after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-find-methods
revision: 1
---
Coordinator's read of the unit `tafind` (`story:typed-array-find-methods`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `find`, `findIndex`, `findLast` and `findLastIndex` of
`%TypedArray%.prototype`, in `builtins/typed_array/find.rs`, on the typed array ground of
the wave. Commits on the base `faebee43` (the wave branch at `1844b324` with the ground
before its correction): `1a7b6877` (the unit), `2bdc334c` (the correction) and `6664b3fa`
(the corrected ground and the wave branch taken).

Pass 1 (on `1a7b6877`): 12 cases, none red at the head; the verdict was red for the
mutants the unit's three tests let pass.

- Six mutants of the clause's steps failed only cases of the part run of test262:
  `thisArg` given as `undefined`, the check of the predicate skipped for length 0,
  ToBoolean replaced by `== true`, `findLastIndex` walking up, the third argument given as
  `undefined`, the answer read again after the call.
- The release of the kept stack after the walk removed: no test of the unit failed; a
  case of the pass failed with a collection at every safe point.
- The release after each index removed: no test of the unit failed; a `BigInt64Array` of
  2^16 elements under 5 MiB ended in the memory budget.
- A note: the module's doc comment said the element is read again after the predicate
  has run; the code reads it before the call.
- Three mutants that cannot go red by an answer: the two keeps (the activation of the
  builtin holds `this` and the arguments), and the check of the predicate before `this`
  (both are a `TypeError`; the pass's case tells them apart by the message).
- A fault line (`usize::try_from` of an index below a length) no script reaches.

Attacked and not broken: the clause step by step against the pinned draft; a predicate
that detaches, shrinks or grows the buffer; `-0`, NaN and a BigInt answer across later
allocation; the step budget on 2^17 elements for the four methods; 3,000 throwing and
returning calls with `live_bytes()` equal after each round; the shape.

Correction (`2bdc334c`). The pass's cases are the unit's (14 tests). 17 mutants each fail
a named test; the two keeps are named as equivalent in the module's doc comment, the
fault line has its comment, and the sentence on the read of the element is set right.

Results the unit reports on `2bdc334c`: the filter of `typed_array_find` 14 passed in each
mode, `builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part run
reads `test262 total 3168 0 0 3168 3168 0 0`. CPU seconds of each test alone (user plus
system): at most 0.80 in the default mode, at most 1.64 with a collection at every safe
point (six tests over 1 s; the bound is 2). The collect rule keeps 655 tests (652 before
the correction).

Not done by the unit: after two late edits of the test file (one more line of expected
output, the size of the leak test) only the two release mutants were planted again; the
other 15 were planted before those edits. `task test-realm-sizes` was not run after the
correction (no place changed); on `1a7b6877` it read 14 red runs, all in tests older than
the unit.

Read by the coordinator: the reports, the pass, the diff stat of the unit (7 files). Not
run by the coordinator: the gate and the full run. The places file, the sizes line and
the count of the collect rule are regenerated at the merge into the wave branch, since
eleven units add places beside this one.
