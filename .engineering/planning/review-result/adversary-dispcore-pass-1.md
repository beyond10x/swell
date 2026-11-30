---
format: aep.planning-md/3
id: review-result:adversary-dispcore-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit dispcore: the async disposal held nothing during a call; the kept reserve was one short; a termination handed in was not honoured; one older lib test is flaky; corrected'
relations:
- reviews: story:resources-symbols-suppressed-error-and-disposal-core
revision: 1
---
Adversary pass 1 on the unit dispcore of wave big-4, on impl/dispcore at 3d729192 (before the correction e0a63b20), 2026-11-30.
The adversary's own report follows as it was given.

unit: resources-symbols-suppressed-error-and-disposal-core (branch `impl/dispcore`, head `3d729192`, base `45981326`)
verdict: NEEDS-CHANGE (5 of my cases are red; the cause is 3 defects in `ops/disposal.rs`)
cases: executed 5→28, red 5 (lib filter `disposal` 4→22, `builtins_resources_core::` 1→6)
origin: introduced 3 / pre-existing 1 / undecided 0
wrote-outside-worktree: `<scratch>/wave4/dispcore/adversary-1/` (scripts, logs, master copies of my two test files). The tree's `.out/adv1/` is mutant backups.
needs-coordinator: yes. F2 blocks every async caller (seven later stories); F1 and F3 are local fixes.

```
git --no-pager diff --stat
 crates/swell/src/ops/disposal.rs              | 1233 +++++++++++++++++++++++++
 crates/swell/tests/builtins_resources_core.rs |  146 +++
 2 files changed, 1379 insertions(+)
```

Final `git status --short` shows only `M crates/swell/src/ops/disposal.rs` and `M crates/swell/tests/builtins_resources_core.rs`. Both hold only `adversary_*` cases. Every planted mutant is put back.

## Findings

**F1: the kept reserve is one short (introduced; warning)**
- `dispose_resources_sync` reserves `5*len+2` kept entries (`disposal.rs:348`).
- The last throwing round with a pending throw needs `5n+3`: 3 values per resource, the completion value, 2 kept per throwing round, and 3 keeps inside `create_suppressed_error_in` (`error.rs:445`).
- Observed in the probe: n=3 has length 14 and capacity 17, so it needs 18. n=50 has length 249 and capacity 252, so it needs 253.
- A `keep` past the reserve grows the Vec outside the memory budget.
- Red case: `adversary_dispose_sync_keeps_within_its_reserve`, in both modes.

**F2: values made during a call are unrooted while the next method of that call runs (introduced; blocker for the async callers)**
- `dispose_async_next` (`disposal.rs:409`) stores the error of a sync method that threw in `progress.output`. Nothing holds it while the next method of the same call runs.
- The owner has to take `progress` out of the agent while code runs, so `DisposalProgress::trace` cannot cover live state.
- A collection in a later method frees the error and leaves a stale handle.
- Default mode, deterministic: `adversary_async_progress_error_survives_a_later_method_that_collects` fails with "render(res); did not complete normally". The list is [a method that calls `agent.collect()`, a sync thrower with a fresh `{tag:'a'}`].
- Collect mode: `adversary_async_chain_keeps_fresh_values` fails with "did not parse". `adversary_async_disposal_matches_the_clause_over_all_lists_of_three` fails with `Terminated(EngineFault)`.
- Fix: keep `progress.output` and the list values across each call, as `dispose_resources_sync` does.
- No caller exists yet, because of `expect(dead_code)`.

**F3: a termination handed to `dispose_resources_sync` is not honoured (introduced; warning)**
- `dispose_resources_sync(&list, Err(Abrupt::Terminated(StepBudget)))` (`disposal.rs:356-366`) calls the methods (log "t1,q") and replaces the termination with the first method's throw.
- The design says a termination closes nothing.
- No caller hands one in today.
- Red case: `adversary_dispose_sync_with_a_termination_handed_in_calls_no_method`, both modes.

**F4: `object::weak_collection::tests::a_rehash_in_place_counts_no_byte_toward_the_next_collection` is flaky (pre-existing; warning)**
- Failures out of 5 runs, head vs base:

| Run | Head | Base |
|---|---|---|
| `weak_collection` filter | 1 | 2 |
| whole lib | 1 | 1 |

- It fails on the base too, so it is not the unit's. It is a 14-16 s case (`churn(1 << 26)`, `weak_collection.rs:693`) in the whole-lib run.
- Only this one test failed in any run; the second test the brief names never failed.
- I did not find the shared state it reads.

## What I could not break

- **Chain and wrap order:** throw types and the own keys and descriptors of the engine-made SuppressedError held. It takes the current realm.
- **Async table:** the 216-list model, with 2 completions each (432 runs), matches the clause in default mode. It is red in collect mode only through F2.
- **Misuse:** a second `resume` and `next` while waiting are an EngineFault with the agent Faulted. A rejection while `Waiting::Undefined` is ignored. I found no host-reachable path to either today.
- **SyncToAsync:** a throw gives a rejected promise, a thenable is not read, and a termination passes up.
- **Adopt and defer:** `this` is `undefined` in both.
- **Stack helpers:**
  - The state check comes before the value read.
  - A Proxy or other kind gets a TypeError.
  - Move and construct work across realms.
  - A taken list is disposed with its stack dropped.
- **Bytes and steps:**
  - Steps are linear (5n for n = 1, 10, 100).
  - Live bytes are back to baseline after 100 stacks made and 100 disposed.
  - The memory-budget sweep (256-byte steps, two scenarios) finishes or ends in `Terminated(MemoryBudget)`. The agent stays alive and runs again.
- **Integration surface:**
  - `Symbol` properties and own-key order.
  - SuppressedError surface and effect order.
  - `Iterator.prototype[@@dispose]`.
  - `%AsyncIteratorPrototype%[@@asyncDispose]`.
  - The engine-made error's own keys `message`, `error`, `suppressed`.
- **Point 5 answer:** `return` is called with no arguments. The pinned clause passes `« »` (`ecma262.txt` ~5001), and test262 `invokes-return.js` asserts `argumentCount === 0`.
- **Mutants (all killed).** I planted M1, M2, M3, M4, M5, M6, M7, M8a, M12 and M13 (the brief's list plus two extra), and M8b/M8c/M8d for the constructor path.
  - M1, M3, M4, M7 and M8a are also killed by the unit's own tests.
  - M2, M5, M6, M12 and M13 are killed only by my cases. The unit's tests miss `has_awaited` set on a throwing async method, step d ignoring `has_awaited`, Adopt's `this`, `stack_move` leaving the list in the old stack, and SyncToAsync's resolve value. My cases `async_disposal_matches_the_clause_over_all_lists_of_three`, `adopt_and_defer_call_shapes`, `stack_adopt_defer_and_move` and `sync_to_async_throw_and_thenable` cover them.
  - M8b (key order) and M8c (message ignored) in the constructor are killed by `adversary_suppressed_error_order_of_effects` and `adversary_suppressed_error_surface`. M8d (message enumerable) is killed by `adversary_suppressed_error_surface`.
- **Interrupt test (point 6):**
  - Run 50 times per mode: 0 failures. CPU per mode is 2.53 s user for the 50 runs in default mode (about 0.05 s each) and 35.9 s for the 50 in collect mode (about 0.72 s each, under the 2 s bound).
  - An interrupt sent before the loop is consumed at the first `charge_steps`, so the test cannot fail for the wrong result. Under load it can pass for the wrong reason, because the interrupt lands before the first method runs.
  - The step-budget half of the test cannot detect "termination turned into continue"; only the interrupt half can. I did not plant that mutant.
- **Not attacked:** `task test-realm-sizes`, the whole workspace, a real async caller (none exists yet), and the cause of F4's shared state.

## Commands run (every one through `slot --timeout 30m`; no case over 1.74 s in either mode)

- Lib `adversary_` in default mode: 18 cases, 15 green and 3 red (F1, F2, F3). Per-case wall time at most 0.42 s.
- Lib `adversary_` with `--features collect-every-safe-point`: 18 cases, 13 green and 5 red (chain keeps fresh values, the 432-list model, the collector case, reserve, termination). Per-case wall time at most 1.74 s.
- `--test main -- builtins_resources_core::`, default and collect: 6 passed.
- The unit's nextest filter, default mode: `Summary [3.086s] 95 tests run: 95 passed, 2484 skipped`.
- The unit's nextest filter, collect mode: `Summary [29.620s] 94 tests run: 94 passed, 2431 skipped`.
- Lib filter `test(/disposal/)`: `Summary [0.417s] 22 tests run: 19 passed, 3 failed, 338 skipped`. The 3 are the F1, F2 and F3 cases.
- `-p swell-test262`: `Summary [7.033s] 87 tests run: 87 passed, 0 skipped`.
- Base comparison (5 runs each, `git checkout 45981326 -- crates/swell`, then the head back; `git status --short` was empty before I restored my cases):
  - Whole lib on the head: 342 passed with `--skip adversary_`. The base: 338.
  - The F4 failure counts are in F4 above.

```findings
- file: crates/swell/src/ops/disposal.rs
  line: 348
  category: memory-accounting
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'dispose_resources_sync reserves 5*len+2 kept entries but peaks at 5n+3 in the last throwing round with a pending throw (n=3: length 14, capacity 17, needs 18; n=50: 249, 252, needs 253). A keep past the reserve grows the Vec outside the memory budget. Red: adversary_dispose_sync_keeps_within_its_reserve.'
- file: crates/swell/src/ops/disposal.rs
  line: 409
  category: rooting
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'dispose_async_next holds nothing for progress.output or the list values while a method of the same call runs; the owner cannot trace progress during a call, so a collection in a later method frees the pending error. Red in default mode: adversary_async_progress_error_survives_a_later_method_that_collects. Red in collect mode: adversary_async_chain_keeps_fresh_values, adversary_async_disposal_matches_the_clause_over_all_lists_of_three. Fix: keep progress.output and the list values across each call, as dispose_resources_sync does.'
- file: crates/swell/src/ops/disposal.rs
  line: 356
  category: termination
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'dispose_resources_sync with Err(Abrupt::Terminated(..)) handed in calls the methods and replaces the termination with the first method throw; a termination closes nothing. Red: adversary_dispose_sync_with_a_termination_handed_in_calls_no_method.'
- file: crates/swell/src/object/weak_collection.rs
  line: 693
  category: flaky-test
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'a_rehash_in_place_counts_no_byte_toward_the_next_collection fails 2 of 5 runs of the weak_collection filter on base 45981326 and 1 of 5 on head, and 1 of 5 whole-lib runs on each side; the case takes 14-16 s in a whole-lib run. Shared state not found.'
```
