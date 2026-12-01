---
format: aep.planning-md/3
id: review-result:tamap-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tamap after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-map-and-filter
revision: 1
---
Coordinator's read of the unit `tamap` (`story:typed-array-map-and-filter`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `map` and `filter` of `%TypedArray%.prototype`, in
`builtins/typed_array/map_filter.rs`, on the typed array ground of the wave. Commits on the
base `faebee43` (the wave branch at `1844b324` with the ground before its correction):
`6dd2e104` (the unit), `f1b24450` (the correction) and `645a8c56` (the corrected ground and
the wave branch taken).

Pass 1 (on `6dd2e104`): 14 cases, none red; 12 mutants planted.

- 6 failed a test of the unit (5 behaviour mutants and the unkept result of `map` with a
  collection at every safe point).
- `thisArg` not passed, in each method: none of the unit's five tests failed.
- The index off by one, in each method: one test failed, by chance.
- The charge of the kept room an element of `filter` removed: none failed.
- 3 passed every test, the pass's cases included: the reservation of the slot of `filter`'s
  result, the keep of that result across the copy, the keep of `map`'s answer across its
  conversion.
- A note: the unit had measured wall seconds, not CPU seconds.

Attacked and not broken: the kept stack under nested `filter`, `map`, `sort` with a
comparator and `JSON.stringify` to depth 50, with a throw at each element; 141 builtins
that throw or catch inside the callback; the clause order and the species constructor
(a shorter result, another element type, the other content type, the source itself, a
result that shrinks or detaches); a callback that shrinks or detaches the source or the
result; callables of four kinds with a collection at every safe point; the step, interrupt
and memory budgets; the heap after 125 rounds; the shape.

Correction (`f1b24450`). The pass's 14 cases are the unit's (19 tests). Eleven mutants each
fail a named test; the pure move of `map`'s species call behind the walk, which the pass
had planted with an added round of callbacks, fails four. The three lines no cheap test
can hold are named in the module's doc comment with the root that holds each value.

Results the unit reports on `f1b24450`: the filter of `typed_array_map_filter` and
`builtins_symbol_values` 31 passed in the default mode and 30 with a collection at every
safe point; clippy and `cargo fmt` exit 0; the part run reads
`passed 3186 bound 3186 B 3012 F 174 R 0`. CPU seconds of each test alone (user plus
system): at most 1.04 in the default mode, 1.68 for the file; at most 1.10 with a
collection at every safe point, 5.30 for the file. The collect rule keeps 655 tests (652
before the correction).

Not done by the unit: the three charge mutants of its first round were not planted again
(the two tests that count the steps of an element passed on the head); the part run for
each mutant; `task test-realm-sizes` after the correction (no place changed).

Read by the coordinator: the reports, the pass, the diff stat of the unit (7 files). Not
run by the coordinator: the gate and the full run. The places file, the sizes line and
the count of the collect rule are regenerated at the merge into the wave branch, since
eleven units add places beside this one.
