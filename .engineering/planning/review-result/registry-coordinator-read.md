---
format: aep.planning-md/3
id: review-result:registry-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit registry after two adversary passes and two corrections: ready to merge'
relations:
- reviews: story:finalization-registry-and-cleanup-jobs
revision: 1
---
Coordinator's read of the unit `registry` (`story:finalization-registry-and-cleanup-jobs`,
wave big-4, slice 16) after two adversary passes and two corrections, 2026-11-30. Verdict:
ready to merge into the wave branch.

What the unit is. `FinalizationRegistry` (the constructor, `register`, `unregister`,
`@@toStringTag`), the clearing of its cells by the collector, the hook
`host_enqueue_finalization_registry_cleanup_job` called after the sweep, the `Job` the
host is handed and `Agent::run_job`, which runs CleanupFinalizationRegistry as one entry
with one step budget. Commits on the base `88b4acdf`: `49d74a63` (the unit with its first
correction; the pass read it at `a2966b42`), `cbef53e0` (the wave branch taken),
`542536ca` (the second correction), `371086a6` and `6223c0cf` (the wave branch taken
twice more).

Pass 1 (on `a2966b42`): 25 cases, 8 red in the default mode. Seven findings.

- The step budget was per callback: `Agent::begin` reset the steps at each callback, so
  3,000 callbacks ran under a budget of 2,000.
- `take_emptied_cell` scanned from index 0 and rotated the tail for each cell: ten times
  the cells took 25 to 38 times the time, and the steps did not show it.
- The cells left by a dropped job, a throw or a termination were offered again only when
  another cell of the registry emptied.
- With the registry alive and all cells removed, 31,620 bytes of capacity stayed charged.
- Three mutants passed the unit's tests; one charge had no test; the prepass over the
  marked registries ran at every collection.

Correction 1: one job is one entry with one step budget; the walk of a job is one forward
cursor with tombstoned cells and one close pass, O(n + m); `emptied` is computed at every
collection, so left cells are offered again; the capacity is given back; the prepass runs
only when the mark phase traced a registry; the pass's cases are the unit's.

Pass 2 (on `cbef53e0`): 22 cases, none red. Two mutants passed the unit's tests (a list
compacted by `unregister` while a job runs; the hook called before the sweep). The text of
HOST-130 said "exactly once in that collection", where the code calls the hook 0 times
while the host holds a job of the registry and once again after a dropped job at a
collection that frees nothing. A cell is removed before its callback is called, so a job
cut between the two loses that one cell, as in the draft's CleanupFinalizationRegistry.
An `unregister` in every callback costs steps that grow with the square of the cells.

Ruled on pass 2: the text of HOST-130 changes to the code's reading; the lost cell and
the square of `unregister` stay, said in the rustdoc and pinned by tests.

Correction 2 (`542536ca`, 4 files, 1,175 added lines): the 22 cases are the unit's; the
two mutants and the removed step charge of the walk each fail a named test in both modes;
the test of HOST-130 asserts the three parts of the new text; `steps(4n) <= 17 *
steps(n)` is pinned at 60 and 240 cells; the hook-after-sweep case runs in both modes.

Results the unit reports on its head: see the report of its last merge, which the records
commit names. Each test of `finalization_registry::` alone (57 tests): at most 0.99 CPU
seconds in the default mode (`host_134`) and 0.61 with a collection at every safe point.
The part run of slice 16 reads `passed 915 bound 915 B 870 F 45 R 0`.

Red on the unit's head: `task host-surface-check`, two lines (`Job` changed and `run_job`
new since the last release, not yet named in the changelog; the lines are the
coordinator's, written with the merge). `task test-realm-sizes`, read by pass 2: 5 runs
red, six older tests, none of the unit;
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` takes them.

Not done by the unit: `task gate-selftest-check` and a full run of test262 (ordered not
to run them).

Read by the coordinator: the reports, both passes, the diff stat against the wave head (20
files). Not run by the coordinator: the gate and the full run. The texts of sections 11
and 18 of the host interface, of HOST-129 and HOST-130 and of the collector's design are
the coordinator's, written with the merge. The unit of the host's job tokens is built on
this branch and takes the wave branch after this merge.
