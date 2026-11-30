---
format: aep.planning-md/3
id: review-result:gatetime-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit gatetime after one adversary pass and one correction: ready to merge; the lane slow passes its bound on the forge and gets a story of its own'
relations:
- reviews: story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node
revision: 1
---
Coordinator's read of the unit `gatetime`
(`story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node`, wave big-4) after one
adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. The test steps of `task check` read 145.4 s of their 120 on a loaded build
node. Two causes: the step `test-collect` ran every test of `swell` again with a collection at
every safe point (53.6 s), and the step `test` called `cargo nextest list` three times inside
the clock. The unit keeps in the gate the collect-mode tests a rule names and moves the others
to the lane `slow`, and takes the lists before the clock starts. No engine code. Commits on the
base `1a5c7be2`: `f954f64b` (the unit), `79b10750` (the correction), `9efa3a1b` (the wave
branch at `90124fac` taken) and `52363f38` (the count and the selftest digest of the merged
tree).

Pass 1 (on `f954f64b`): the readings of the report hold (27.6, 40.4 and 31.0 s of 120), the
lane's partition is whole (2,784 tests), the selftest passes. Ten faults planted in what the
collector reaches, each built once in the collect mode:

- The rule's 289 tests failed for 6. An untraced async activation frame, an untraced value of
  a binding an eval added and untraced template objects failed tests of the lane only.
- One (the keep of `JSON.stringify`) failed no test of either mode: older than the unit, filed
  as `story:json-stringify-keep-of-the-open-object-is-held-by-no-test`.
- Nothing held how many tests the rule keeps: the step passed with one test, and the unit's
  script passed four weaker rules.
- The Proxy test cut from 50 to 10 levels passed a walk that keeps only its first ten hops.
- The clock script matched one form of a list call; a stale list was judged by mtime alone; a
  collect-mode test of the lane had no bound below 60 s.

Correction (`79b10750`).

- The rule gains the words `await`, `eval` as a word of its own, `freed`, `keeps`, `alive` and
  the module `tagged_templates`: 548 tests on the unit's head (259 more, 7.9 CPU seconds), 651
  on the merged wave. Each of the nine faults a test catches fails at least one gate test now
  (async frame 24, eval binding 7, templates 4). Of the 259 added tests, 169 are not shown to
  depend on a collection.
- `COLLECT_GATE_COUNT` beside the rule: the step fails when fewer tests pass and prints both
  numbers; the task `collect-gate-count` writes it. A script plants six weaker rules and the
  rule script is red for each.
- The Proxy test walks 10 levels in the gate and 50 in the lane (`SWELL_FULL_COUNTS=1`): a
  walk that keeps 10 or 30 hops fails the lane's run, one that keeps 5 fails both.
- The clock check is a list of the cargo forms the timed steps use and refuses every other,
  also one through a variable: five plants, each refused.
- The step `test` compares each binary's size and time of change with those written beside
  its list, for equality: five stale cases, each refused.
- A test of `slow-test-collect` is bounded at 20 s of wall time; the slowest reads 0.58 s.

Readings of `task check` on `79b10750`, three runs in one pool job on a build node that was
not loaded (loads 12.8 to 14.6): the test steps at 17.5, 16.2 and 16.0 s of 120; the collect
step 548 passed in 1.5 to 1.9 s. The reading on a loaded node after the correction is not
taken; the first delivery's three (at loads 22 to 35) are the last such. The reading of the
merged wave branch is taken at the next join.

On the merged tree (`52363f38`): the selftest reads 162 passed. The collect step reads 648
passed and 3 failed, and the default mode of `swell` 5 failed: budget tests fitted to the
realm's size, which the unit of
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` holds. One test of
another unit reads 2.14 s in the collect step, over the 2 s of a test there:
`block_functions_global::fifty_names_survive_collections_forced_from_traps`.

The lane `slow` on the forge. Its last two runs on the wave branch read 833.1 and 955.5 s of
900 (the part `slow-test262` 503.5 and 624.0, `slow-tests` 145.1 and 145.7, `test-realm-sizes`
155.3 and 158.1, `stack-profiles` 29.2 and 27.7). The second passed the bound before this
unit. The unit's new part reads 10.6 to 14.3 s on 4 test threads on the build node (34.3 to
43.7 CPU seconds). The unit raised no bound and added no job, as ordered. The lane gets a
story of its own.

Not done by the unit: `task check-runner` exits 201 on the head as on the base (the expected
file of test262 is stale on the wave branch until the next join writes it); the pair of runs
against the base was not repeated after the correction.

Read by the coordinator on `52363f38`: the reports, the pass, the diff stat against the wave
branch (25 files, 1,459 lines added, 271 removed; the Taskfile, the collect-mode file, the gate
scripts and one test file) and the rule's text. Not run by the coordinator: the gate and the
lane.
