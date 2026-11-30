---
format: aep.planning-md/3
id: review-result:dispcore-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit dispcore after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:resources-symbols-suppressed-error-and-disposal-core
revision: 1
---
Coordinator's read of the unit `dispcore`
(`story:resources-symbols-suppressed-error-and-disposal-core`, wave big-4, slice 15) after
one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the wave
branch.

What the unit is. The ground of explicit resource management: the well-known symbols
`Symbol.dispose` and `Symbol.asyncDispose` (the 14th and 15th), `SuppressedError` with
`ErrorKind::SuppressedError`, `%Iterator.prototype%[@@dispose]`,
`%AsyncIteratorPrototype%[@@asyncDispose]`, and one file, `ops/disposal.rs`, that the
later stories of the slice call: the record of a resource, the charged list, the sync
disposal, the resumable async disposal (`DisposalProgress`), and the bodies of the stack
methods behind one object kind for both stacks. Two commits on the base `45981326`:
`3d729192` and `e0a63b20` (the correction). 20 files, 3255 added lines, 37 removed.

Pass 1 (on `3d729192`): three defects of the unit, one older flaky test, ten mutants
planted and all failing a test (five of them only a case of the pass).

- Defect (blocks every async caller): `dispose_async_next` stored the error of a method
  that threw in its progress and held nothing while the next method of the same call ran.
  A collection in that method freed the error. Red in the default mode with a method that
  collects; red with a collection at every safe point in two more cases.
- Defect: `dispose_resources_sync` reserved `5n + 2` kept entries and needs `5n + 3` in
  the last throwing round with a pending throw. A keep beyond the reserve grows a list
  outside the memory budget.
- Defect: a termination handed in as the completion called the methods and was replaced
  by the first method's throw.
- Older, not the unit's: the library test
  `a_rehash_in_place_counts_no_byte_toward_the_next_collection` of the weak collections
  fails in some runs of the shared-process library run, on the base too. A backlog draft
  holds it.

Correction (`e0a63b20`, two files: `ops/disposal.rs` and the unit's integration test):
`dispose_async_next` keeps the values of the list, the pending completion and each error
it makes, in a room of `5n + 3` entries reserved and charged before the first method
runs; the sync form reserves the same. A termination handed in is answered at once, with
no method called, by the sync form and by the first call of the async form. The doc
comments say what the function holds during a call and what the owner of a progress must
trace while the disposal waits. The 23 cases of the pass are the unit's, in a module
`cases`; two tests are new (the reserve of the async form, and values that only the
progress holds across a method that collects). The table of 216 lists runs every 17th
list with a collection at every safe point. Twelve mutants each fail a named test.

Results the unit reports on `e0a63b20`: the library filter `disposal` 25 passed in both
modes; the whole library 363 passed in the default mode and 337 with a collection at
every safe point; its integration filter 77 and 76 passed; `swell-test262` 87 passed;
`cargo fmt` and clippy exit 0. The slowest case takes 0.178 s in the default mode and
1.325 s with a collection at every safe point.

Not run on `e0a63b20`: the part run of test262. The run on `3d729192` read
`test262-slice 15 43 86 0 0 43 43 0 0` and `passed 546 bound 546 B 505 F 41 R 0`. The
correction changes the inside of `ops/disposal.rs`, which no script reaches before the
stacks and the `using` declarations, and tests. The coordinator merges without a second
part run; the next full run on the wave branch is the check.

Read by the coordinator on `e0a63b20`: the diff of `ops/disposal.rs` outside its tests
between the two commits, and the reports. Not run by the coordinator: the gate and the
full run. For the merge: the stories of `DisposableStack` and of the `using`
declarations were started on `3d729192` and take the correction through the wave branch;
the first of them drops the `expect(dead_code)` of `ops/disposal.rs`. The texts for the
host interface and the engine document are the coordinator's to write.
