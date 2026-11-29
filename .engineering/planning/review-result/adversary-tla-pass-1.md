---
format: aep.planning-md/3
id: review-result:adversary-tla-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tla: red, 20 cases, 4 failing, 7 findings, 1 mutant the tests miss'
relations:
- reviews: story:top-level-await
revision: 1
---
Adversary pass 1 on the unit tla of wave big-3, on impl/tla at 39f09191 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: tla (story:top-level-await), head 39f09191 of impl/tla plus my uncommitted cases
verdict: red
cases: executed 168→187, red 4
origin: introduced 7, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/tla/adversary-1/ (62 files)
needs-coordinator: yes
```

**What changed in the tree.** Only test files, nothing committed, `git status --short` shows only these two:
```
 crates/compiler/tests/compile.rs      |   49 ++
 crates/swell/tests/top_level_await.rs | 1067 +++++++++++++++++++++++++++++++++
```
- I added to the end of `top_level_await.rs` only; its first 566 lines are byte-identical to the unit's.
- I put 10 mutants into library files in the worktree, as the brief ordered. The adversary procedure says to mutate a copy instead; I followed the brief. Each mutant ran in its own pool job and was put back from a saved copy, and `git diff --quiet HEAD` passed after each one.

**Findings** (all covering head 39f09191 plus my cases)

1. **A checkpoint inside a sibling's body leaves the graph hanging** (`top_level_await.rs:691`, red in both modes).
   - Graph: root imports `a.js` (`await 0`) and `b.js` (calls a host function that runs `cx.perform_microtask_checkpoint`).
   - After `evaluate_module`, and again after one more checkpoint: a and b `Evaluated`, root `EvaluatingAsync`, promise `Pending`, notes `[a1,a2,b]`. The root's body never runs.
   - What reaches it: HOST-193 documents a checkpoint called from a host function; `jobs.rs` checkpoint has no check of `evaluating`.
   - The unit named this defect. Fix: a checkpoint called through `cx` while `evaluating` is set runs nothing (as HOST-81 does for a nested checkpoint).
2. **The same defect inside a cycle loses the module's own fulfilment** (`top_level_await.rs:735`, red in both modes).
   - Here `a.js` imports the root. Its body runs to the end (`a2` noted), but its onFulfilled job finds it `Evaluating` and skips it.
   - Afterwards a stays `EvaluatingAsync` for good and the promise stays `Pending`. This breaks HOST-99 and disproves the unit's "nothing is corrupted". Same reach and fix as 1.
3. **A termination in a settling job wedges a graph that does not depend on the cut module** (`top_level_await.rs:1361`, red in both modes).
   - The first module and r2→p2 both wait for one awaiting module, and the first module spins.
   - After the terminated checkpoint and a later normal one: p2 and r2 `EvaluatingAsync`, r2's promise `Pending`, notes `[a,p1]`.
   - The "Termination" section of `async_eval.rs` and decision 10 name only the cut module and the modules waiting for it.
   - What reaches it: a step budget or an interrupt during a checkpoint, with two graphs sharing an awaiting module. Either the code or the documentation must change.
4. **A resumption refused at the re-entry bound leaves the module stuck, with nothing reported** (`top_level_await.rs:1477`, red).
   - Setup: `reentry_depth` 0, and the script calls `cp()`.
   - The script answers `Normal`; the module stays `EvaluatingAsync` and its promise `Pending` for good; the next checkpoint runs 0 jobs; no Terminated and no error reaches the host.
   - This follows decision 3 item 4 for async functions. A ruling is needed on whether a module may be left like this.
5. **None of the unit's 7 tests catches the loss of the `Slots::AsyncModule` trace** (`builtin_function.rs:308`, mutant M10, collect mode).
   - With that arm of `Slots::trace` removed, all 7 unit tests stay green.
   - My case `adversary_a_graph_the_host_dropped_settles_after_collections` catches it: `Terminated(EngineFault)` at `top_level_await.rs:1388`.
6. **The `lifted` helper lost an assertion about the namespace-import hold** (`crates/syntax/src/parser/module.rs:935`). The unit deleted `assert!(parsed.held.is_some())`, which also covered the namespace-import forms. Another test still checks that hold.
7. **`ModuleCode::async_slot` documentation is stale** (`crates/compiler/src/bytecode.rs:1586`). It still says the value is `None` for every module and that the parser holds the source. The unit named this and could not fix it: the story forbids writing `bytecode.rs`.

**Cases added**

Red (4): findings 1 to 4.

Green (16):
- In `top_level_await.rs`:
  - an `await` never reached;
  - three roots sharing an awaiting module, plus `evaluate_module` of that module (it checks the sort of [[AsyncEvaluationOrder]]);
  - one of two dependencies rejected, in both orders;
  - a throw in the settling job while the rest of the list runs;
  - a throw before the first `await`;
  - the body's frame across a suspension;
  - `await` in 13 positions of a module body;
  - the early errors that stand after the lift;
  - checkpoint turns equal to an `async` function's;
  - patched `Promise` functions see no call;
  - the termination premise;
  - dropping the host's handle while collections run (finding 5);
  - a chain of 2,000 waiting modules on a small stack;
  - the draft's figure 5 and the three cycles of two;
  - HOST-44 with a suspended body.
- In `compile.rs`: `adversary_async_slot_is_set_exactly_for_a_top_level_await`.

Times: in the default mode every case is at most 0.48 s. In the collect mode the turns case took 2.34 s wall (run in parallel, not alone); the rest were under 0.8 s. I did not measure CPU seconds of each case alone.

**Commands run** (one pool job at a time, time named on each)

| Command | Result |
|---|---|
| my cases with the unit's 7, default mode | `25 tests run: 21 passed, 4 failed` |
| the same, collect mode | `25 tests run: 21 passed, 4 failed` |
| acceptance filter set (top_level_await, modules, async_functions, promises, jobs), default mode, after formatting | `187 tests run: 183 passed, 4 failed` |
| the same, collect mode | `187 tests run: 183 passed, 4 failed` |
| swell-compiler, my case alone | 1 passed |
| swell-compiler, all | `37 tests run: 37 passed` |
| `host-requirements-check` | `224 requirement(s), 224 line(s): 199 test, 25 pending`; exit 0 |
| `task clippy` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 once I formatted my own file |
| `sh taskfiles/test-main.sh check` | exit 0 |
| `task test-stack-profiles` | release 7 passed, stack-debug 7 passed; exit 0 |
| the three grep checks of the acceptance | `0`, `0`, `1` |

Mutants (one job each, all put back). Each was caught by at least one of the unit's tests except M10:

| Mutant | Caught by |
|---|---|
| M1: step 10 fulfils early | `host_99`, at `:41` |
| M2: `if !waits` → `if true` | `a_graph_waits`, at `:85` |
| M3: rejection not passed to parents | `a_rejected`, `an_evaluation_after` |
| M4: sort comparator reversed | `two_async_siblings`, `gather_available_ancestors_of_many_parents_ends_in_step_budget` (the gather test) |
| M5: rejection drops the error | `a_rejected`, `an_evaluation_after` |
| M6: gather's status check dropped | the termination test |
| M7: gather charge dropped | the gather test |
| M8: merge charge dropped | the gather test |
| M9: rejection charge dropped | `a_rejected` |
| M10: trace arm dropped | none of the 7 (finding 5) |

**Attacked and not broken**
- The draft's figure 5 order and statuses.
- Cycles: both modules awaiting, only the root awaiting (the other module is `Evaluated` at once and its `evaluate_module` answers the root's pending promise), only the non-root awaiting.
- Settling: two roots evaluated before any checkpoint, the rejection paths, the 2,000-module chain on a small stack.
- `then`: thenables have their `then` called, the turn counts match an `async` function, patched `then`, `constructor`, `species` and `resolve` see no call.
- HOST-44: refused inside Evaluate, allowed between checkpoints and from a resumed body (`evaluating` is false while a resumed body runs).
- Termination premise: a marked module never lies below an `EvaluatingAsync` one.
- Parser and compiler: the parser holds (only doc lines changed), the early errors, eval code in a module cannot `await`.
- Other checks:
  - No script can reach the two closures. They live only in the reaction records of an internal promise, so none of the 8 `Slots` matches can be handed one.
  - The ~900 added library lines have no `unsafe`, `unwrap`, `expect`, `panic` or unchecked index.
  - All 24 changed files are in the story's writes or the coordinator's rulings.
  - The three syntax unit tests still assert something a wrong parser would fail.
  - `fuzz::host_3_` has no `await` token, so its sources cannot hold a top-level `await` and its parts' time is unchanged.

**Not attacked:** planted test262 orders, the step sweeps at stride 1 (the unit ran them), a memory sweep of evaluation, the byte comparison of a suspended frame, CPU seconds of each case alone.

**Written outside the worktree:** `<scratch>/wave3/tla/adversary-1/`. It holds 7 scripts, the logs and `.done` files, `saved-M1.rs` to `saved-M10.rs`, `top_level_await.rs.orig`, `compile.rs.orig` and `changed.txt`.

```findings
- file: crates/swell/tests/top_level_await.rs
  line: 691
  category: concurrency
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a checkpoint made by a host function during a synchronous evaluation runs a settling job that skips the still-evaluating importer, so the importer's body never runs and the graph's promise stays pending for good
- file: crates/swell/tests/top_level_await.rs
  line: 735
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: with the awaiting module in a cycle its own fulfilment is dropped, so it reads EvaluatingAsync for good after its body completed, against HOST-99 and the unit's claim that nothing is corrupted
- file: crates/swell/tests/top_level_await.rs
  line: 1361
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a termination inside AsyncModuleExecutionFulfilled drops the rest of its list, leaving a graph that does not depend on the cut module pending for good, which neither decision 10 nor the Termination section of async_eval.rs names
- file: crates/swell/tests/top_level_await.rs
  line: 1477
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: a resumption of a module body refused at the re-entry bound leaves the module EvaluatingAsync and its promise pending for good with no termination or error reported to the host
- file: crates/swell/src/object/builtin_function.rs
  line: 308
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: dropping the Slots::AsyncModule arm of Slots::trace keeps all seven story tests green in the collect mode and is caught only by the adversary case of a graph the host no longer roots
- file: crates/syntax/src/parser/module.rs
  line: 935
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the lifted helper lost its assertion that the namespace-import forms it reads are held, an expectation of another hold
- file: crates/compiler/src/bytecode.rs
  line: 1586
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the doc of ModuleCode::async_slot still says it is None for every module and that the parser holds top-level await
```
