---
format: aep.planning-md/3
id: review-result:adversary-modlink-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit modlink: red, 17 cases, 2 failing, 8 findings, no blocker'
relations:
- reviews: story:module-linking-and-evaluation
revision: 1
---
Adversary pass 2 on the unit modlink of wave big-3, on impl/modlink at db45a743 (correction 1 and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

I attacked every item of the order. No blocker: at every step budget, with a stride of 1 on both paths, a terminated evaluation leaves only the three states of ruling 1. I left two adversary cases red: one warning about HOST-74 that needs your ruling, and one note. All 13 pass-1 findings are closed.

```
unit: modlink
verdict: red
cases: executed 76→92, red 2
origin: introduced 7, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/modlink/adversary-2/ (work files only)
needs-coordinator: yes
```

The `cases` line counts `modules::` tests. I also added one `--lib` test, so `--lib` goes from 297 to 298.

**Findings**

1. **F1, warning, introduced (the item 12 importer, HOST-74).** The red case is `adversary2_an_importer_loaded_after_a_termination_answers_module_terminated`.
   - Importer linked before the terminated evaluation: `link` and `evaluate_module` both answer `Err(ModuleTerminated)`; it reads `Linked`, `module_terminated` false.
   - Importer loaded after it: `link` answers `Err(ModuleTerminated)`, but `evaluate_module` answers `Err(ModuleStatus { found: Unlinked })`; it reads `Unlinked`, `module_terminated` false.
   - Cause: `evaluable` runs before the walk for a marked module (`agent.rs:1067`, and the same in `host/mod.rs:1265`). HOST-74 says `ModuleTerminated` for "a module importing it". You rule on the difference.
2. **F2, warning, introduced.** No test of the unit notices if either step charge of `reaches_terminated` is removed (`evaluate.rs:104` and `:123`, mutants `reachstep` and `reachreq`). Only my `adversary2_link_of_a_linked_chain_walks_it_once_an_evaluation_terminated` catches them.
3. **F3, warning, introduced (judgement).** `evaluation_terminated` is never cleared. After any terminated evaluation in an agent, every `link` and `evaluate_module` of an unlinked or linked graph first walks the whole graph.
   - `link` of the first module of a linked chain of 100: 1 step before the termination, 200 after. A chain of 500: 1, then 1,000.
   - The 1 is the d8ed0db9 cost: I measured it on the head before any termination, where the walk returns without spending a step. I did not check out d8ed0db9.
   - A host that links a chain of n modules one by one from the top therefore spends about n² steps (about 10,000 for 100).
4. **F4, warning, pre-existing.** `fuzz::host_3_` never calls the module reads. A `panic!` in `Cx::module_terminated` (`host/mod.rs:776`) or in `Agent::module_terminated` (`agent.rs:980`) passes all 8 parts (mutants `h3panic`, `h3agentpanic`, `h3`, `h3agent`). The unit put the reads in the same branch as `module_status`, and that branch is never reached either.
5. **F5, note, introduced.** The cycle-root branch of `module_evaluation_error_value` (`agent.rs:1006`) is unreachable; mutant `errfallback` survives. Every module of a thrown stack gets its own error in step 9, and a module that has a [[CycleRoot]] finished without one.
6. **F6, note, introduced.** The `Evaluating if terminated` arms of `evaluable` (`evaluate.rs:84`) and `linkable` (`link.rs:206`) are covered by the walk for a marked module; mutants `evalterm` and `linkterm` survive. Without them the call would still refuse, but only after entering (a safe point and one step).
7. **F7, note, introduced.** The red case is `adversary2_a_module_evaluated_while_another_realm_is_current`.
   - `cx.link` called from a second realm throws a `SyntaxError` of the module's realm (`link_error`, `link.rs:283`).
   - In the same situation, `cx.evaluate_module` makes its promise in the current realm.
   - `host-interface.md:818` says the `with_cx` realm is current for the whole call, and the draft's "throw a SyntaxError" means the current realm.
8. **F8, note, introduced.** `cx.evaluate_module` at the `reentry_depth` bound: the body's entry is the re-entry past the bound. The body never runs; the module stays `Evaluated` for good with a `RangeError`, and every later call answers that rejection (`evaluate.rs:380`). One level above the bound, the body runs. Shown by `adversary2_evaluate_module_at_the_reentry_bound` (green).

**Pass-1 findings**

1. Blocker, a pending promise after an early termination: closed. The unit's sweeps and mine are green; mutant `dropcap` is killed by 8 tests.
2. `eval44`: closed, killed by `evaluate_of_another_graph_inside_an_evaluation_answers_evaluation_in_progress`.
3. `evaltarjan`: closed, killed by `a_module_of_a_cycle_answers_the_promise_of_its_cycle_root`, `a_throw_in_a_cycle_is_kept_by_each_module_of_the_stack`, `host_38` and two of mine.
4. `linktarjan`: closed, killed by `a_throw_in_link_puts_back_every_module_of_the_cycle`.
5. The four link step charges (`linkvisit`, `linkrequest`, `resolve`, `initenv`): closed, each killed by `link_spends_the_steps_its_module_documentation_names`.
6. `evalvisit`: closed, killed by `evaluation_spends_the_steps_its_module_documentation_names` and mine.
7. `reskind` and `fulfilledruntime`: closed, killed by `run::module_runs_are_judged_at_their_phase`.
8. The step of `names`: closed. Read by hand, the library test checks count − 1 → `StepBudget`; mutant `names` is killed.
9. The import mark: closed under ruling 6 (kept, with a comment).
10. The story's `eval var` text: closed for the unit; it is noted in `for-coordinator.md`.
11. The two reads: closed. The signatures match `host-interface.md:1484`, and they are on `Agent`, `Cx` and `HookCx` (read inside the rejection tracker).
12. The formatter: closed. `cargo fmt --all -- --check` exits 0.
13. The `SlotNames` branch: closed under ruling 8. `adversary2_a_lookup_by_name_answers_each_kind_of_binding` is green.

**Items of the order**

- **1. The takeover of my 21 cases.** No assertion was weakened, dropped or folded. The differences are formatting and the fixture names. My two fixture trees were merged into `modules-link-phases`, and its `assert.js` is now test262's own. The runner mutants are still killed.
- **3. Ruling 1.** Plants `secondpromise` (both guards removed) and `markextra` (a mark on a module that never became `Evaluating`) are killed, by 13 and 8 tests. Cases:
  - Second body of a cycle: three states only.
  - Between two cycles: the first cycle is `Evaluated` and answers a fulfilled promise; the second gets a first evaluation of its own, fulfilled, each body once; the root answers `ModuleTerminated`.
  - Re-entered body: three states only.
  - Interrupt from a body: the root and the interrupted module are marked; an importer never walked answers `ModuleTerminated`; a promise handed out earlier is the same object.
  - Terminated checkpoint after the evaluation: the module stays `Evaluated`, a later call answers the same promise, and `link` answers `Normal`.
- **4. The reads.**
  - The error is the thrown object itself, the same as the promise's reason, on each module of the cycle.
  - It is `None` on the module below that ran before the throw. The importer above reads `None` until its own evaluation, then the same object.
  - `Some(undefined)` is told from `None`.
  - The value is still readable after every other root is dropped and a collection runs.
  - The root a read answers is not charged to the memory budget (as `promise_state`'s); `heap_bytes` is unchanged after it is dropped.
  - Read mutants `readterm`, `readtermcx`, `readerr`, `readerrcx` and `errown` are killed.
- **5. Steps.** By hand from `evaluate.rs`: a lone module 4, a chain of two +5, a cycle of two +7; my case asserts exactly these. The unit's test checks only the differences.
- **6. The record.** `ModuleRecord` is 192 bytes and `LinkState` 80, by my `--lib` test. [[DFSAncestorIndex]] now lives in a charged list local to each walk, freed and credited on every way out. `dfs_index` stays on the record and is read only through that walk's own list.
- **7. What pass 1 did not attack.**
  - Template objects: one per site, different from a script's site with the same strings.
  - A job queued by module code reads the import live.
  - An environment of 10,000 bindings: one byte short of what link keeps ends in `MemoryBudget`, the module stays `Unlinked`, and the charged bytes after a collection equal those before.
  - Mutants `h48` and `h157` are killed.
- **9. My three mutants.** `errown`, `reachunlinked` and `dropcap` are all killed.
- **10. Stride 1.** Through `Agent::evaluate_module`: budgets 16 to 180, of which 164 terminate. Through `Cx::evaluate_module`: 0 to 197 steps left. Every one leaves the three states only.
- **11. The memory sweep.** Yes: at some rooms the promise is made and charged, then the call ends in `MemoryBudget`. At every room, `heap_bytes` after a collection equals the value before the call.

**Cases added (uncommitted)**

In `<trees>/swell-impl-modlink/crates/swell/tests/modules.rs`, 16 tests:
- `adversary2_a_termination_inside_the_second_body_of_a_cycle_leaves_three_states_only`
- `…_between_two_cycles_leaves_the_second_one_to_a_first_evaluation`
- `…_inside_a_reentered_body_leaves_three_states_only`
- `adversary2_an_interrupt_from_a_body_leaves_three_states_and_refuses_an_importer`
- `adversary2_a_terminated_checkpoint_after_the_evaluation_leaves_it_evaluated`
- `adversary2_the_evaluation_error_is_the_thrown_object_and_stays_rooted`
- `adversary2_a_throw_of_undefined_is_an_evaluation_error_told_from_none`
- `adversary2_evaluation_steps_of_a_lone_module_a_chain_and_a_cycle_of_two`
- `adversary2_a_lookup_by_name_answers_each_kind_of_binding`
- `adversary2_a_template_site_of_module_code_has_one_object_of_its_own`
- `adversary2_a_module_evaluated_while_another_realm_is_current` (red)
- `adversary2_a_link_one_byte_short_of_a_wide_environment_leaves_no_charge`
- `adversary2_an_evaluation_ended_after_its_promise_leaves_no_charge`
- `adversary2_evaluate_module_at_the_reentry_bound`
- `adversary2_an_importer_loaded_after_a_termination_answers_module_terminated` (red)
- `adversary2_link_of_a_linked_chain_walks_it_once_an_evaluation_terminated`

In `<trees>/swell-impl-modlink/crates/swell/src/module/mod.rs`: the module `adversary2_sizes`. No runner case was needed.

`git status --short` shows only these two files, additions only. Every mutant was put back. The two stride-1 copies were run once and removed; a copy is in `adversary-2/stride1.rs`.

**Commands and result lines**

| Command | Result |
|---|---|
| `modules::`, default | 92 run, 90 passed, 2 failed (my two red cases) |
| `modules::`, collect | 92 run, 90 passed, 2 failed |
| other filters, default / collect | 60/60 / 60/60 |
| `faults::`, default / collect | 3/3 / 3/3 |
| `--lib`, default / collect | 298/298 / 294/294 |
| `--doc host_150` | ok |
| swell-test262 `--test main` | 72/72 |
| `cargo fmt --all -- --check` | exit 0 |
| `sh taskfiles/test-main.sh check` | exit 0 |
| host-requirements-check | exit 0, `224 requirement(s) … 198 test, 26 pending` |
| `slot task host-surface-check` | exit 201, `9 of 53 changed name(s)` |
| `slot --timeout 30m task clippy` | exit 0 |
| `check.sh` over the list of 121 | exit 0, `passed 419 bound 419 B 298 F 121 R 0` |
| unit's CPU script (one pool job, run inline as `slot sh -c` because slot refuses a script under scratch) | no test over 1.5 s default or 2 s collect |

- The nine names `host-surface-check` prints are the code's signatures. The two `Cx`/`HookCx` reads print without a type because they come from the shared macro.
- The slowest in the CPU table: the unit's Cx sweep at 1.799 s collect, my two-cycle case at 1.572 s collect, and `fuzz::host_3_` part 5 at 1.193 s default.
- `git diff --name-only 4f56200b..HEAD` stays within the story's writes, plus the `modules-link-phases` tree that ruling 3 allows.

**Not attacked**

- The ScriptOrModule of a job: there is no `import()` or `import.meta` in the build and no read of the active ScriptOrModule, so I could not observe it.
- A part run of test262 of my own: no finding needed one.

```findings
- file: crates/swell/src/host/agent.rs
  line: 1067
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'An importer loaded after a terminated evaluation answers evaluate_module with ModuleStatus Unlinked, not ModuleTerminated as HOST-74 says for a module importing it; link answers ModuleTerminated, status Unlinked, module_terminated false (case adversary2_an_importer_loaded_after_a_termination_answers_module_terminated, red); an importer linked before answers ModuleTerminated to both'
- file: crates/swell/src/module/evaluate.rs
  line: 104
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing either step charge of reaches_terminated (lines 104 and 123) fails no test of the unit; only adversary2_link_of_a_linked_chain_walks_it_once_an_evaluation_terminated kills them'
- file: crates/swell/src/module/evaluate.rs
  line: 97
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'evaluation_terminated is never cleared, so after one terminated evaluation every link and evaluate_module of an unlinked or linked graph walks the whole graph first; link of the top of a linked chain of 100 costs 1 step before and 200 after (500 modules, 1 and 1000); linking n modules one by one costs about n squared steps'
- file: crates/swell/tests/fuzz.rs
  line: 1352
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'fuzz host_3 never calls the module reads; an unconditional panic in Cx::module_terminated or Agent::module_terminated passes all 8 parts, so the HOST-3 share the unit gave the two new reads is never exercised'
- file: crates/swell/src/host/agent.rs
  line: 1006
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The cycle-root branch of module_evaluation_error_value is unreachable (mutant errfallback survives); every module of a thrown stack gets its own error in step 9'
- file: crates/swell/src/module/evaluate.rs
  line: 84
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The Evaluating-if-terminated arms of evaluable and linkable (link.rs line 206) are covered by reaches_terminated; mutants evalterm and linkterm survive, and only the refusal before entering (no safe point, no step) differs'
- file: crates/swell/src/module/link.rs
  line: 283
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'cx.link from a second current realm throws a SyntaxError of the realm of the module, while cx.evaluate_module makes its promise in the current realm; the design keeps the with_cx realm current for the whole call and the draft throws in the current realm (case adversary2_a_module_evaluated_while_another_realm_is_current, red)'
- file: crates/swell/src/module/evaluate.rs
  line: 380
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'cx.evaluate_module at the reentry_depth bound never runs the body and leaves the module Evaluated for good with a RangeError, rejecting every later promise (case adversary2_evaluate_module_at_the_reentry_bound)'
```
