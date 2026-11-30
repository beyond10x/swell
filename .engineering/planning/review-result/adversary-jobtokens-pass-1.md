---
format: aep.planning-md/3
id: review-result:adversary-jobtokens-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit jobtokens: a generic job cut by a budget left its promise fulfilled with part of its reactions queued; four mutants passed the unit''s five tests; a second token of one promise faults the agent; the control twin of HOST-88 differed by more than the call; corrected'
relations:
- reviews: story:host-job-tokens-and-run-job
revision: 1
---
Adversary pass 1 on the unit jobtokens of wave big-4, on impl/jobtokens at b7add7ec (before the correction b08ec5fd), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: jobtokens, story host-job-tokens-and-run-job, head b7add7ec (unit commit on base cbef53e0)
verdict: red
cases: executed 401→418 (swell lib 401→416, 15 added; doc tests 2 added), red 3
origin: introduced 5 / pre-existing 0 / undecided 1
wrote-outside-worktree: 1 path: <scratch>/wave4/jobtokens/adversary-1/ (logs, scripts, hold/, bak-mut/, bak-mut2/)
needs-coordinator: yes (CHANGELOG names `run_job` and `Job` for host-surface-check; see finding 6)
```

The charter held: no implementation file differs from HEAD.

## 1. `git --no-pager diff --stat`
```
 crates/swell/src/compile_fail.rs | 22 ++++++++++++++++++++++
 crates/swell/src/host/mod.rs     |  2 ++
 2 files changed, 24 insertions(+)
?? crates/swell/src/host/adversary_jobs.rs   (766 lines, new)
```
- `mod.rs` gained only `#[cfg(test)] mod adversary_jobs;`.
- `compile_fail.rs` gained two doc blocks under `#[cfg(doctest)]`, after `host_62_...`.
- `job.rs` and `hooks.rs` are byte-identical to HEAD. `git status --short` after the mutants shows only the three paths above.

## 2. Cases added
`crates/swell/src/host/adversary_jobs.rs` has 15 lib tests. Three are red on the head and are the findings. The other 12 are green in both modes.

Red:
- `adversary_a_terminated_generic_job_leaves_the_promise_pending_not_half_fulfilled`:
  ```
  steps 1: Terminated(StepBudget) fulfilled true, 0 of 3 reactions queued
  steps 2: ... 1 of 3
  steps 3: ... 2 of 3
  ```
- `adversary_a_memory_cut_generic_job_is_all_or_nothing`: `6 of 7 cut runs left a fulfilled promise`.
- `adversary_a_second_generic_job_of_a_settled_promise`: `Ok(Terminated(EngineFault)), alive Err(Faulted)`.

Green:
- `adversary_the_root_of_a_token_is_released_at_every_end` covers normal runs of both kinds, a step budget of 0, an interrupt before the run, and a token with no realm.
- `adversary_a_memory_budget_that_refuses_the_result_string_releases_the_root`
- `adversary_a_token_run_by_another_or_a_dead_agent_or_after_its_agent` covers `ForeignHandle` for both kinds with the other agent's table untouched, `Faulted`, and a token dropped after its agent.
- `adversary_many_tokens_dropped_and_run_return_the_base_reading` runs 10,000 tokens in the default mode and 40 with a collection at every safe point.
- `adversary_a_promise_only_a_token_holds_lives_until_run_or_dropped`
- `adversary_the_hook_variants` covers a hook that drops the token, one that interrupts, one that terminates, and an agent that is already terminated or faulted.
- `adversary_the_milliseconds_boundaries`
- `adversary_a_stale_promise_handle_faults_and_adds_no_root`
- `adversary_run_job_right_after_the_realm_handle_is_dropped`
- `adversary_an_interrupt_from_the_promise_job_hook_ends_the_next_entry_not_this_one`
- `adversary_a_token_of_an_object_that_is_not_a_promise`
- `adversary_the_entry_of_a_job_is_in_the_realm_of_the_token`

The two doc twins are in `compile_fail.rs`, item `adversary_twins_of_host_88_and_host_151`.

## 3. Commands and result lines

Each ran as one pool job, with `cd <worktree> &&`.

- First run of the cases (`red1.log`): `14 tests run: 8 passed, 6 failed`. Three of the six were wrong cases of mine (a root-count expectation, `limits.memory_bytes` where `accounting.set_limit` was needed, a `heap.bytes()` comparison against arena capacity). I fixed them. The other three are the red cases above.
- `cargo nextest run -p swell --lib -E 'test(/adversary_|host::job::tests/)'`, default mode (`lib3-default.log`): `19 tests run: 16 passed, 3 failed`, exit 100. The only failures are the three red cases above; the unit's 5 tests pass.
- Same, `--features collect-every-safe-point` (`lib3-collect.log`): `19 tests run: 16 passed, 3 failed`. The same three fail.
- `cargo test -p swell --doc compile_fail`: `15 passed` and `14 passed`, exit 0. The two twins pass, so `Cx<'_, H>`, `HookCx<'_, H>`, `Job` and the imports are valid and the `compile_fail` blocks fail because `run_job` is missing. Stable rustdoc does not check `E0599`, as the file's own header says.
- `slot task clippy` on the head, with my files held aside: `Finished dev profile in 20.58s`, exit 0. The unit's claim holds.
- `slot task host-surface-check`: exit 201.
  ```
  `Job` changed since 0.12.0 and [Unreleased] does not name it
  `run_job` changed since 0.12.0 and [Unreleased] does not name it
  2 of 71 changed name(s) not named
  ```
  Both items come from the registry unit. This unit adds no public item.
- Task that checks `requirements.txt` (`host-requirements-check`), with the three lines planted in place of the three `pending slice 14` lines and the file put back: `231 requirement(s), 231 line(s): 228 test, 3 pending, 0 omitted`, exit 0. It accepts `swell::doc::compile_fail::host_88_cx_has_no_run_job` and the HOST-151 and HOST-154 names in that form.
- CPU of each test alone on the build node (`cpu2.log`), children's user plus system:

  | Tests | Default | Collect |
  |---|---|---|
  | The unit's 5 | at most 0.023 s | at most 0.047 s |
  | My heaviest, `memory_cut` | 0.578 s | 0.856 s |
  | My next heaviest, `many_tokens` | 0.402 s | 0.106 s |

  All are under 1.5 s (default) and 2 s (collect). No test is over 1 s except the memory sweep in default mode, which is 0.58 s.
- Mutants: 14 planted, each with its own pool job, each put back after its run.

### Mutants

| Mutant | Killed by |
|---|---|
| m01 generic answers `Normal` without fulfilling | the unit's 3 tests |
| m02 texts swapped | the unit's 3 tests |
| m03 timeout arm fulfils | the unit's `a_timeout_job_carries_finite_milliseconds_and_runs_to_normal` |
| m04 entry in the first realm, not the job's | only my `the_entry_of_a_job_is_in_the_realm_of_the_token` |
| m05 `StaleHandle` for a released realm removed | the unit's `run_job_of_a_released_realm...` |
| m06 root never released after a generic run | only mine (4 tests that read the root count) |
| m08 token roots a Number, not the promise | the unit's tests, plus mine |
| m09 `scope.truncate` removed | only mine (`the_hook_variants`) |
| m10 last `self.running()` removed | only mine (`the_hook_variants`) |
| m11a negative accepted, m11b NaN accepted, m11c infinity accepted | the unit's `a_timeout_job_carries_finite_milliseconds...` |
| m12 hook kinds swapped | the unit's tests |
| m14 key check removed | my foreign-token test; also slice 16's HOST-154 test (`finalization_registry.rs:754`), run in the `--test main` lane |

- **Not planted: "root released twice".** The root table cannot show it. `drain_queue` skips an entry whose generation no longer matches (`roots.rs:194`), so a second release is a no-op.
- **Not planted: "root added before the `running()` check".** It leaks nothing, because a `Root` is released when it drops.

## 4. Findings

1. **A terminated generic job leaves the promise settled and drops reactions.**
   - **Measured:** `job.rs:132-136`, `run_generic_job`. `fulfill_promise` sets the state to Fulfilled before `trigger_promise_reactions`, which charges steps and bytes per reaction. With 3 reactions and a step budget of 1, 2 or 3 the answer is `Terminated(StepBudget)`, the promise reads Fulfilled, and only 0, 1 or 2 reaction jobs reached the hook. Under a cut memory budget, 6 of 7 cut runs did the same.
   - **Consequence:** the token is consumed, so the awaiters can never run. The doc says only that a budget of 0 leaves the promise pending.
   - **What reaches it:** a host with `steps_per_entry` no larger than the reaction count plus one, or a nearly full memory budget, running a job whose promise has `then` reactions. Today no caller exists, so it is the future `Atomics.waitAsync` that reaches it.
   - **Origin:** the new arm.
   - **Fix:** charge for all reactions before settling, or state the all-or-nothing limit in the design.

2. **Several charges and checks of the unit are held by none of its own tests.** (category mutant)
   - **Measured:** mutants m06, m09, m10 and m04 all survive the unit's 5 tests and die on my cases.
   - **What reaches it:** a later edit of the arm or the enqueue functions. The unit's tests read neither the root count nor the scope length.
   - **Origin:** introduced. My cases are the proposed tests.

3. **`WaitResult` fulfil on an already settled promise faults the agent** (`job.rs:135`). Two tokens of one promise: the second `run_job` answers `Terminated(EngineFault)` and the agent is Faulted.
   - The draft's closure (`#sec-enqueueresolveinagentjob`) calls the capability's resolve function, which is idempotent.
   - Verdict INFEASIBLE: only two enqueue calls on one promise reach it, and nothing makes them today.

4. **`enqueue_*` takes `realm: Option<RealmRef>`** (`job.rs:154`, `job.rs:178`). The draft's `HostEnqueueGenericJob` and `HostEnqueueTimeoutJob` take a non-null Realm. `None` makes a token that `run_job` can only answer `StaleHandle` for (my test shows the root released). Nothing passes `None` today, so this is INFEASIBLE.

5. **The HOST-88 twin differs by more than one token** (`compile_fail.rs:246-266`). The unit's twin changes `Cx<'_, H>` to `Agent<H>` and renames `cx` to `agent`. The file header promises a one-token twin. My same-signature twins compile, so the block does fail for the missing method. This is a doc and comment drift only.

6. **`for-coordinator.md` names `Agent::run_job`, not the bare `run_job`.** `host-surface-check` accepts only the whole token between backticks. It is red today on `Job` and `run_job`, both from the base. I did not run the task on the base, so the origin is undecided. The coordinator must put bare `run_job` in backticks under "### Host interface".

## 5. Attacked, not broken

- **Root count:** one slot per token, released once and only once on every end I could build:
  - normal run of both kinds, zero step budget, memory budget refusing the String, interrupt before the run;
  - `StaleHandle` (released realm, `None` realm), `ForeignHandle`, `Faulted`;
  - a token dropped unrun, inside the hook, and after its agent;
  - 10,000 tokens dropped and 10,000 run, with the root table and live objects back at base (`live_bytes`; `heap_bytes` keeps arena capacity).
- **Collection:** a token-only promise survives collections and is freed after the run or the drop.
- **Hooks:** a hook that drops the token, interrupts (the flag stays for the next entry), terminates (`Err(Terminated)`, token the host's) or sees an already terminated or faulted agent. No root is added by a refused call, and `scope` is truncated.
- **Milliseconds:** `-0.0` (kept bit-exact), `0.0`, `MIN_POSITIVE`, `5e-324`, `f64::MAX` pass. NaN, both infinities, and every negative fault the agent with no hook call and no root added.
- **Stale or non-promise handles:** a stale promise handle faults with no root added. A non-promise object is rejected at run time, by a fault.
- **Realm dropped just before `run_job`:** the host drops its `Realm` and runs the token with no collection between, in both modes, with the promise either in another realm or in the doomed one. No fault: the agent stays alive.
- **Timeout arm:** `time_out_waiter` is `Ok(())`. The unit's test pins `Normal` with the promise still pending, and m03 dies on it.
- **Interrupt from the promise-job hook:** it does not end the current job.
- **Dead-code expects:** clippy exit 0. Each expect names its first caller to come:
  - `WaitResult`, `Job::generic`, `Job::timeout`, `enqueue_generic_job`, `enqueue_timeout_job`: `Atomics.waitAsync`, story `atomics-wait-notify-and-wait-async`.

  No expect hides an item nothing will call.
- **Public surface:** `JobKind` and `Job::kind` existed before this unit and gained arms only. `WaitResult` is `pub(crate)`.

## 6. Not attacked

- The cleanup arm, its guard, and everything before the match (slice 16's, with another pass).
- The foreign-agent promise handle given to `enqueue_*`: `ObjectRef` carries no agent key and `enqueue_*` is `pub(crate)`.
- Collection-mode runs of every mutant: the 14 mutant runs used the default mode.
- `task host-surface-check` on the base.

## 7. Paths written outside the worktree
`<scratch>/wave4/jobtokens/adversary-1/`

```findings
- file: crates/swell/src/host/job.rs
  line: 132
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'A generic job that ends in StepBudget or MemoryBudget after fulfill_promise leaves the promise Fulfilled with only some of its reactions queued, and the consumed token cannot retry (steps 1 to 3 of 3 reactions; 6 of 7 memory cuts).'
- file: crates/swell/src/host/job.rs
  line: 74
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Mutants that leak the root after a run, drop the scope truncate, drop the final running check, or run the entry in another realm survive all 5 unit tests and die only on the added adversary cases.'
- file: crates/swell/src/host/job.rs
  line: 135
  category: contract-drift
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'A second generic token of an already fulfilled promise faults the agent while the draft closure calls an idempotent resolve function; no producer makes two tokens of one promise today.'
- file: crates/swell/src/host/job.rs
  line: 154
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'enqueue_generic_job and enqueue_timeout_job take Option<RealmRef> although the draft realm is non-null, so a None token can only answer StaleHandle; nothing passes None today.'
- file: crates/swell/src/compile_fail.rs
  line: 246
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The control twin of host_88 and host_151 changes the receiver type and name, not one token as the file header promises; same-signature twins added by the adversary compile, so the compile_fail blocks do fail for the missing method.'
- file: <scratch>/wave4/jobtokens/for-coordinator.md
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: undecided
  message: 'The CHANGELOG text names Agent::run_job but host-surface-check needs the bare run_job token in backticks under ### Host interface; the task is red on `Job` and `run_job` until the coordinator writes both.'
```
