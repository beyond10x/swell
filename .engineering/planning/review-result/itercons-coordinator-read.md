---
format: aep.planning-md/3
id: review-result:itercons-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit itercons after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:iterator-consumers
revision: 1
---
Coordinator's read of the unit `itercons` (`story:iterator-consumers`, wave big-4,
slice 15) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. The seven consuming methods of `%Iterator.prototype%` (`every`, `find`,
`forEach`, `includes`, `reduce`, `some`, `toArray`) in `builtins/iterator/consumers.rs`,
on the Iterator ground of the wave. Commits on the base `22d28595`: `ee3309f5` (the
unit), `56dfc36d` (the correction) and `63d8d17a` (the wave branch at `1bf45246` taken).

Pass 1 (on `ee3309f5`): 21 cases, none red on the tree as delivered; 31 mutants planted.

- The code matches the pinned draft: five differential cases run a reference written in
  script from the draft beside each method on one logging Proxy and compare the log of
  reads and calls and the answer.
- 28 of the 31 mutants passed the unit's three tests; 30 failed a case of the pass.
- The step charge of each of the six loops was held by no test: the unit's own note said
  that no mutant of a `charge_steps(1)` line turns a test red.
- One mutant (the keep of the record's iterator) was equivalent: the activation of the
  call holds the this value.

Correction (`56dfc36d`). The pass's cases are the unit's, in two files:
`builtins_iterator_consumers_draft.rs` (20 tests: the differentials, the shape, the
callback arguments, the plain Array, another realm, SameValueZero) and
`builtins_iterator_consumers.rs` (7 tests: the collector, the kept stack, the interrupt,
the depth, the memory budget and two step pins). 3 tests before, 27 now.

- `each_loop_charges_one_step_per_round` pins five loops by their step difference
  against the Array method of the same name over n more elements: 1 step an element, the
  call of `next`. `reduce_charges_a_step_for_its_first_read` pins the sixth at 2.
- The memory test reads back the length of a `toArray` result of 150 elements. Its
  doubling loop is gone: the finite script fits the first room of 4,096 bytes at every
  size the unit ran.
- Engine code of the correction: 10 lines of `consumers.rs`. The keep of the record's
  iterator is removed with a sentence on why; the keep of `find`'s value gains a comment.
- 29 mutants fail a named test in the default mode. One more (`find`'s value not kept)
  fails in the mode with a collection at every safe point only.

The merge of the wave branch (`63d8d17a`): the places regenerated (440: the wave's 433
and the unit's seven) and the sizes line set from the test's print (`[222, 218]`); the
count of own String keys of `%Iterator.prototype%` set to 15; the first key list of
`builtins_iterator_ground::iterator_constructor_clauses` gains the seven names after
`take`.

Results the unit reports on `63d8d17a`: default mode, the main filter 156 passed and the
library filter 66; with a collection at every safe point 149 of 150 and 59; `cargo fmt`,
clippy, `host-surface-check` (76 changes) and `host-requirements-check` (235 lines) exit
0. The part run of slice 15 reads `test262-slice 15 224 448 0 0 224 224 0 0`; the
story's check reads `passed 727 bound 727`. Each test alone: at most 0.76 CPU seconds in
the default mode and 1.53 in the lane's collect profile.

One test of another unit is red on the merged tree, in the mode with a collection at
every safe point only:
`builtins_iterator_statics::a_chunk_buffer_is_charged_to_the_memory_budget`.
Its room of 8 KiB is fitted to the realm's
size; the seven function objects of this unit pass it. It is green on the wave branch
alone. It goes to the unit of
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`, which is
running; the wave branch carries it red in that mode until that unit merges.

Not done by the unit: `task test-realm-sizes` after the correction (the memory test ran
alone at sizes 0, 4, 64, 128 and 200 in the default mode and 0, 128 and 200 with
collections), `task gate-selftest-check`, `task check` and a full run of test262. The
unit's sub-agent made one call of a Python interpreter's version flag, against the
repository's rule; no file came of it.

Read by the coordinator on `63d8d17a`: the reports, the pass, the correction's diff
against the first delivery (4 files, 1,172 lines added) and its engine part line by
line. Not run by the coordinator: the gate and the full run. The step pins read a
difference against the Array methods, so a change of the Array methods' charge moves
them too.
