---
format: aep.planning-md/3
id: review-result:adversary-asyncstack-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit asyncstack: a disposal of n resources did work quadratic in n under a linear step charge; three mutants and four tick counts held by no test of the unit; then at the re-entry limit answers a TypeError, older than the unit; corrected'
relations:
- reviews: story:async-disposable-stack
revision: 1
---
Adversary pass 1 on the unit asyncstack of wave big-4, on impl/asyncstack at fdbbcf6c (before the correction b1573888), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: asyncstack (story async-disposable-stack), branch impl/asyncstack at fdbbcf6c, base 6b4c1cbd
verdict: red
cases: executed 5→25, red 2 (collect mode: 3→23, red 1)
origin: introduced 2 / pre-existing 0 / undecided 1
wrote-outside-worktree: 1 directory (adversary-1, listed in part 6)
needs-coordinator: none
```

I am the adversary and planted mutants, all put back. `git status --short` shows only the two test-file lines in part 1, and `git diff --quiet -- crates/swell/src` is clean.

**1. `git --no-pager diff --stat`** (tracked files; the new test file is untracked)
```
 crates/swell/tests/main.rs | 2 ++
 1 file changed, 2 insertions(+)
?? crates/swell/tests/adversary_async_disposable_stack.rs
```
No non-test path was touched.

**2. Cases added**

File: `crates/swell/tests/adversary_async_disposable_stack.rs` (20 tests, registered in `crates/swell/tests/main.rs`). Red now, each run alone first:

- `adversary_async_rounds_cost_is_not_quadratic_in_the_list`: red. Output: `400 resources 32.65ms, 1600 resources 337.25ms: the work grows with the square`. A first run read 79 ms against 1,468 ms at 500 and 2,000. The steps are linear.
- `adversary_then_at_the_reentry_limit_throws_a_range_error`: red. Output: `1001 TypeError: the promise capability's executor was not given two functions`.

Green now:

- **Collection inside methods:**
  - `adversary_gc_inside_methods_keeps_list_values_and_the_chain` and `adversary_gc_inside_methods_with_the_stack_dropped`.
  - `adversary_gc_between_rounds_with_a_pending_error`.
  - `adversary_two_interleaved_disposals_keep_their_own_progress`.
- **Ticks:** `adversary_ticks_between_the_call_and_the_settlement_part_a` and `_part_b`.
- **Semantics:** `adversary_use_adopt_move_and_this_values`, `adversary_error_modes_chain_in_the_drafts_order`, `adversary_re_entry_from_a_dispose_method`, `adversary_realm_shape_of_the_prototype`.
- **Terminations:**
  - `adversary_termination_in_the_await_promise_resolve`.
  - `adversary_termination_in_a_round_of_a_job_leaves_the_promise_pending`.
  - `adversary_interrupt_between_two_rounds`.
  - `adversary_memory_budget_inside_a_method`.
  - `adversary_ten_thousand_resources_end_in_the_step_budget_and_credit_the_list` (default mode only).
  - `adversary_termination_in_a_method_credits_the_progress` and `adversary_termination_in_a_job_credits_the_progress`.
- **Stack:** `adversary_dispose_async_re_enters_on_the_promised_stack`.

**3. Commands** (each is one pool job through the `cargo` shim, run by `adversary-1/run.sh` or `adversary-1/mut.sh`; logs in `adversary-1`)

- Base lane before my last case: `Summary 22 tests run: 22 passed` (the unit's 3 tests, its 2 library tests of the box, and my 17 then).
- Final, default mode: `Summary 25 tests run: 23 passed, 2 failed` (the two red cases above), exit 100.
- Final, collect mode: `Summary 23 tests run: 22 passed, 1 failed` (the `then` case), exit 100.
- CPU seconds of each test alone, as user+sys on the build node, one pool job per mode:
  - Default mode: slowest are the 10,000-resource case at 0.82 and the stack case at 0.29. All of the unit's tests are 0.02 or less. None is over 1.5.
  - Collect mode: slowest are the stack case at 1.59 (just under the 2 s bound) and `ticks_part_a` at 0.76. All of the unit's tests are 0.2 or less.
  - Both of my red cases are the exception: the quadratic case takes about 0.5 s of wall time at n=400 and 1,600 (the measurement run in default mode at 1,000/2,000/4,000 read 0.20/0.57/2.14 CPU s).

**4. Findings**

1. **Quadratic work under a linear step charge.** `async_disposable_stack.rs:259`, and `disposal.rs:433` (`progress.for_each_value` keep).
   - Measured: a disposal of n resources whose methods answer a promise costs 0.20, 0.57 and 2.14 CPU s at n=1,000, 2,000 and 4,000.
   - The steps spent stay linear (4,000 resources use well under 160k of the 1M budget). At 10,000 resources I expect about 13 s of CPU, with no step-budget termination.
   - Reach: any script with `defer` of many async resources, then `disposeAsync()`.
   - Cause: the loop takes the progress out of the box for every round. The core therefore re-keeps all 3n values of the whole list each round (`list` is not shortened), n rounds in total.
   - Fix: keep the progress in the box during the round, or keep only the entries from `remaining` on, or charge steps by the work.
   - Origin: introduced; the core exists in the base, but only this unit reaches it from script.
2. **The unit's tests miss four mutants and pin few tick counts.** `builtins_async_disposable_stack.rs:168`, warning.
   - Mutants the unit's tests do not kill:
     - The loop returns a throw of the await's PromiseResolve instead of handing it to the core (M1).
     - The loop hands that throw to the core as a fulfilment (M2).
     - `[Symbol.asyncDispose]` is a second function object (M6).
     - No test reads the tick counts of a thenable (2), a foreign-constructor promise (3), the sync fallback with a pending result (1), or two awaits (2).
   - M1, M2 and M6 are killed by my `error_modes`, `realm_shape` and `ticks` cases; the tick counts are not mutated.
   - test262 pins only the null, undefined and empty cases (`explicit-await-for-null`, `explicit-await-for-undefined`, `explicit-await-skipped-when-empty`). The other tick counts are the unit's reading of the draft, and they match my reading of the draft's steps.
   - Origin: introduced.
3. **`then` at the re-entry limit throws a TypeError.** `then` throws `TypeError: the promise capability's executor was not given two functions` where every other re-entry at the limit throws a RangeError.
   - The case uses `[0].map(f)` and `Promise.resolve().then` only, with no code of the unit in the path.
   - I could not run it against the base (no tree move allowed), so origin is undecided. The diff touches no promise code.

**Item 1, what keeps each alive across a round.** The progress is in a Rust local, and the box holds `None`.
- The core keeps every value of the list and the pending completion with `with_kept_room` plus `progress.for_each_value(keep)` (`disposal.rs:431-437`). It also keeps each error it makes.
- The activation is on the kept stack.
- The core's keeps are the only protection for the list values and the pending error during a round. Removing them (M11) fails the unit's `a_suspended_dispose_async_survives_collect` and four of mine.
- The `Vec` charge (`ChargedVec`'s own `Charge`) moves with the list and is credited when the progress drops. Live bytes after a collection are equal across two terminated rounds, in the call and in a job. The dropped-by-`?` path (a termination out of `dispose_async_next`) is exercised by the `adversary_termination_in_a_method_credits_the_progress` and `adversary_termination_in_a_job_credits_the_progress` cases, and the credit holds.

**Mutants** (each planted, run against the unit's tests and mine, put back). The part run of test262 was not re-run for mutants.

| Mutant | Killed by |
|---|---|
| M1 loop returns the await's throw | mine only (`error_modes`) |
| M2 rejection handed over as a fulfilment | mine only |
| M3 `dispose_async_continue` Reject as Fulfill | unit `dispose_async_awaits_each_method_in_turn_and_chains_rejections`, plus 6 of mine |
| M4 progress not put back before await | unit's 3 tests, plus mine |
| M5 `stack_begin_dispose` with the sync flag | unit's 3 tests, plus mine |
| M6 second function object for `[Symbol.asyncDispose]` | mine only; test262 `prototype/Symbol.asyncDispose.js` likely holds it too (not run) |
| M7 `disposed` reads the sync slot | unit `host_282`, `dispose_async_awaits…`, plus mine |
| M8 termination turned into a rejection | unit `host_282…` and my `termination_in_a_round_of_a_job_leaves_the_promise_pending` |
| M9 `extra_bytes` answers 0 | unit library test (confirmed) |
| M10 empty trace arm | unit `a_suspended_dispose_async_survives_collect` (confirmed in collect mode; also in default), plus 13 of mine |
| M11 core keeps removed | unit `a_suspended_dispose_async_survives_collect`, plus 4 of mine |

M8 survived my first cases because a termination records itself on the agent, so a rejected promise still ends the entry as `Terminated`. Only the promise state tells the two apart.

**5. Attacked and held**
- **Draft order and checks for `use`, `adopt`, `move`:** read order, no late reads, ReferenceError before reading, TypeError for primitives, `adopt`'s `this` undefined, the realm's `move` prototype.
- **`disposeAsync` as a promise:** a bad `this` (including a Proxy) rejects and never throws. A second call and a call during the first both fulfil with undefined. `disposed` is true inside the first method.
- **Error chains:** four failure modes (sync throw, rejected promise, `constructor` getter throws, `then` throws) chain in the draft's order.
- **Re-entry:** `use`, `defer`, `adopt`, `move` and `disposed` from a method behave per state; a second stack's promise returned from a method is awaited.
- **Tick counts:** all 16 cases match the draft's steps (null and undefined once for the whole run).
- **Interleaving:** two interleaved disposals keep their own progress.
- **Realm shape:** `getOwnPropertyNames`, every attribute, `name` and `length`, `Reflect.construct` fallbacks, subclass.
- **Terminations:** a step budget in a method, in the await's PromiseResolve and in a job; memory budget inside a method; an interrupt between rounds. In every case no later method runs.
- **10,000 resources** end in `Terminated(StepBudget)`.
- **Stack:** `disposeAsync` re-entering through a method to the re-entry limit passes on 7/8 of the promised stack (default and collect).
- **Safe points:** safe points occur only at builtin-call entry, instruction dispatch and the job loop. No safe point lies inside `start_async_builtin`'s allocations, so the held `this` is safe.
- **The `array_from_async_mut` fault arm:** no script reaches it, since an activation's steps variant is fixed at its creation.

I did not attack:
- Cross-realm `Reflect.construct` and the realm of the SuppressedError in a job; the test host has no second-realm helper, and test262 covers `proto-from-ctor-realm.js`.
- Cross-kind brand checks (`DisposableStack` is not defined on this base).
- The part run of test262 and `test-realm-sizes`.

**6. Written outside the worktree**
- `<scratch>/wave4/asyncstack/adversary-1/`: logs, scripts `run.sh`, `mut.sh`, `cpu.sh`, `wait.sh`, backups `orig/`, and `head.rs`, `mid.rs`, `tail.rs`.
- A temporary `adversary-cpu.sh` was in the worktree root during the CPU job and is deleted.

```findings
- file: crates/swell/src/builtins/async_disposable_stack.rs
  line: 259
  category: property
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Each round re-keeps every value of the whole list because the progress is taken out of the box, so disposing n async resources costs O(n^2) work (0.2, 0.57, 2.1 CPU s at 1,000, 2,000, 4,000) while the charged steps stay linear.'
- file: crates/swell/tests/builtins_async_disposable_stack.rs
  line: 168
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The unit tests do not kill three mutants (a throw of the await handed back instead of to the core, a rejection handed over as a fulfilment, a second function object for the asyncDispose key) and pin no tick count beyond null, undefined and empty.'
- file: crates/swell/src/builtins/promise/mod.rs
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: undecided
  message: 'then called at the re-entry limit throws a TypeError about the capability executor instead of a RangeError (case adversary_then_at_the_reentry_limit_throws_a_range_error, no code of the unit in the path).'
```
