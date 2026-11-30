---
format: aep.planning-md/3
id: review-result:adversary-registry-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit registry: no wrong answer; two mutants passed the tests; the text of HOST-130 said more than the code does (the text changes); a cut job loses one cell and unregister inside callbacks is quadratic in steps, both as the draft has them; corrected'
relations:
- reviews: story:finalization-registry-and-cleanup-jobs
revision: 1
---
Adversary pass 2 on the unit registry of wave big-4, on impl/registry at cbef53e0 (before the second correction 542536ca), 2026-11-30.
The adversary's own report follows as it was given.

unit: registry, branch `impl/registry` at head `cbef53e0` (base `c35ac049`), pass 2, with my cases uncommitted in the worktree
verdict: green. No case of mine is red at the head, but two mutants survive the unit's own tests and are killed only by cases of mine.
cases: executed 34→56 in `finalization_registry::` (22 `adversary_*` added), red 0 at the head
origin: introduced 4 / pre-existing 1 / undecided 0
wrote-outside-worktree: `<scratch>/wave4/registry/adversary-2/` only (scripts, logs, mutant diffs, saved originals)
needs-coordinator: yes (the HOST-130 reading in finding 3, and the realm-sizes reds in finding 4)

## 1. Diff stat of the worktree

```
 crates/swell/tests/finalization_registry.rs | 964 ++++++++++++++++++++++++++++
 1 file changed, 964 insertions(+)
```

`git status --short` ends with only ` M crates/swell/tests/finalization_registry.rs`, also after every mutant. There is no `target/` here.

## 2. Cases added

All are in `crates/swell/tests/finalization_registry.rs`.

- **Job guard:**
  - `adversary_a_job_dropped_inside_its_hook_is_offered_again_once_per_collection`: each explicit `collect` calls the hook once. A kept job then runs both cells once, in order.
  - `adversary_a_foreign_job_dropped_by_another_agent_releases_the_guard_of_its_maker`: the maker offers again, and the other agent's roots are untouched.
  - `adversary_a_job_held_across_many_collections_calls_every_cell_once_in_order`: 200 collections in default mode, 12 in collect mode. One hook call, bounded bytes.
  - `adversary_a_job_run_after_unregister_removed_its_cells_releases_the_guard`: 0 callbacks, and the later death is offered.
  - `adversary_a_memory_budget_job_is_offered_again_exactly_once`.
  - `adversary_a_dropped_job_charges_and_credits_nothing_in_heap_bytes`: 100 make-and-drop rounds, each reading exactly equal to the steady one. Base 420697 and both ends 420697.
- **Cursor:**
  - `adversary_cursor_unregister_before_at_and_after_the_walk`
  - `adversary_cursor_collections_forced_inside_the_callback`: log `a,y,b,z,n1`, then `x` in the next job.
  - `adversary_cursor_callback_drops_its_registry_and_collects`
  - `adversary_cursor_one_callback_shared_by_two_registries`
  - `adversary_cleanup_steps_with_unregister_inside_the_callbacks`
- **Merge and collection:**
  - `adversary_weak_ref_and_registry_cell_of_one_target`
  - `adversary_weak_map_key_target_whose_value_reaches_the_held_value`
  - `adversary_registry_marked_only_by_its_job_root`
  - `adversary_the_hook_runs_after_the_sweep_and_its_credits` (default mode only)
- **Budgets:**
  - `adversary_an_interrupt_set_before_the_job_loses_no_cell`
  - `adversary_an_interrupt_set_during_a_callback_ends_the_job_and_keeps_the_rest`
  - `adversary_nested_entries_in_a_callback_spend_from_the_one_budget`: `Terminated(StepBudget)`, at most 2000 steps.
  - `adversary_reentry_depth_inside_a_callback_is_that_of_a_call`: depth 21 in a script, 21 in a callback.
- **Lost call:**
  - `adversary_a_step_budget_cut_loses_at_most_the_cell_it_removed`
  - `adversary_a_memory_budget_cut_loses_at_most_the_cell_it_removed`
  - `adversary_a_revoked_proxy_callback_loses_a_cell_per_job`

Red output of a case when first run:
- `adversary_weak_ref_and_registry_cell_of_one_target` failed at `finalization_registry.rs:2304` with `left: ("false", "") right: ("true", "h")`. The error was in my test. ClearKeptObjects runs only at a microtask checkpoint, not at the end of a script entry.
- I added `agent.perform_microtask_checkpoint()` and the case is green. The WeakRef and the cell were consistent throughout.
- `adversary_the_hook_runs_after_the_sweep_and_its_credits` first did not complete, because 1 MiB `repeat` exceeds the step budget. I shrank it to 300000 characters.

## 3. Suite and commands, after the cases existed

| Command | Result |
|---|---|
| `cases.sh default`, `test(/^finalization_registry::adversary_/)` | 21 passed (before the last case was added) |
| same, collect mode | 21 passed |
| `lib.sh`, lib filter `collect|registry|weak|arena|after_mark` | default 54 passed, collect 47 passed |
| `lib.sh`, main filter `finalization_registry::` + `builtins_weak` + `builtins_symbol_values` | default 113 passed, collect 112 passed |
| `slot --timeout 30m task test-realm-sizes` (once) | exit 201, `realm-sizes: 5 run(s) red`, ran 727 s |
| `cpu-inline.sh` in one pool job, both modes | exit 0 |

## 4. Findings

**1. Surviving mutant: the cursor.**
- Planting `let running = false;` in `finalization_registry_unregister` (`object/finalization_registry.rs:347`) leaves 83 of 83 unit and lib tests green.
- It is killed by `adversary_cursor_unregister_before_at_and_after_the_walk`, which unregisters a live cell before the cursor, a dead one at it and one after it from a callback.
- The unit's `a_callback_that_changes_its_own_registry` (`finalization_registry.rs:1144`) reaches only at and after the cursor.
- Fix: adopt my case. Origin: introduced.

**2. Surviving mutant: the hook before the sweep.**
- Calling `enqueue_cleanup_jobs` before the sweep inside `collect` (`agent.rs:1609` is the real call) leaves 83 of 83 green, and my first 20 cases also stay green.
- It is killed by `adversary_the_hook_runs_after_the_sweep_and_its_credits`. A hook that asks the budget for 128 KiB, with 64 KiB free before a collection that frees about 300 KB, is refused when the hook comes first.
- That test runs in default mode only. Origin: introduced.

**3. HOST-130 is read, not met to the letter.**
- `docs/design/host-interface.md:2316` says the hook is called "exactly once for that registry in that collection".
- The unit's `a_registry_has_one_job_while_the_host_holds_one` asserts 0 hook calls for a collection that frees a new target while the host holds a job.
- A dropped job is offered again at every later collection, whether or not that collection freed anything of the registry. My first case measures +1 per round.
- `for-coordinator.md` states the reading, but the design text and `conformance/host/requirements.txt` still carry the letter.
- Nothing is lost: the job later run sees every emptied cell. A ruling is needed. Origin: introduced.

**4. Realm sizes: `task test-realm-sizes` is red, and the unit never ran it.**
- Red runs, k and mode:
  - k=11 collect: `builtins_map_upsert::group_by_over_an_endless_iterable_ends_at_the_memory_budget`
  - k=17 default: `builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter` (`:392`)
  - k=38 default: `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`, `builtins_weak_ref_checkpoints::a_memory_budget_termination_leaves_the_kept_list` (`:303`), `builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter`, `eval_private_names::a_loop_of_500_evals_with_100_names_keeps_nothing` (`:1223`)
  - k=38 collect: the two `builtins_weak_ref_checkpoints` tests above
  - k=200 default: `tail_calls::a_spread_tail_recursion_credits_its_argument_list`
- None is a `finalization_registry::` test. All of those passed at every k and in both modes (sizes 4, 11, 17, 38, 64, 128, 200).
- The same lane on base `6b4c1cbd` (the asyncstack unit's `sizes-base.log`; `git diff --stat 6b4c1cbd c35ac049 -- crates conformance` is empty) is red at k=17 collect, k=38 default and collect, and k=200 default. In that log, `group_by` is red at k=17 collect and `an_html_method…` at k=38 default.
- Three entries are new at the head: `step_budget_sweep_returns_the_counter` at k=17 default, `eval_private_names…` at k=38 default, and `group_by` at k=11 collect (moved from 17).
- The tests were already fragile on the base; the unit's three new realm places move which k hits them. I did not run the base myself, so the shift rests on that log.
- Origin: pre-existing fragility, with the three shifted entries exposed by the unit.

**5. Lost call (attack 1), a note.**
- The draft (`ecma262.txt:12269`) reads: "Choose any such cell. Remove cell from finalizationRegistry.[[Cells]]. Perform ? HostCallJobCallback(callback, undefined, « cell.[[HeldValue]] »)." It allows an abrupt completion after the removal.
- **Step budget:** with `steps_per_entry` from 8 to 58, three cells and callback `log.push(h)`, 20 to 26 and 32 to 40 call 2 of 3 cells, with one job cut and one cell lost. At 46 and above all 3 are called.
- **Memory budget:** with room left of 0 to 352 bytes, `seen = 0,1,1`, so cell 0 is lost. At 384 and above all 3 are called.
- Across both sweeps no cell was called twice, and a cut job never loses more than the one cell it removed.
- **Interrupt before the job:** `Terminated(Interrupted)` before any cell is taken, nothing is lost, and the cells are offered again. An interrupt set during a callback keeps the rest.
- **Revoked proxy as callback:** 3 jobs throw a TypeError the callback did not produce, and each job loses one cell. This is the draft's own order. The brief's "defect" clause for a Throw the callback did not produce is read as engine-made throws only.
- A cheaper order does not exist: no step or frame can be charged for the callback's first instruction without running it. Origin: introduced (the order is the draft's).

**6. `unregister` inside callbacks is quadratic in steps, a note.**
- 60 cells cost 4,980 steps and 240 cells cost 63,120 (12.7x for 4x the cells).
- A running job also scans the `gone` cells behind the cursor, which an unregister outside a job would already have dropped. The draft's `unregister` is a linear walk, so this follows it.
- With `steps_per_entry` at 1,000,000 such a job ends in `Terminated(StepBudget)` at about 850 cells. Origin: introduced.

## 5. Mutants on the merged head

Each was planted once and put back. "Unit" means the unit's 83 tests plus the lib `collect|registry|after_mark` tests.

| Mutant | Unit tests | Killed by |
|---|---|---|
| m1: guard not released on drop of a job | 7 red | `cells_of_a_dropped_job_are_offered_again`, `host_87_run_job_of_a_throwing_callback_answers_throw_and_the_other_cells_stay` and 5 more |
| m2: guard not released after a termination | 3 red | `a_job_cut_by_the_step_budget_leaves_the_cells_behind_to_be_offered_again`, `a_job_cut_by_the_memory_budget_leaves_the_cells_to_be_offered_again`, `a_terminated_unregister_keeps_the_order` |
| m3: `release` does not set `emptied` | 26 red | `a_callback_that_changes_its_own_registry` and others |
| m4: arm of `AfterMark::of` removed | 31 red | lib `the_pass_after_marking_runs_for_each_kind_it_serves`, `the_registry_walk_runs_only_when_a_registry_was_marked`, `a_collection_allocates_nothing_with_registries` |
| m5: hook before the sweep | survives | `adversary_the_hook_runs_after_the_sweep_and_its_credits` |
| m6: walk's step charge removed | 1 red | `cells_and_jobs_are_charged_before_they_are_made_and_credited_when_freed` |
| m7: cursor not moved back | survives | `adversary_cursor_unregister_before_at_and_after_the_walk` |
| m8: `Mark.registries` set at every collection | 1 red | lib `the_registry_walk_runs_only_when_a_registry_was_marked` |

m6 is pinned by one test whose name is about bytes.

## 6. CPU seconds on the build node

Each `finalization_registry::` test alone, user plus sys, one pool job:
- Default mode: highest is `host_134` at 1.139, then `a_callback_whose_garbage_empties_more_cells` at 0.738 and `memory_budget_sweep_over_register_calls` at 0.628. My highest is `adversary_a_memory_budget_cut_loses_at_most_the_cell_it_removed` at 0.472.
- Collect mode: highest is `memory_budget_sweep_over_register_calls` at 0.962, then `a_dead_token_clears_and_no_new_object_unregisters_the_cell` at 0.297.
- None is over 1.5 in default mode or 2 in collect mode. No test of mine is over 1 s in either mode.

## 7. Attacked and could not break

- Re-entrant `run_job` from a host function: `Cx` and `HookCx` have no `run_job` or `collect`, and the agent is not reachable from host code. By type, nothing to test.
- A job dropped in its hook, kept across collections, run after `unregister`, handed to another agent and dropped there, and revived after a memory cut: the guard releases each time, and offers are exactly once. A job made and dropped 100 times leaves `heap_bytes()` exactly constant, and it returns to the base.
- The cursor: unregister before, at and after it; a forced collection inside a callback; a callback that drops its own registry; one callback shared by two registries. Every cell is called once, in order, and the bytes return to the base.
- Nested script entries from a callback spend from the one budget. An interrupt before and during a job, and `reentry_depth` inside a callback, behave as for a call.
- A WeakRef and a cell of the same target clear together, after ClearKeptObjects. A WeakMap key target whose value reaches the held value is called with the held value.
- A registry marked only by its job root: its cells are called, no second job is offered, and the registry goes afterwards.

## 8. Not attacked

- Symbol targets beyond the unit's `symbol_targets`.
- An agent revived through anything but `credit_host_bytes`.
- A hook that allocates heavily or forces collections.
- Cross-realm registries.
- `host_call_job_callback` overridden by a host that never calls the callback.

## 9. Written paths outside the worktree

All under `<scratch>/wave4/registry/adversary-2/`:
- Scripts: `cases.sh`, `both.sh`, `mutants.sh`, `cpu.sh`, `cpu-inline.sh`, `lib.sh`.
- Logs: `c1-default.txt`, `c2-default.txt`, `c3-default.txt`, `c3-collect.txt`, `c4-default.txt`, `realm-sizes.txt`, `cpu.txt`, `s-*.txt`, `m-*.txt`.
- Mutant results: `mutants-only-unit.txt`, `mutants-with-mine.txt`, `mutants-with-mine-first.txt`, `mut-m*.diff`, `orig/`.

No other path was written.

```findings
- file: crates/swell/tests/finalization_registry.rs
  line: 1144
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The mutant that makes unregister compact the list while a job runs survives all 83 unit tests because none removes a cell before the cursor; adversary_cursor_unregister_before_at_and_after_the_walk kills it and should be adopted.
- file: crates/swell/src/host/agent.rs
  line: 1609
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The mutant that calls the cleanup hook before the sweep survives the unit tests; adversary_the_hook_runs_after_the_sweep_and_its_credits kills it (default mode only) and should be adopted.
- file: docs/design/host-interface.md
  line: 2316
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'HOST-130 says exactly once for that registry in that collection, but a collection that frees a new target while the host holds a job calls the hook 0 times and a dropped job is offered again at collections that freed nothing of the registry; the unit reads it as at most once and the design text is unchanged.'
- file: crates/swell/tests/builtins_weak_ref_checkpoints.rs
  line: 392
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'task test-realm-sizes is red with 5 runs (k=11 collect, 17 default, 38 default and collect, 200 default) in six older fitted tests none of them the unit''s, which never ran the lane; three entries are new at the head against the base log (step_budget_sweep_returns_the_counter at k=17, eval_private_names at k=38, group_by at k=11 collect) and the rest are red on the base.'
- file: crates/swell/src/host/job.rs
  line: 68
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'A cell is removed before its callback is called, so a step or memory cut between the removal and the first instruction, an interrupt-free termination, or a revoked-proxy callback loses that one held value (at most one per cut job, none called twice); the draft''s CleanupFinalizationRegistry has the same order and no cheaper order exists.'
- file: crates/swell/src/object/finalization_registry.rs
  line: 353
  category: property
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'unregister inside callbacks costs a quadratic count of steps in a running job (60 cells 4,980 steps, 240 cells 63,120) because it also scans the gone cells behind the cursor; the draft''s unregister is a linear walk so this follows it.'
```
