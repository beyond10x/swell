---
format: aep.planning-md/3
id: review-result:adversary-registry-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit registry: the step budget did not cover a cleanup job; the walk over the cells was quadratic under a linear charge; left cells were not offered again; capacity stayed charged; three mutants passed the tests; corrected'
relations:
- reviews: story:finalization-registry-and-cleanup-jobs
revision: 1
---
Adversary pass 1 on the unit registry of wave big-4, on impl/registry at a2966b42 (before the first correction, which is in 49d74a63), 2026-11-30.
The adversary's own report follows as it was given.

unit: registry
verdict: red
cases: executed 11→36 in `finalization_registry::` (25 `adversary_*` added), red 8 in the default mode, 2 in collect mode
origin: introduced 7, pre-existing 0, undecided 1
wrote-outside-worktree: <scratch>/wave4/registry/adversary-1
needs-coordinator: no

`git status --short` ends with only ` M crates/swell/tests/finalization_registry.rs` (941 insertions, my cases and two helpers `register_in_chunks`, `adversary_bytes_with_the_registry_alive`). Every mutant file is back (`mutants-status.txt` shows the same single line). No `.engineering/` write, no commit.

**Findings**

1. The step budget does not cover a job.
   - Measured: `adversary_a_job_spends_from_one_step_budget`, `finalization_registry.rs:1568`. With `steps_per_entry` 2,000 and 3,000 callbacks, `run_job` answers `Normal(())` and `last_entry_steps()` reads 259. `adversary_last_entry_steps_of_a_job_count_every_cell`, `:1591`: a job over 400 cells reads 0 steps. Red in all 11 realm sizes, default mode.
   - Reaches it: `Agent::begin()` (`agent.rs:1516`) resets `steps` at every callback. The loop in `host/job.rs:66-68` therefore gets a fresh budget per cell. The story says "run_job is an entry and spends from steps_per_entry".
   - Origin: introduced.
2. `take_emptied_cell` is quadratic.
   - Measured: `adversary_cleanup_time_is_linear_in_the_emptied_cells`, 10x the cells took 25 to 38x the time (0.0105 s then 0.267 s, among others). `adversary_cleanup_time_with_a_live_prefix_is_linear`: 2x the cells took 3.6x the time (0.168 s then 0.613 s). Red in 7 of 11 sizes (live-prefix) and 10 of 11 (emptied cells), so these two are wall-clock ratios and noisy. `adversary_cleanup_steps_are_linear_in_the_cells_with_live_cells_in_front` is green, so the step counter does not see the quadratic work.
   - Reaches it: `finalization_registry.rs:350-363` rescans from index 0 and does `rotate_left(1)` and `pop` for every cell, so each take moves the whole tail.
   - Origin: introduced.
3. Emptied cells are stranded after a dropped job or a throw.
   - Measured: `adversary_cells_of_a_dropped_job_are_offered_again`, `:828`: "the registry holds two emptied cells and no collection offers them again". `adversary_cells_left_by_a_throwing_callback_are_offered_again`, `:860`: "cell 'b' stays emptied and no collection offers it again". Red in all sizes and both modes.
   - Reaches it: `take_job_parts` (`finalization_registry.rs:168-169`) clears `emptied` when the job is made. Dropping the job, a throw or a termination keeps the cells in the registry. Only a collection that empties another cell of that registry makes a new job.
   - The unit's docs say the cells "stay for a later job", but nothing ever makes that job.
   - Origin: introduced.
4. The registry keeps its `ChargedVec` capacity after every cell is gone.
   - Measured: `adversary_bytes_after_unregister_of_every_cell` and `adversary_bytes_after_a_job_ran_every_cell`, `:1505`: 294,912 bytes before 500 cells, 326,532 after all were removed, 31,620 still charged with the registry alive. Red in all sizes and both modes.
   - Reaches it: the charge follows the capacity of the vec, not its length. This is bounded by the high-water mark, not a growing leak. It disagrees with the brief's claim that bytes return to the base after `unregister` and after the jobs ran.
   - Origin: introduced.
5. The unit's tests miss three mutants. My cases kill them and the unit's 11 alone do not.
   - token not emptied (`finalization_registry.rs:157`): 11 red against a baseline of 8.
   - `register` accepting `target === held` (`builtins/finalization_registry.rs:145`): 9 red.
   - reserve not donated to the job (`:174`): 9 red.
   - `take-live` (the first cell taken without the emptied-target test, `:354`), `flagged-before` (`collect.rs:449`) and `skip-last` (`:407`) are killed by the unit's own tests as well.
   - Missing tests to adopt: `adversary_a_dead_token_clears_and_no_new_object_unregisters_the_cell`, `adversary_register_and_unregister_check_their_arguments`, `adversary_a_dropped_job_credits_its_reserve`.
   - Origin: introduced.
6. The `HOST_DEFINED_BYTES` mutant (the callback copy's charge) has no test from me.
   - The copy is a `JobCallback` made in `cleanup_callback`, charged while the job runs. Whether it is credited at the end is observable only with a host whose callback reads `heap_bytes()`. I did not write that test.
   - Origin: introduced.
7. The base-versus-head measurement of the two collector walks (attack 4) is not done.
   - The brief asks for CPU seconds. The same brief forbids CPU timing on the workstation. I took the prohibition and swapped no files.
   - From the code:
     - `all_marked_ok` (`collect.rs:428`, `arena.rs:529`) walks every marked record at every collection, even with no registry. `visit_marked_mut`, which the weak tables already use, is a second such walk. A flag set where the registry's trace runs would let the prepass be skipped.
     - `enqueue_cleanup_jobs` runs only when `flagged > 0` (`agent.rs:1577`). It is one forward `next_from` walk over the slots, continuing from the last registry's index, not from slot 0 for each.
   - Origin: undecided.

**Held (attacks that failed)**
- A registry reached only by its own callback is freed with no job. One reached by a held value of another registry gets its job. The registry as its own held value, a token that is the target, and a held value that is the token behave as specified.
- `target === held`, non-object targets and registered Symbols give TypeError. A Symbol as target and as token works. `unregister` gives true, then false, and false for a token never registered.
- Two jobs of one registry alive at once: the second finds nothing. A job run after its realm handle was dropped works. A job of another agent gives `ForeignHandle`.
- A callback that registers or unregisters on its own registry, and one whose garbage empties more cells, call no cell twice or never. An emptied cell unregistered before its job ran is not called. A terminated unregister keeps the order.
- The memory budget swept in steps of 192 bytes over the register calls ended in `Terminated(MemoryBudget)` or completed. After a reset the bytes were the base's (`adversary_bytes_return_to_the_base`).
- A job is not a nested entry: `run_job` takes `&mut Agent`, which no code inside a script or a hook holds. `HookCx` has no call, collect or job method.
- Arena generations never repeat, so a reused slot is stale, never "alive but different". Both stale paths call `clear_marks()` and end the collection.
- `host_prepare_to_run_job` and `host_clean_up_after_job` are not called for a cleanup job. HOST-129 only says `collect` runs no code and calls no other hook. The text I found on those two hooks (`host-interface.md` 1296-1300) is about dropped microtasks. It does not cover cleanup jobs either way.

**Realm sizes 0, 4, 11, 17, 38, 64, 65, 128, 129, 200, 201 (`finalization_registry::`, one loop per mode)**
- Default: 28 or 29 passed and 7 or 8 failed at every size; collect: 34 passed and 2 failed at every size. Every red test is an `adversary_*` case: the 8 above in default and the 2 of finding 3 in collect. All 11 unit tests, including `a_registry_nothing_reaches_calls_nothing_and_is_freed` and the nine others, are green at all 11 sizes in both modes.
- Logs: `sizes-default.txt` and `sizes-collect.txt` in the work directory.

**Commands and results**
- Cases, default: `cargo nextest run --locked -p swell --test main -E 'test(/^finalization_registry::adversary_/)'`: 25 run, 18 passed, 7 failed, exit 100.
- Cases, collect: the same with `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default`: 25 run, 23 passed, 2 failed, exit 100.
- Suite filter (`finalization_registry`, `builtins_weak_collections`, `builtins_symbol_values`, `language`, no `adversary_`), default: 82 passed, exit 0. Collect: 81 passed, exit 0.
- Lib (`collect`, `registry`, `arena`): 42 passed, exit 0.
- `-p swell-test262`: 87 passed, exit 0.
- Head baseline with my cases: 36 run, 28 passed, 8 failed.
- Slowest case 6.5 s in collect mode (`adversary_a_terminated_job_leaves_the_cells_behind_for_a_later_job`, one run); it is over the 5 s mark and I did not shorten it.
- Mutants: six planted one at a time, file restored after each. All six are killed by my cases.

**Not attacked**
- HOST-134 with a collection asked for at different safe points in two runs.
- A hook that keeps, drops or answers with a collection request.
- A job run with the agent reset while the job is alive.
- Test 10,000 and 100,000 cells (I used 2,000 against 20,000).
- The `cleanupSome` absence.
- Only wall-clock ratios for finding 2, no counter.
- The `HOST_DEFINED_BYTES` test.

**Written paths**
- <trees>/swell-impl-registry/crates/swell/tests/finalization_registry.rs (uncommitted)
- <scratch>/wave4/registry/adversary-1/ (scripts and logs)

```findings
- file: crates/swell/src/host/job.rs
  line: 68
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The step budget is per callback, not per job: Agent::begin resets steps at each callback, so 3000 callbacks ran under a budget of 2000 and last_entry_steps reads 259 (or 0).'
- file: crates/swell/src/object/finalization_registry.rs
  line: 350
  category: property
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: take_emptied_cell rescans from index 0 and rotates the tail for each cell, so 10x the cells took 25 to 38x the time, and the step count does not see it.
- file: crates/swell/src/object/finalization_registry.rs
  line: 169
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The emptied flag is cleared when the job is made, so cells left by a dropped job, a throw or a termination are offered again only when another cell of the registry empties.'
- file: crates/swell/src/object/finalization_registry.rs
  line: 335
  category: property
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: With the registry alive and all 500 cells removed, 31620 bytes of ChargedVec capacity stay charged, against the claim that the bytes return to the base.
- file: crates/swell/tests/finalization_registry.rs
  line: 896
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The unit's tests do not kill three mutants (token not emptied, register accepting target equals held, reserve not donated); the adversary cases at lines 896, 927 and 812 kill them and should be adopted.
- file: crates/swell/src/object/promise.rs
  line: 1
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The surviving HOST_DEFINED_BYTES mutant needs a host whose callback reads heap_bytes, and no test for it was written.
- file: crates/swell/src/heap/collect.rs
  line: 428
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: undecided
  message: The base-versus-head timing of all_marked_ok was not measured because the brief forbids CPU timing; by the code the prepass runs at every collection and could be gated by a flag set where a registry is traced, while enqueue_cleanup_jobs is gated by flagged and walks once.
```
