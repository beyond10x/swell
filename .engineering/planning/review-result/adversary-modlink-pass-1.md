---
format: aep.planning-md/3
id: review-result:adversary-modlink-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit modlink: red, 21 cases, 2 failing, 13 findings, one a blocker, 12 mutants the tests miss'
relations:
- reviews: story:module-linking-and-evaluation
revision: 1
---
Adversary pass 1 on the unit modlink of wave big-3, on impl/modlink at d8ed0db9 (the unit's work), 2026-11-28.
The adversary's own report follows as it was given.

I found one blocker: an evaluation that a budget ends before its first body runs leaves the graph unable to ever run. My two cases for it fail in both collection modes. Mutants also show that several of the unit's tests do not catch the change they are meant to catch.

```
unit: modlink
verdict: red
cases: executed 53→72, red 2
origin: introduced 11, pre-existing 2, undecided 0
wrote-outside-worktree: <scratch>/wave3/modlink/adversary-1 (logs, notes, mutant script)
needs-coordinator: yes
```

Worktree `<trees>/swell-impl-modlink`, head `d8ed0db9`. The counts above are for `modules::`, the same in the default mode and with a collection at every safe point. The runner's `run::` went from 34 to 36 tests, none red. `git status --short` shows only my cases: `modules.rs`, `run.rs` and the new fixture tree. Every mutant was put back after its run.

## Findings

1. **Blocker, introduced.** `crates/swell/src/module/evaluate.rs:150` keeps the new promise in [[TopLevelCapability]] before the walk starts. If a termination comes before the first module is marked as evaluating, the Terminated arm (line 170) neither marks anything nor drops that promise. The module stays `Linked`, and every later `evaluate_module` answers that promise, still pending, and runs no body.
   - Two ways reach it: `Agent::evaluate_module` with 12 bytes of memory left (`modules.rs:3156`, `left: "Pending"`), and `cx.evaluate_module` on a script's steps with 6 steps left (`modules.rs:3127`). Both are red in both modes.
   - It breaks `engine.md` decision 3, "Modules", item 6 ("leaves nothing a later call reads as done"), and the promise of `evaluate_module` "settled before the call returns".
2. **Warning, introduced (mutant).** Removing the `agent.evaluating` check in `Cx::evaluate_module` (`host/mod.rs:1235`) leaves every unit test green. `host_44` only evaluates the module that is already evaluating, so the status check answers the same. HOST-44 says "of any module". Only `adversary_evaluate_of_another_graph_inside_an_evaluation_answers_evaluation_in_progress` goes red.
3. **Warning, introduced (mutant).** Dropping the [[DFSAncestorIndex]] update in `evaluation_returned` (`evaluate.rs:291`) leaves every unit test green; the cycle test checks only the order of the bodies. My tests on the cycle root's promise and on a throw in a cycle go red.
4. **Warning, introduced (mutant).** Dropping the same update in `link_returned` (`link.rs:401`) leaves every unit test green. `adversary_a_throw_in_link_puts_back_every_module_of_the_cycle` goes red.
5. **Warning, introduced (mutant).** Each of the four step charges of linking can be removed alone with every unit test green: the request read (`link.rs:325`), the module visit (353), InitializeEnvironment (543) and ResolveExport (653). The 3,000-step bound of the chain test is too loose to catch any one of them, which breaks the rule "one test goes red when that charge is removed". `adversary_link_spends_the_steps_its_module_documentation_names` (lone 2, then +4, then +8 steps) goes red under all four.
6. **Warning, introduced (mutant).** The step at each module visit of the evaluation walk (`evaluate.rs:229`) can be removed with no unit test red.
7. **Warning, introduced (mutant).** In the runner, two wrong judgements pass the unit's runner tests: a `resolution` negative that passes on any error name (`crates/test262/src/run.rs:658`), and a fulfilled promise that passes a `runtime` negative (line 780). Only `run::adversary_module_runs_are_judged_at_their_phase` goes red.
8. **Note, introduced (mutant).** The step charge in GetExportedNames (`link.rs:757`) has no test. That function is unused until `story:module-namespace-objects`.
9. **Note, introduced (mutant).** Dropping the collector mark through an import slot (`frame.rs:148`) leaves everything green with a collection at every safe point. The mark adds nothing: the importer's environment marks its module, whose loaded modules already mark the target environment. Not a defect.
10. **Note, pre-existing (story text).** The story says `eval("var x")` in module code, with `x` imported, is a `SyntaxError`. In the draft it is not: module code is strict, and the conflict check of `#sec-evaldeclarationinstantiation` step 3 runs only for non-strict eval. The code follows the draft (my case passes), so the `Import` arm at `dynamic_code.rs:859` cannot be reached from module code.
11. **Note, pre-existing (design).** `host-interface.md:1484-1485` declares the reads `module_terminated` and `module_evaluation_error`. They are not built and no story owns them, so the "module_terminated true" part of HOST-74 cannot be seen by a host.
12. **Note, introduced.** `cargo fmt --all --check` exits 1 on the unit's own lines (all of `evaluate.rs`, `link.rs`, `dispatch.rs:749`, `module/mod.rs`, `misuse.rs`, `test262/src/run.rs:672`, ...). No task in `Taskfile.yml` runs fmt, so no gate fails on it. My appended cases are not fmt-clean either.
13. **Note, introduced.** The unit says no branch was added before an existing match. But the by-name lookup in `env/mod.rs:180-185` now evaluates `t.is_none() && code.module...` before the existing kind chain on every lookup that finds a name. The cost is small.

## Cases I added
- `crates/swell/tests/modules.rs`, 19 tests:
  - **Red:** `adversary_an_evaluation_ended_at_any_step_leaves_no_pending_promise_behind`, `adversary_an_evaluation_ended_by_the_memory_budget_leaves_no_pending_promise_behind`.
  - **Green:** `adversary_bodies_run_in_the_order_of_the_drafts_recursion`, `adversary_a_throw_in_a_cycle_is_kept_by_each_module_of_the_stack`, `adversary_a_module_of_a_cycle_answers_the_promise_of_its_cycle_root`, `adversary_resolve_export_answers_as_the_draft`, `adversary_imports_follow_their_targets_through_indirect_exports`, `adversary_every_write_to_an_import_is_a_type_error`, `adversary_an_import_is_read_from_every_kind_of_function`, `adversary_this_is_undefined_in_module_code`, `adversary_a_strict_eval_var_beside_an_import_declares_its_own_binding`, `adversary_a_patched_promise_does_not_change_the_evaluation_promise`, `adversary_a_default_export_read_from_a_cycle_before_its_body_ran`, `adversary_a_link_ended_at_any_step_leaves_all_unlinked_and_links_later`, `adversary_a_chain_of_500_star_exports_resolves_on_the_walks_stack`, `adversary_a_string_export_name_resolves`, `adversary_a_throw_in_link_puts_back_every_module_of_the_cycle`, `adversary_evaluate_of_another_graph_inside_an_evaluation_answers_evaluation_in_progress`, `adversary_link_spends_the_steps_its_module_documentation_names`.
- `crates/test262/tests/run.rs`: `adversary_module_runs_are_judged_at_their_phase` and `adversary_a_planted_wrong_value_fails_a_case_of_the_list`, both green.
- Fixture tree `crates/test262/tests/fixtures/adversary-modules-link/`, 25 files:
  - 9 judgement cases of my own.
  - Under `planted/`, three cases copied from the story's list with one expected value changed: `instn-iee-bndng-let.js`, `eval-gtbndng-indirect-update.js`, `instn-uniq-env-rec.js`. Each fails.
  - Under `control/`, two of them unchanged; both pass.
  - test262's own `assert.js`, `sta.js` and `fnGlobalObject.js` as the harness.
- **Times** (wall seconds, in an ordinary parallel job): no case over 1 s in the last run. The longest is the 500-module star chain, 0.806 s with a collection at every safe point (1.486 s in an earlier, more loaded run). The sums are 0.477 s in the default mode and 1.904 s with a collection at every safe point.

## Commands and results
- `cargo nextest run --locked -p swell --test main -E 'test(/^modules::/)'`: `72 tests run: 70 passed, 2 failed`. The same with `--features collect-every-safe-point`: `72 run: 70 passed, 2 failed`.
- `cargo nextest run --locked -p swell-test262 --test main`: `72 tests run: 72 passed`.
- The mutant runs (16 jobs; `mutants-1.txt`, `mutants.txt`):

  | Mutant | Unit tests | Red tests |
  |---|---|---|
  | `eval44` | survives | only my HOST-44 case |
  | `evaltarjan` | survives | my cycle-root and throw-in-cycle cases |
  | `linktarjan` | survives | my throw-in-link case |
  | `linkvisit` | survives | my link-steps case |
  | `linkrequest` | survives | my link-steps case |
  | `resolve` | survives | my link-steps case |
  | `initenv` | survives | my link-steps case |
  | `evalvisit` | survives | none |
  | `importmark` (collect mode) | survives | none |
  | `names` (`--lib`) | survives | none |
  | `reskind` | survives | my runner case |
  | `fulfilledruntime` | survives | my runner case |

  The four link-step mutants were rerun against the new test alone; with it they read `lone 7, one 10, two 11` and similar instead of the expected (4, 8).
- Other filters: `misuse | fuzz::host_3_ | termination | budgets | eval` 60/60 passed in both modes; `faults::` with fault injection 3/3; `cargo test --doc host_150` `1 passed`.
- `host-requirements-check` exits 0 (`pending by slice: 11:9 ...`); `grep -c 'pending slice 11$'` prints `9`; `host-surface-check` exits 201 with `5 of 49 changed name(s) since 0.12.0 not named`.
- `slot --timeout 30m task clippy` exits 0; `cargo fmt --all --check` exits 1 (finding 12); `sh taskfiles/test-main.sh check` exits 0.
- `git grep 'is not linked before story:module-linking-and-evaluation' -- crates` prints nothing.
- `check.sh` with the 121-case list from `38f88737` on the unit's runs: `passed 419 bound 419 B 298 F 121 R 0`, exit 0, no `regressed` line. Part run line: `test262-slice 11 125 125 0 0 125 121 4 0`.
- Of 10 cases read from all 7 directories of the list, each runs its assertions in the module body; the three planted copies fail.
- `git diff --name-only 4f56200b..HEAD`: only files the story lists. In `module/mod.rs` the unit changed more than the one `mod` line, but each extra hunk follows from the change (two `dead_code` expects removed, `LinkState::default()`, the record size 112→200).
- I read 1,363 library lines of the diff: no `unsafe`, `unwrap`, `expect` or `panic` outside `#[cfg(test)]`.

## What I did not attack
- A module evaluated while the caller's current realm is another one; template-object identity per site; a job queued by module code carrying the module.
- A test of the memory charge for an environment of 10,000 bindings. A module record is charged by its arena at `size_of::<T>()`, which I read but did not test.
- `with`, `new.target`, `super` and `arguments` at the top level of a module.
- `cx.evaluate_module` at the `reentry_depth` bound: by reading, the body's RangeError rejects the promise as a throw would.
- Mutants for `host_48`, `host_3` and `host_157`.
- CPU seconds: `unit-invariants.md` forbids measuring alone, so I report wall seconds from ordinary jobs.
- A `New` module below an `Unlinked` one: by reading it cannot happen, since loading sets `Unlinked` only when a graph ends.
- The order of GetExportedNames: it walks star exports last-first where the draft goes depth-first, but nothing can observe that today because the namespace story sorts the names.
- One rule conflict: `unit-invariants.md` says to plant a defect in a scratch copy; I built the mutants in the worktree, as the brief and the operator order of 2026-11-27 require.

```findings
- file: crates/swell/src/module/evaluate.rs
  line: 150
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A termination before the root becomes Evaluating keeps a pending TopLevelCapability on a Linked module, so every later evaluate_module answers that pending promise and runs no body (12 bytes of room, or 6 steps left).
- file: crates/swell/src/host/mod.rs
  line: 1235
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Removing the evaluating check of Cx::evaluate_module keeps every unit test green because host_44 only evaluates the module under evaluation, while HOST-44 covers any module.
- file: crates/swell/src/module/evaluate.rs
  line: 291
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Dropping the DFSAncestorIndex update of InnerModuleEvaluation keeps every unit test green; the cycle test checks only the order of the bodies.
- file: crates/swell/src/module/link.rs
  line: 401
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Dropping the DFSAncestorIndex update of InnerModuleLinking keeps every unit test green; no test checks that a throw puts a whole cycle back to Unlinked.
- file: crates/swell/src/module/link.rs
  line: 353
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Each of the four step charges of link (lines 325, 353, 543 and 653) can be removed alone with every unit test green, against the rule that one test goes red per charge.
- file: crates/swell/src/module/evaluate.rs
  line: 229
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The step per module visit of InnerModuleEvaluation can be removed with no unit test red.
- file: crates/test262/src/run.rs
  line: 658
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A resolution negative passing on any error name (line 658) and a fulfilled promise passing a runtime negative (line 780) both keep the unit's runner tests green.
- file: crates/swell/src/module/link.rs
  line: 757
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The step charge of GetExportedNames has no test that goes red without it; the function is unused until story module-namespace-objects.
- file: crates/swell/src/interp/frame.rs
  line: 148
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The collector mark through an import slot can be dropped with everything green in the collect mode because the module record path already marks the target environment.
- file: crates/swell/src/dynamic_code.rs
  line: 859
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The story says eval of var x beside an import x is a SyntaxError, but module code is strict and the draft declares it in the eval's own environment; the code follows the draft and this Import arm is unreachable from module code.
- file: docs/design/host-interface.md
  line: 1484
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The reads module_terminated and module_evaluation_error are declared in the host interface but built by no story, so HOST-74's module_terminated true is not observable by a host.
- file: crates/swell/src/module/evaluate.rs
  line: 41
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: cargo fmt --all --check exits 1 on lines the unit wrote in 9 files; no gate task runs fmt.
- file: crates/swell/src/env/mod.rs
  line: 180
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Every by-name lookup in a scope table now evaluates an import check before the existing kind chain, which contradicts the report's claim that no branch was added before an existing match.
```
