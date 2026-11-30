---
format: aep.planning-md/3
id: review-result:jobtokens-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit jobtokens after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:host-job-tokens-and-run-job
revision: 1
---
Coordinator's read of the unit `jobtokens` (`story:host-job-tokens-and-run-job`, wave
big-4, slice 14) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. The generic and the timeout job of the host interface: the tokens the
engine hands to `host_enqueue_generic_job` and `host_enqueue_timeout_job`, and the two
arms of `run_job` that run them (`crates/swell/src/host/job.rs`, `host/hooks.rs`), with
the `compile_fail` blocks of HOST-88 and HOST-151. No caller exists outside tests until
the Atomics story. Commits on the base `cbef53e0`: `b7add7ec` (the unit), `b08ec5fd` (the
correction), `7834d89e` (the wave branch at `65833d94` taken, no conflict) and `740cbe6c`
(three lines of `conformance/host/requirements.txt`).

Pass 1 (on `b7add7ec`): 17 cases, 3 red; 15 mutants planted, 4 passed the unit's tests.

- A generic job cut by the step or the memory budget left its promise fulfilled with only
  the first reactions handed to the hook; the token is spent, so the rest never run.
- The mutants that never release the token's root, leave the scope untruncated, drop the
  last `running()` and enter the first realm each passed the unit's five tests.
- A second token of one promise ends in `Terminated(EngineFault)`; nothing makes two
  tokens of one promise today.
- The enqueue functions take `realm: Option<RealmRef>`; `None` gives a token that
  `run_job` answers `StaleHandle` for.
- The control twin of HOST-88 changed the receiver's type and its name, more than the one
  call.

Rulings of the coordinator on the pass.

- A termination cuts a job where it stands, as it cuts any entry: the promise is settled
  or pending, the reactions that reached the hook are the first of the list in order and
  each once, the token's root is released and the bytes balance. The design says so
  (HOST-151); a host that needs every reaction gives the entry a budget above their
  count.
- One generic token for each promise is the caller's duty; the second ends in an engine
  fault, pinned by a test under that name.

Correction (`b08ec5fd`). All tests are in `crates/swell/src/host/job/tests.rs` (20 tests,
one host type). The three red cases are sweeps that read, for each cut, the answer, the
agent's state, the promise, the reactions at the hook, the root count and the bytes after
a collection against a reference agent. The twins of HOST-88 and HOST-151 keep the
receiver and differ by the call. All 15 mutants fail a test of the unit; five were
planted again on the merged tree (`740cbe6c`) and fail.

Results the unit reports on `740cbe6c`: the library filter 74 passed in the default mode
and 67 with a collection at every safe point; the main filter 79 and 79; the doc tests
of `compile_fail` 13 and 14 in both modes; `cargo fmt`, clippy and `host-surface-check`
exit 0. `host-requirements-check` named HOST-283 on the unit's tree, whose paragraph the
wave branch gained after `65833d94`. The slowest test alone: 0.35 CPU seconds in the
default mode, 0.43 with a collection at every safe point.

Not done by the unit: `task check`, `task gate-selftest-check`, `task test-realm-sizes`
and a full run of test262 (ordered not to run them). The unit adds nothing to the realm.

Read by the coordinator on `740cbe6c`: the reports, the pass, the diff stat against the
wave head (5 files). Not run by the coordinator: the gate and the full run.
