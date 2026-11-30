---
format: aep.planning-md/3
id: review-result:tasort-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tasort after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-sort-and-copies
revision: 1
---
Coordinator's read of the unit `tasort` (`story:typed-array-sort-and-copies`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `sort`, `toReversed`, `toSorted` and `with` of `%TypedArray%.prototype`,
in `builtins/typed_array/sort_copies.rs`, on the typed array ground of the wave. Commits
on the base `faebee43` (the wave branch at `1844b324` with the ground before its
correction): `a9afce6a` (the unit), `87c11230` (the correction), `4f3189e7` (the full
counts) and `7d866149` (the corrected ground and the wave branch taken).

Pass 1 (on `a9afce6a`): 25 cases, one red; verdict red.

- A `BigInt64Array` or `BigUint64Array` of 65,536 elements under a memory budget of 4 MiB
  ended in `Terminated(MemoryBudget)` on `sort`, `toSorted`, `toReversed` and `with`: three
  loops made one BigInt an element and ran no call, so no safe point lay in them.
- Seven of the pass's 13 mutants passed the unit's five tests: the merge taking an equal
  answer as greater, `-0` equal to `+0`, NaN first, `BigUint64` compared as signed, the NaN
  answer of a comparator kept, `with` converting after the range check, the first list not
  given back when the second is refused.
- Two notes: two mutants of the brief are equivalent (every argument is rooted before a
  safe point), and five `keep` calls are held by no test.

Correction (`87c11230`, 4 files, 1,849 lines added, 97 removed).

- The write of a sort, the loop of `toReversed` and the loop of `with` move the bytes of
  the elements and make no value. A BigInt is made in one place, as an argument of a
  comparator, where the call is a safe point. The module's doc comment says so.
- The two lists of a sort hold 8 bytes an element (16 before). With 16, a sort with a
  comparator over 65,536 BigInts under 4 MiB still ended in the memory budget, while a
  script loop with the same number of calls answered: the lists count as live heap and
  raise the size of the garbage a collection waits for.
- The pass's cases are the unit's: 25 tests in `typed_array_sort_copies.rs`. Of 21 mutants
  17 each fail a named test (three of them with a collection at every safe point). Four
  are equivalent and have a sentence each in the module's doc comment: the NaN answer of a
  comparator kept (the merge asks only whether the answer is greater than zero; the pass
  counted it as killed by the case that was red on the head for finding 1), the two keeps
  of the arguments of a comparator, and the keep of the result of `toReversed`.
- In `create.rs` one helper of the ground the unit no longer calls gets its mark
  `expect(dead_code)` back.

Results the unit reports on `87c11230`: the unit's filter with `builtins_symbol_values`
37 passed in the default mode and 36 with a collection at every safe point; clippy and
`cargo fmt` exit 0; the part run reads `passed 3093 bound 3093 B 3012 F 81 R 0`. CPU
seconds of each test alone: at most about 0.6 in the default mode (the file adds about
2.5), at most 1.25 with a collection at every safe point (five tests over 1 s; the bound
is 2). Readings outside the gate: 2^20 elements under 64 MiB and 2^18 under 16 MiB answer
on all four methods.

The full counts (`4f3189e7`), on the coordinator's read of the correction. At the full
counts six tests were over the bound of 2.5 CPU seconds in the default mode (the sort
with a comparator over 65,536 BigInts 17.8, down to 2.1) and twelve with a collection at
every safe point, seven of them killed at 150 s. Now every test of the file is at most
1.55 CPU seconds alone in the four cells. With a collection at every safe point the full
count is the count of that mode; in the default mode the counts are smaller, and the sort
with a comparator runs 4,096 BigInts, with the reading at 65,536 in its doc comment. One
test is new, 26 in all: a sort of 16,384 BigInts under a budget about 880 KiB over the
settled heap ends in the memory budget when the lists hold 16 bytes an element (the mutant
planted and put back); it is the smallest size at which the budget tells the two apart.

The wave branch taken (`7d866149`, on `693d00d6`): the unit's filter 26 passed in both
modes; the collect step 711 passed, the count 711; `--test main` in the default mode 2,990
passed and 1 failed, `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`
(26 steps, 640,206 to 699,716 bytes where the test allows less than 16,000): a growth of
an arena at the realm's size of 517 places, in an entry where no code of the unit runs,
green alone on the wave before the merge. It goes to the story of the tests that read the
realm's room.

Open after the unit, not its cause.

- A host function as the comparator over the 65,536 BigInts under 4 MiB ends in
  `Terminated(MemoryBudget)` on `sort` and `toSorted`: a host call is not a safe point.
  It belongs to the backlog draft
  `story:a-native-loop-that-makes-a-value-an-element-does-not-outrun-the-collector`.
- The test of `bigint_arithmetic` named above, red at 517 places.

Not done by the unit: `task test-realm-sizes` was not run (the lane runs on the wave).

Read by the coordinator: the reports, the pass, its mutant log for the mutant the two
disagree on, the diff stat of the correction and the module's doc comment. Not run by the
coordinator: the gate and the full run. The unit wrote the places file (517 places), the
sizes line (266 and 251), the count of the collect rule and the digest of the gate's
planted scripts again on its merge of the wave branch.
