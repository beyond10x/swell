---
format: aep.planning-md/3
id: review-result:tla-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tla after two adversary passes: ready to merge'
relations:
- reviews: story:top-level-await
revision: 1
---
Coordinator's read of the unit `tla` (`story:top-level-await`, wave big-3, slice 11,
order 5) after two adversary passes and two corrections, 2026-11-29. Verdict: ready to
merge into the wave branch.

What the unit is. Top-level `await` and the asynchronous part of module evaluation: the
parser's hold `top-level await` lifted, [[HasTLA]] compiled as `ModuleCode::async_slot`
with the body as an `async` body, and `crates/swell/src/module/async_eval.rs`
(ExecuteAsyncModule, the two settling jobs, GatherAvailableAncestors,
[[AsyncEvaluationOrder]]).

The branch `impl/tla`, base `1c35ca30`, head `e35dc32a`, four commits; 28 files, 3,114
lines added and 147 removed; 733 lines added under `crates/swell/src` in 11 files,
`module/async_eval.rs` 600 lines, `crates/swell/tests/top_level_await.rs` 2,154 with 36
tests:

- `39f09191`, the unit's work (the story sized it at about 1,100 lines and 7 tests).
- `16737087`, the coordinator's: `docs/design/host-interface.md` only, HOST-225 and four
  sentences of decision 10.
- `48df18a6`, correction 1 (8 files, 1,296 lines added and 18 removed; 6 lines of library
  code in `crates/swell/src/host/mod.rs`, the rest tests and doc comments).
- `e35dc32a`, correction 2 (2 test files, 430 lines added and 43 removed).

Before the passes, a ruling on the syntax tests the lift turns red: the test files of
`crates/syntax/tests/` joined the unit's writes for the expectations of its own hold (the
ruling in the row of `namespace` on the wave page), and the unit tests of
`crates/syntax/src/parser/module.rs` with them.

Pass 1 (on `39f09191`): red, 20 cases, 4 failing, 7 findings, one mutant of ten passing
the unit's 7 tests. The four failing cases:

- A checkpoint that a host function makes inside a module body ran a settling job while
  modules of that evaluation were `Evaluating`: with a sibling that awaits, the root's body
  never ran and its promise stayed pending; inside a cycle the awaiting module stayed
  `EvaluatingAsync` for good. The unit's own report had named the path and called it
  harmless.
- A termination in a settling job left a second graph that shared the awaiting module
  waiting for good, where the documentation named the cut module only.
- A resumption refused at the re-entry bound left the module `EvaluatingAsync` with
  nothing asserted about what the host sees.

The coordinator's rulings, which correction 1 built:

1. HOST-225, new (decision 10): `Cx::perform_microtask_checkpoint` called while an
   `evaluate_module` of the agent runs answers `Normal` with both counts 0 at once, takes
   no job and counts no step; the checkpoint after the evaluation runs the jobs in their
   order. It is refused where HOST-81 refuses a nested checkpoint.
2. The modules a settling job had gathered and not yet run when a termination cut it stay
   `EvaluatingAsync`, their promises pending, whichever graph they belong to; the design
   and the section "Termination" of `async_eval.rs` say so.
3. A resumption refused at a depth bound stands as for an `async` function: the job ends
   with the `RangeError`, which `host_clean_up_after_job` gets as `Err`, once.
4. The 20 cases join the unit; the mutant that drops the trace of `Slots::AsyncModule`
   fails `a_graph_the_host_dropped_settles_after_collections`.

Pass 2 (on `48df18a6`): red by two findings, 4 new cases, none failing; the seven findings
of pass 1 closed. The refusal was attacked on six paths inside an evaluation (a function, a
getter, a Proxy trap, a callback of `map`, a `toString` coercion, a script run through
`cx`) and after every end of an evaluation (a throw, the three terminations, the answers
`EvaluationInProgress`, `Evaluated` and `ModuleStatus`, `Cx::evaluate_module` from a
script): the flag `evaluating` is set in two places and put back with no `?` between. Two
mutants of the refusal each fail tests. The two findings:

- `task host-surface-check` exits 201 on the branch, since the changelog does not name
  HOST-225: the coordinator's, written at the merge.
- `an_await_in_a_module_takes_the_turns_of_an_async_function` read 2.22, 1.55 and 1.60 CPU
  seconds alone with a collection at every safe point, then 1.54, 1.54 and 1.53, under a
  bound of 2.

Correction 2 changed two test files and no library line. The turns test became four tests,
one for each awaited shape (a native promise, a thenable, a value, a promise of a chain),
each making the two assertions of the old loop through one helper; they read 0.38 to 0.40
CPU seconds each with a collection at every safe point. The adversary's 4 cases joined:
its steps assertion is folded into the test of HOST-225; its case over every end of an
evaluation, which read 1.74, became four tests, and the memory case of the terminations
part now reaches the budget with 256 KiB left (host bytes charged first, the helper
`leave_room` of `tests/modules.rs` made `pub(crate)`), so that part reads 0.75. The mutant
that drops `|| agent.evaluating` fails 8 tests, the one that drops `agent.checkpointing ||`
fails 3.

What the coordinator read in place of a third pass: the diff of correction 2, the folded
test of HOST-225 (the steps of `qc()` and `q2()` compared, the job and both microtasks run
once after the evaluation, the resumed body and the settling job under HOST-81) and the
terminations test (`Terminated(MemoryBudget)`, `cp 0 0`, the two microtasks surviving).
Nothing the cut tests asserted is dropped.

Runs on `e35dc32a`: the filters `top_level_await`, `modules`, `async_functions`,
`promises`, `jobs`, `hooks` and `misuse` 223 passed in the default mode and 223 with a
collection at every safe point; `cargo fmt --all -- --check`, `task clippy` and the check of
the generated `tests/main.rs` exit 0. On `48df18a6`, whose library code is the head's:
`--lib` 300 and 296, the syntax, compiler and runner crates 276, host requirements 225
lines with 200 tests, `test-stack-profiles` 7 passed in both profiles, the part run `passed
538 bound 538 B 298 F 240 R 0`.

Left for the merge: the changelog entries of the story, of HOST-99 and of HOST-225; eight
files conflict with the two units merged before it (the size of a module record, the list
of holds, the syntax tests of the holds), resolved and tested by the coordinator.
