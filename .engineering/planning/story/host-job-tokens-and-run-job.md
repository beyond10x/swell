---
format: aep.planning-md/3
id: story:host-job-tokens-and-run-job
kind: story
status: active
title: A generic or timeout job is a token the host runs with Agent::run_job
summary: Generic and Timeout work for Job, enqueue_generic_job, enqueue_timeout_job, two run_job arms; HOST-88, HOST-151, HOST-154; order 1; after the registry story of slice 16; no cases, guard-jobs.
relations:
- decomposes: epic:slice-14-shared-memory
- depends_on: story:finalization-registry-and-cleanup-jobs
scope:
- confidence: cited
  path: crates/swell/src/compile_fail.rs
- confidence: cited
  path: crates/swell/src/host/agent.rs
- confidence: cited
  path: crates/swell/src/host/hooks.rs
- confidence: inferred
  path: crates/swell/src/host/job.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:19:06Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:19:06Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
---
## Context

Slice 14 (`epic:slice-14-shared-memory`; `docs/design/engine.md` decisions 1, 9 and 11) hands the engine's first generic and timeout jobs to the host: the resolution of an `Atomics.waitAsync` promise and its timeout (`#sec-hostenqueuegenericjob`, `#sec-hostenqueuetimeoutjob`, `#sec-jobs`). The interface has the hooks since slice 1 (`crates/swell/src/host/hooks.rs`: `JobKind`, `host_enqueue_generic_job` and `host_enqueue_timeout_job` as required hooks), but nothing makes a generic or a timeout `Job` and nothing runs one. This story lays that ground and nothing of `Atomics`: the two new kinds of work a `Job` carries, the crate-private way to enqueue a generic or a timeout job, the two arms of `Agent::run_job` that run them, and the three requirements that need no `Atomics` (HOST-88, HOST-151, HOST-154).

It extends slice 16's `story:finalization-registry-and-cleanup-jobs`, which is active on the wave branch, and is cut after that story is merged. Waits for `story:finalization-registry-and-cleanup-jobs` (the coordinator records the edge on the wave branch). That story builds the record and `run_job` this story adds to; on this story's base they are:

- `Job` in `crates/swell/src/host/hooks.rs` with the private fields `agent` (the agent key), `realm` and `work`, `work` a private enum whose one variant is `Cleanup(Root)`; `kind()` is derived from `work` and is no field; `Job` is neither `Clone` nor `Copy`; a dropped `Job` drops its `Root`.
- `Agent::run_job(&mut self, job: Job) -> Result<Outcome<()>, HostError>`, in `crates/swell/src/host/job.rs` or in `host/agent.rs` (this story says "the file slice 16 put it in"): a job of another agent answers `Err(ForeignHandle)`; one outermost entry in the job's realm (`outermost_entry`, steps from 0); the cleanup arm; neither `host_prepare_to_run_job` nor `host_clean_up_after_job`. A job of any other kind answers `Terminated(EngineFault)` there, which is the state this story ends.
- The test `run_job_of_a_job_of_another_agent_answers_foreign_handle` in `crates/swell/tests/finalization_registry.rs`, which is HOST-154.

This story adds no field to `Job`, builds no `Job` struct and no `run_job` of its own, and writes no fallback for a base without slice 16's story.

`story:atomics-wait-notify-and-wait-async` (order 3) is the producer and the second half of the mechanism: the waiter list, and the body of `time_out_waiter`, a function of this story that does nothing yet. It closes HOST-85 and HOST-86 through the public API.

Line numbers in this body are those of `ce8b09cb`; every anchor is found by its name. The story needs nothing of slice 13 and has no case list: `docs/plan/slice-14/` gives it a guard (Acceptance).

## Domain relations

- A job token → its closure: one to one, owned by the token, kept alive while the token lives, released when the token is dropped (`docs/design/host-interface.md` section 11: "A dropped `Job` releases its roots") — inferable (inferred from that sentence and from `Root` in `crates/swell/src/value.rs`, whose drop queues its release at the agent's next safe point; no ess/1 document declares it).
- A job token → its agent: many to one, by the agent key that `Root` and `RealmRef` carry; a token of another agent is a foreign handle (HOST-154) — inferable (inferred from `HostError::ForeignHandle` and `Access::Foreign` in `crates/swell/src/host/agent.rs`).

## Change

Failing tests first: the five lib tests and the two doc tests below are written before the code and fail on the base (`Generic` and `Timeout` are not variants of `work`, `Agent::enqueue_generic_job` does not exist).

- `crates/swell/src/host/hooks.rs`, the private enum `work` of `Job` and its `kind()` (as slice 16 left them), and the doc comment of `Job`: `work` gets the variants `Generic { promise: Root, result: WaitResult }` and `Timeout { promise: Root }`, each placed after `Cleanup`; `kind()` gets the arms `Generic { .. }` answering `JobKind::Generic` and `Timeout { .. }` answering `JobKind::Timeout`; `pub(crate) enum WaitResult { Ok, TimedOut }` beside the enum (the strings `"ok"` and `"timed-out"`). No field of `Job` is added or changed, `WaitResult` is no `Option`, and `Job` stays neither `Clone` nor `Copy`. The constructor is the one slice 16 left; where it makes only a `Cleanup` job, the unit adds one `pub(crate)` constructor for each new variant and names them in the report. The doc comment of `Job` says nothing of "come with slices 10 and 14" (slice 16 may have dropped the words; this story drops what is left).
- `crates/swell/src/host/job.rs` (slice 16 made it, or it is new here with `pub(crate) mod job;` in `crates/swell/src/host/mod.rs` after `pub(crate) mod interrupt;`, line 22): `Agent::enqueue_generic_job(&mut self, promise: ObjectRef, result: WaitResult, realm: Option<RealmRef>)` and `Agent::enqueue_timeout_job(&mut self, promise: ObjectRef, realm: Option<RealmRef>, milliseconds: f64)`, both `pub(crate)`: each makes the `Job` (agent key, realm, the work with a `Root` of the promise) and calls `H::host_enqueue_generic_job` or `H::host_enqueue_timeout_job` through a `HookCx`, the scope truncated after the hook as the other hook calls do (`run_promise_entry` in `crates/swell/src/host/jobs.rs`); `milliseconds` that is negative, NaN or infinite answers `Terminated(EngineFault)` and enqueues nothing (HOST-86 states "non-negative finite"). `Agent::time_out_waiter(&mut self, promise: ObjectRef) -> Result<(), ...>`, `pub(crate)`, which answers `Ok(())` and changes nothing here: there is no waiter list yet, and `story:atomics-wait-notify-and-wait-async` writes its body.
- `Agent::run_job`, in the file slice 16 put it in: two arms in its match on `work`, no wildcard. `Generic { promise, result }` fulfils the promise (`Agent::fulfill_promise`, `crates/swell/src/ops/promise.rs`) with the String of `result`; `Timeout { promise }` calls `Agent::time_out_waiter(promise)`. The cleanup arm is left as slice 16 built it. Everything before the match (the agent key check first, the job's realm and `Err(StaleHandle)` for a stale or released one, the outermost entry whose current realm is the job's, the entry spending at least one step so that `steps_per_entry` of 0 ends it in `Terminated(StepBudget)` with the promise still pending, no `host_prepare_to_run_job`, no `host_clean_up_after_job`: HOST-82 names promise jobs, and a generic job is an HTML task, `docs/design/host-interface.md` section 11) is slice 16's code and is not edited; the unit adds `StaleHandle` only if slice 16's `run_job` does not answer it. The outcome is `Normal(())` for a job that ran to its end; a termination answers `Terminated(reason)` as every entry does; the token is consumed on every path.
- `outermost_entry` is reachable from the file of `run_job` on the base, because slice 16's `run_job` calls it; the arms run inside that entry, so this story adds no call to it. If the unit has to call it from another file (the enqueue functions do not), it adds one `pub(super)` to its definition in `crates/swell/src/host/agent.rs` and names that line in the report.
- `Cx` and `HookCx` get no `run_job` and no method that does what it does (a job runs only when no code runs, `docs/design/engine.md` decision 9). `crates/swell/src/compile_fail.rs`, after `host_150_...`: `host_88_cx_has_no_run_job` and `host_151_hook_cx_has_no_run_job`, each in the twin form of `host_4_hook_cx_cannot_call_construct_or_evaluate_a_script` (a `compile_fail` block that calls `run_job` on the context and a control block that calls `Agent::run_job` and compiles), under `#[cfg(doctest)]` as the others are.
- HOST-154 (a `Job` of agent A given to any call of agent B answers `Err(HostError::ForeignHandle)`): this story writes no test of its own for it. Slice 16's `run_job_of_a_job_of_another_agent_answers_foreign_handle` holds the check in `run_job`, which this story does not change before the match; the Acceptance runs that test on this story's head, and the line for `conformance/host/requirements.txt` names it.
- Tests, five in `crates/swell/src/host/job.rs` (`mod tests`, in the form of the tests at the end of `host/jobs.rs`; the host of the tests records every token the hooks receive), each under 1.5 CPU seconds in both collection modes: `a_generic_job_fulfils_its_promise_with_the_result_when_the_host_runs_it` (nothing is fulfilled before `run_job`; kind `Generic`, the realm of the call; `promise_state` reads `Fulfilled` with `"ok"` after it, and a second token with `TimedOut` gives `"timed-out"`), `a_timeout_job_carries_finite_milliseconds_and_runs_to_normal` (kind `Timeout`, the milliseconds the hook receives; `NaN`, `-1.0` and `f64::INFINITY` each answer `Terminated(EngineFault)` and the hook is not called; `run_job` answers `Normal(())` and the promise stays `Pending`), `a_dropped_job_lets_its_promise_be_collected` (the token dropped unrun, `collect()`, the object count of the heap back to what it was before the promise was made), `run_job_of_a_released_realm_answers_stale_handle_and_runs_nothing` (a `Generic` token of a released realm, in the form of the HOST-192 test of `host/jobs.rs`), and `a_job_that_meets_a_zero_step_budget_leaves_its_promise_pending` (`Terminated(StepBudget)`, the promise `Pending`, the next entry gets the whole budget). Five lib tests and the two doc tests, none on the base.
- For the coordinator, written by the unit into `for-coordinator.md` of its scratch directory (this story writes none of these files, and its acceptance does not need them in its commit): `CHANGELOG.md`, `[Unreleased]`, "### Host interface": slice 16's entry for `Agent::run_job` gains "It also runs a `Job` that the engine handed to `host_enqueue_generic_job` or `host_enqueue_timeout_job`, in the job's realm with the whole step budget. `Cx` and `HookCx` have no such method: no job runs while code runs."; `conformance/host/requirements.txt`: `HOST-88 test swell::doc::compile_fail::host_88_cx_has_no_run_job`, `HOST-151 test swell::doc::compile_fail::host_151_hook_cx_has_no_run_job` and `HOST-154 test swell::finalization_registry::run_job_of_a_job_of_another_agent_answers_foreign_handle` in place of the three `pending slice 14` lines; no new requirement number is taken (the range 260 to 279 is not used by this story). `conformance/host/surface.txt` is written after a release and is not touched. HOST-85 and HOST-86 stay pending until `story:atomics-wait-notify-and-wait-async`.
- Bounds. Steps: `run_job` is an entry and spends from the step budget as every entry does; the enqueue functions run no script. Memory: a token holds one `Root`; the unit says in its report how the root table charges a slot, and whether a token needs a charge of its own (a token is made only for a waiter that its producer has already charged: `story:atomics-wait-notify-and-wait-async`). Depth and run loop: nothing is added to the frame of `Agent::execute`. Termination: every path ends in an outcome.
- Rules this story carries, as every story of the slice does ("Tests stay fast" of the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, the gate's test steps end within 120 s; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); builds and tests go through the pool (`cargo` is the shim), a script that only measures, probes or waits runs without the `slot` prefix; the unit times each test before it adds it, and names each one over 1 CPU second; no test loop runs more than 10,000 iterations; no network request and no model call; an expensive product a test needs is built once inside one test function or is a committed file, never per test; one integration-test binary per crate (`crates/swell/tests/main.rs` is generated; this story adds no test module to it); no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; no Python in any tool, test or command; intermediate files in the scratch directory. The unit runs the tests of its own change, never the whole gate and never a whole-workspace test run.

Writes: `crates/swell/src/host/hooks.rs` (the enum `work`, `kind()`, `WaitResult` and the doc comment of `Job`), `crates/swell/src/host/job.rs` (the two arms of `run_job` when slice 16 put it there, `enqueue_generic_job`, `enqueue_timeout_job`, `time_out_waiter`, `mod tests`; new, with its `mod` line, only if slice 16 put `run_job` elsewhere), `crates/swell/src/host/agent.rs` (the two arms of `run_job` only when slice 16 put it there, and the one `pub(super)` on `outermost_entry` only when Change says it is needed), `crates/swell/src/host/mod.rs` (the `mod job;` line, only if the file is new), `crates/swell/src/compile_fail.rs` (two doc tests, after `host_150_...`). Order 1 of the slice, built at the same time as `story:shared-array-buffer` (no shared file), and after `story:finalization-registry-and-cleanup-jobs`, which writes `hooks.rs` (`Job`), `host/job.rs` and `run_job` first. `story:atomics-wait-notify-and-wait-async` (order 3) writes `host/job.rs` again: the body of `time_out_waiter` only. Not written: `crates/swell/src/host/jobs.rs`, `crates/swell/src/builtins/`, `crates/swell/src/object/`, `crates/swell/src/realm/`, `crates/swell/tests/main.rs`, `crates/swell/tests/fixtures/realm_places.txt`, `crates/test262`, `docs/design/`, `conformance/` (`surface.txt` and `requirements.txt` included), `CHANGELOG.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Requirements

HOST-88 (`Cx` has no `run_job`, held by a `compile_fail` test), HOST-151 (`HookCx` has no method that runs a job, likewise) and HOST-154 (a `Job` of agent A given to any call of agent B, `run_job` included, answers `Err(HostError::ForeignHandle)`, held by slice 16's test): closed here; their lines in `conformance/host/requirements.txt` are the coordinator's (Change). HOST-85 and HOST-86 need a producer and are `story:atomics-wait-notify-and-wait-async`'s.

## Acceptance

The check of this story is the five tests and the two doc tests of Change; the jobs guard of test262 below is a guard and does not check it. The tests pass in both collection modes, run by the binaries of this change and not as a whole step: `cargo nextest run --locked -p swell --lib -E 'test(/^host::job::tests::/)'` and the same with `--features collect-every-safe-point` exit 0 and run, by name, `a_generic_job_fulfils_its_promise_with_the_result_when_the_host_runs_it`, `a_timeout_job_carries_finite_milliseconds_and_runs_to_normal`, `a_dropped_job_lets_its_promise_be_collected`, `run_job_of_a_released_realm_answers_stale_handle_and_runs_nothing` and `a_job_that_meets_a_zero_step_budget_leaves_its_promise_pending` (none on the base); `cargo test --locked -p swell --doc compile_fail` exits 0 and its listing holds `host_88_cx_has_no_run_job` and `host_151_hook_cx_has_no_run_job`; `cargo nextest run --locked -p swell --test main -E 'test(/run_job_of_a_job_of_another_agent_answers_foreign_handle$/)'` and the same with the feature exit 0 and run slice 16's test for HOST-154 once; `cargo nextest run --locked -p swell --test main -E 'test(/^collect::/) | test(/^budgets::/) | test(/^calls::/) | test(/^finalization_registry::/)'` exits 0; `cargo nextest run --locked -p swell-test262` exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `sh taskfiles/test-main.sh check` exits 0; `git grep -n 'come with slices 10 and 14' -- crates` prints nothing. The report gives each new test's CPU seconds in both modes and says in which file slice 16 put `run_job` and which constructors it used. The coordinator, after the merge, runs `slot task host-requirements-check` with the three lines of Change.

test262. This story adds no engine behaviour a case reads; the jobs guard, `docs/plan/slice-14/guard-jobs.cases.txt`, holds that no run that passed fails. It prints the same line before and after, so it is a guard and not a check of the story. The guard is 2,097 cases outside slice 14 whose every run passes in the base run, under `Promise`, `AsyncFunction`, `AsyncGeneratorPrototype`, `AsyncFromSyncIteratorPrototype`, `Array/fromAsync`, `await` and `for-await-of`: 4,147 runs; the command that made it is in the head of `docs/plan/slice-14/scan.awk`; a case that names `_FIXTURE`, `import(` or `import.meta`, or has the flag `module`, is not on it. With `CHECKOUT` the checkout `.cache/test262/<commit of conformance/test262/PIN>`: `sh docs/plan/slice-14/part.sh "$CHECKOUT" .out/test262-part docs/plan/slice-14/guard-jobs.cases.txt`, then, in the background, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job: the part is 4.8 % of the 85,556 runs of the base run file; the decomposition timed no run, the unit names the part run's wall seconds in its report, and a part that does not end in the job is split by halves of the list), and `sh docs/plan/slice-14/check.sh docs/plan/slice-14/guard-jobs.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 and prints `passed 2097 bound 2097 B 2097 F 0 R 0` (`.out/test262-base/runs.tsv` is the run the coordinator made on the join the unit starts from; this story changes no case). Runs outside the part are guarded by the full run of the join.

## Out of scope

The waiter list, `Atomics.waitAsync` and the body of `time_out_waiter` (`story:atomics-wait-notify-and-wait-async`); the runner's loop over the jobs it receives (the same story: `crates/test262`); the cleanup job, `host_enqueue_finalization_registry_cleanup_job`, the `Job` record and `run_job` themselves (slice 16's `story:finalization-registry-and-cleanup-jobs`); the ESS target's two job commands (`story:ess-target-job-commands`); `conformance/host/surface.txt`; any change to `host_prepare_to_run_job` and `host_clean_up_after_job`.

## As delivered

Delivered on 2026-11-30 by the unit `jobtokens` (`impl/jobtokens`: `b7add7ec`, the
correction `b08ec5fd`, the wave branch taken in `7834d89e` and the requirement lines in
`740cbe6c`, on the base `cbef53e0`), read by one adversary pass and by the coordinator.

- The private work enum of `Job` is `JobWork`, in `host/hooks.rs`. Its new variants are
  `Generic { promise: Root, result: WaitResult }` and `Timeout { promise: Root }`.
- `run_job` is in `crates/swell/src/host/job.rs`; `host/agent.rs` and `host/mod.rs` do not
  change. The two arms run in `entry_with`, as the cleanup arm does.
- The entry before the match spends no step (`Agent::begin` charges none): each arm
  charges one step first, so a budget of 0 leaves the promise pending.
- A generic job cut by a budget: the answer is the termination, the token is spent, the
  agent stays alive, the promise is settled or pending, the reactions that reached the
  hook are the first of its list in order, and the token's root is released.
- One generic token for each promise is the caller's duty. A second token of a promise
  the first fulfilled ends in `Terminated(EngineFault)` and faults the agent.
- `Job::generic` and `Job::timeout`, `Agent::enqueue_generic_job`, `enqueue_timeout_job`
  and `time_out_waiter` are `pub(crate)` and answer `Completion<()>`. With the enum
  `WaitResult` they carry `cfg_attr(not(test), expect(dead_code))` until the Atomics story
  calls them.
- The enqueue functions take `realm: Option<RealmRef>`; a token made with `None` answers
  `StaleHandle` and runs nothing.
- A token holds one slot of the root table, which is the host's storage and charged to
  neither budget.
- Tests: 20 in `crates/swell/src/host/job/tests.rs`, with one host type of their own, and
  the `compile_fail` blocks of HOST-88 and HOST-151 with twins that differ by the call.
- `conformance/host/requirements.txt`: HOST-88, HOST-151 and HOST-154 name their tests.
  HOST-85, HOST-86 and HOST-123 stay pending.
- No public name is added or changed.
