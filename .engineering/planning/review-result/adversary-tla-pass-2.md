---
format: aep.planning-md/3
id: review-result:adversary-tla-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit tla: red by 2 findings, 4 cases, none failing, one test over its CPU bound'
relations:
- reviews: story:top-level-await
revision: 1
---
Adversary pass 2 on the unit tla of wave big-3, on impl/tla at 48df18a6 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

unit: tla
verdict: red
cases: executed 214→218, red 0
origin: introduced 2, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/tla/adversary-2/ (scripts, logs, saved mutant files)
needs-coordinator: yes

```
 crates/swell/tests/top_level_await.rs | 378 ++++++++++++++++++++++++++++++++++
 1 file changed, 378 insertions(+)
```

**Findings**

1. One acceptance command fails: `slot task host-surface-check` exits 201. Its output: "HOST-225 changed since 0.12.0 and [Unreleased] does not name it ... write `HOST-225` under "### Host interface" of "## [Unreleased]" in CHANGELOG.md; conformance/host/surface.txt has no line of it". HOST-225 came in with `16737087`. Neither `CHANGELOG.md` nor `conformance/host/surface.txt` is in the unit's writes or the rulings, so the coordinator decides who adds them. Origin: introduced.
2. The turns test (`top_level_await.rs:1246`) went over the 2 CPU s bound once. On the build node, collect mode, the test alone read 2.22, 1.55 and 1.60 CPU s. A second job read 1.54, 1.54 and 1.53. The first round of the first job is over the bound. The lowest reading, 1.53, is above the unit's 1.41, which was measured outside the pool. Origin: introduced.

**Item 1: your 20 cases as the unit took them**
- All 20 are there: 19 in `top_level_await.rs` and `async_slot_is_set_exactly_for_a_top_level_await` in `compile.rs`. The unit folded none (7 + 1 + 19 = 27 `top_level_await::` tests).
- The cases left unchanged have the same length as mine. I made this comparison before this session's context was compacted, and I did not redo it against my `adversary-1` copies afterwards.
- The four changed cases match the rulings:
  - Sibling and cycle: only the notes changed, to `["a1","cp 0 0","b","a2","root"]`. The final states, the `Evaluated` of `a` and the fulfilled promise are still asserted.
  - Termination case (ruling 2):
    - asserts `p2` and `r2` `EvaluatingAsync`, not marked;
    - asserts the promise pending after the terminated checkpoint and after a later one;
    - asserts that `evaluate_module(r2)` answers the same promise and runs no body;
    - asserts that a separate graph still evaluates and settles.
  - Re-entry case (ruling 3): `clean-up RangeError` is noted once, the module stays `EvaluatingAsync` and its promise pending, and a later checkpoint returns (0,0).

**Item 3: HOST-225**
- **Where the flag is set:** `evaluating` is set only in `evaluate_module_guarded` (evaluate.rs:170–172) and `async_module_function` (async_eval.rs:279–284). Both put it back unconditionally, with no `?` between setting and restoring.
- **Paths inside an evaluation:** case 3 calls `qc()` from a function, a getter, a Proxy trap, a `[].map` callback, a `toString` coercion, and a script that `sc()` runs through `cx`. All six answer `cp 0 0`; the later checkpoint returns (0,12) and the 12 microtasks run in order, once.
- **Hooks:** not attackable, because `HookCx` has no checkpoint and no `evaluate_module`.
- **Flag put back after every end of an evaluation (case 2).** The ends covered:
  - a throw;
  - termination by steps, by memory and by an interrupt;
  - an `EvaluationInProgress` answer;
  - a module `Evaluated` already;
  - a `ModuleStatus{New}` answer;
  - `Cx::evaluate_module` from a script, for a body that ends normally and one that throws.

  In every case the next checkpoint runs the queued jobs once, in order, with the right counts. A second checkpoint returns (0,0). A script's `qc()` then gives `m1 m2 cp 0 2`. The jobs survive all three terminations.
- **Steps:** `last_entry_steps()` is the same for `qc()` and for `q2()` (queue only, no checkpoint), with a promise job queued before the call. The unit's `host_225` test does not assert this; case 1 does.
- **Mutant R1** (drop `|| agent.evaluating`): 6 tests fail, among them the unit's three at `:609`, `:764` and `:811`, and my cases 1–3.
- **Mutant R2** (drop `agent.checkpointing ||`): `jobs::host_81_…` (jobs.rs:445), `jobs::host_197_…` (jobs.rs:580) and `host_225` at `:638` fail. Only the resumed-body line of `host_225` catches it. A synchronous body that a settling job runs is also covered by `evaluating`, which `async_module_function` sets.

**Item 4: the "Termination" docs of `async_eval.rs`**
- Case 4 agrees with the text, for a cut resumed body and for a synchronous body that a settling job ran:
  - the cut module stays `EvaluatingAsync`, not marked;
  - the root's promise stays `Pending`;
  - two later checkpoints change nothing;
  - `evaluate_module` answers the same promise.

  No sentence is contradicted.

**Item 5: `lifted`**
Each mutant fails `held_forms_answer_their_module_once_lifted`:
- S1 (drop the namespace hold at module.rs:222): fails at module.rs:942.
- S2 (drop the namespace hold at module.rs:336): fails at module.rs:942.
- S3 (put the top-level `await` hold back in `await_at_top_level`): fails at module.rs:944.

Every mutant was put back and checked equal to HEAD.

**Cases added** (`crates/swell/tests/top_level_await.rs`, green in both collection modes):
- `adversary2_a_refused_checkpoint_spends_no_step_of_the_entry` (:1892, the steps assertion at :1922)
- `adversary2_the_refusal_ends_with_every_end_of_an_evaluation` (:1933; 2.94 s wall in collect mode)
- `adversary2_the_refusal_holds_on_every_path_inside_the_evaluation` (:2042)
- `adversary2_a_body_a_termination_cut_stays_evaluating_async` (:2080)

**Commands and result lines**

| Command | Result |
|---|---|
| adversary2_ default | 4 tests run: 4 passed, 1928 skipped |
| adversary2_ collect | 4 tests run: 4 passed, 1900 skipped |
| 7 filters, default | 218 tests run: 218 passed, 1714 skipped |
| 7 filters, collect | 218 tests run: 218 passed, 1686 skipped |
| `swell --lib` default | 300 tests run: 300 passed |
| `swell --lib` collect | 296 tests run: 296 passed |
| syntax + compiler + test262 `--lib --test main` | 276 tests run: 276 passed |
| `slot --timeout 30m task clippy` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `sh taskfiles/test-main.sh check` | 9 crate(s) with tests, each with one integration-test binary; exit 0 |
| host-requirements-check | 225 requirement(s), 225 line(s): 200 test, 25 pending; exit 0 |
| `slot task host-surface-check` | 1 of 55 changed name(s) since 0.12.0 not named; exit 201 |
| `slot --timeout 30m task test-stack-profiles` | release 7 passed, stack-debug 7 passed; exit 0 |
| R1, R2 (`top_level_await::` and `jobs::`) | 49 tests run: 43 passed, 6 failed; 49 tests run: 46 passed, 3 failed |
| S1, S2, S3 (syntax `--lib --test main`) | 148 tests run: 6, 5 and 7 failed |
| `git diff --name-only 1c35ca30..HEAD` | nothing outside the story's writes and the files the rulings name |
| Library lines of `git diff 16737087..HEAD -- crates/swell/src` | one code line (`if agent.checkpointing \|\| agent.evaluating {`), the rest doc comments; no unsafe, unwrap, panic, index or overflow; no new dependency |

**Not attacked**
- Mutants M1–M10 were not rerun (M10 per the unit's report).
- `check-runner`, `slow`, test262 and the part run were not run, as ordered.
- The hook path and `host_get_import_meta_properties` cannot be attacked on this branch.
- The 20-case comparison was not redone against my `adversary-1` copies (see item 1).

**Pass-1 findings**
1. Checkpoint inside a sibling body: closed (green; fails under R1 at :764).
2. The same inside a cycle: closed (green; fails under R1 at :811).
3. Termination cuts the settling job: closed by ruling 2 (asserted, and case 4 agrees with the docs).
4. Resumption refused at the re-entry bound: closed by ruling 3 (asserted once).
5. M10 missed: closed (the unit reports a failure at :1488; I did not rerun it).
6. `lifted` assertion: closed (S1 and S2 fail at :942, S3 at :944).
7. Stale `bytecode.rs` doc: closed (lines 1586–1589 now describe the field).

```findings
- file: CHANGELOG.md
  line: 12
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'slot task host-surface-check exits 201: HOST-225 (added in 16737087) is not named under "### Host interface" of [Unreleased] and conformance/host/surface.txt has no line for it; neither file is in the unit''s writes'
- file: crates/swell/tests/top_level_await.rs
  line: 1246
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'an_await_in_a_module_takes_the_turns_of_an_async_function alone, collect mode, on the build node read 2.22, 1.55, 1.60 CPU s (a second job 1.54, 1.54, 1.53); one reading is over the bound of 2, and the lowest is above the unit''s 1.41'
```
