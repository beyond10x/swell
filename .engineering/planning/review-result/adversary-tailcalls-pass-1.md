---
format: aep.planning-md/3
id: review-result:adversary-tailcalls-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tailcalls: no defect; two missing tests, one stale doc line, one dead guard; corrected'
relations:
- reviews: story:tail-calls-replace-the-frame
revision: 1
---
Adversary pass 1 on the unit tailcalls of wave big-4, on impl/tailcalls at 7dfd3bdd (before the correction 27f093f8), 2026-11-30.
The adversary's own report follows as it was given.

unit: tailcalls (story tail-calls-replace-the-frame), branch `impl/tailcalls` head `7dfd3bdd` plus my uncommitted test additions
verdict: NEEDS-CHANGE (warning only: two missing tests, one stale doc claim, one dead guard; no defect in the implementation found)
cases: executed swell `tail_calls::` 5→14 and swell-compiler 58→59, red 0 on the delivered tree (mutants planted: 4 killed, 1 survived, listed in part 3)
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: files under `<scratch>/wave4/tailcalls/adversary-1/` (listed in part 6)
needs-coordinator: no

## 1. Diff stat

```
 crates/compiler/tests/compile.rs |  146 +++++++++++++
 crates/swell/tests/tail_calls.rs |  450 +++++++++++++++++++++++++++++++++++++++
 2 files changed, 596 insertions(+)
```

Both paths are test files. Every mutant was planted in a file of the tree, run and put back. The `git status --short` after each batch showed only those two files modified.

## 2. Cases added (all uncommitted, all green on the delivered tree)

All are named `adversary_*`. Each was run alone first. The red runs below are against mutants only.

`crates/swell/tests/tail_calls.rs`:

| Case | Asserts |
|---|---|
| `adversary_every_shape_of_a_tail_call_answers_what_the_call_would` | 40 hand-computed values for comma, `?:`, `||`, `&&`, `??`, chains, tagged template, `new`, bound, Proxy, `call`/`apply`, spread, direct and indirect `eval`, `super`, `new.target`, `this`, and generator, async and arrow callees. |
| `adversary_the_positions_of_a_recursion_end_where_the_draft_says` | 22 tail shapes end in `Normal("0")` at `frame_depth` 8, and 15 non-tail shapes end in `RangeError`. |
| `adversary_the_replaced_frame_leaves_nothing_the_callee_reads` | Closures over a block's `let`/`const`/class, mapped and unmapped `arguments`, a callee with more parameters than the caller's, a throw in a replaced catch, return in `finally` over a throw, `for`-`of` closing its iterator. |
| `adversary_a_tail_call_across_realms_keeps_each_realm` | Realm of the error after return, realm of the error for a non-callable callee, `this` of a sloppy callee from another realm. |
| `adversary_frame_depth_counts_mixed_calls_and_reentry_depth_bounds_wrapped_callees` | Mixed tail and plain calls (18 steps end, 19 throw a `RangeError`), and `reentry_depth` still bounding bound, Proxy and detached-`call` callees. |
| `adversary_a_thread_interrupt_ends_a_tail_loop_before_the_step_budget` | The bounded form of HOST-228 (five loop forms). The thread sets the flag 5 ms after the first host call, and the step budget is 5,000,000. |
| `adversary_a_mutual_tail_recursion_of_unequal_frames_holds_one_frame_of_memory` | Two functions with unequal frames; heap after `CALLS` calls equals heap after `CALLS/5` in a room of 3 × `ROOM_FRAMES` probe frames. |
| `adversary_a_script_function_named_eval_is_replaced_like_any_callee` | A global `eval` replaced by a strict script function is tail-called, in plain and spread form. |
| `adversary_a_spread_tail_recursion_credits_its_argument_list` | Spread-call argument lists are credited back; heap after `CALLS/4` calls equals heap after `CALLS/20`. |

`crates/compiler/tests/compile.rs`:

| Case | Asserts |
|---|---|
| `adversary_tail_positions_the_unit_table_leaves_out` | 27 rows of (tail, plain) call counts that the unit's table lacks, plus no `Tail*` instruction in six sloppy forms. The rows cover `a?.b()()`, `(a?.b)()`, nested `try`/`catch`/`finally`, a function made inside a `try` block, `break` out of a `try`, and `new`. |

Two of my first drafts were wrong and are fixed. Rest parameters beside `'use strict'` do not parse. A spread case in a room of a few frames hit `MemoryBudget` on the loop's own garbage; the probe showed a plain loop of spread calls does the same, so it was not tail-related.

Red output of the bounded interrupt case under mutant m1b (the case alone, `check_interrupt` removed at `interp/tail.rs:138`):
```
FAIL [12.438s] tail_calls::adversary_a_thread_interrupt_ends_a_tail_loop_before_the_step_budget
  panicked at crates/swell/tests/tail_calls.rs:774:9:
    left: Terminated(StepBudget)
   right: Terminated(Interrupted)
```
Under the same mutant the unit's `host_228` ends only by the runner's 60 s kill (`11 passed, 1 timed out`). The 12 s is wall time on the loaded node; on the delivered tree the case takes 0.08 s.

## 3. Runs (after the cases existed)

Run lines are from `final-compiler.log`, `final-swell.log` and `final-collect.log`.

| Command | Result |
|---|---|
| `cargo nextest run --locked -p swell-compiler` | `59 tests run: 59 passed`, exit 0 |
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main -E 'test(/^tail_calls::/)'` | `14 tests run: 14 passed`, exit 0 |
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default --test main -E 'test(/^tail_calls::/)'` | `14 tests run: 14 passed`, exit 0 |

- The slowest case of mine is `adversary_a_spread_tail_recursion_credits_its_argument_list` at 1.06 s wall in the default mode, measured in the pool job. It is 0.10 s in the collect mode, where `CALLS` is 50.
- The next slowest are `adversary_the_positions_of_a_recursion_end_where_the_draft_says` at 0.63 s wall and the unit's `host_226` at 0.34 s.
- No case is over 5 s. I took no CPU timing.
- The first collect run of the mutual-recursion case failed with `MemoryBudget` because its room was too small. I raised the room to 3 × `ROOM_FRAMES`. The mutant m7 below shows the case still fails when the credit is lost.

Mutants, one at a time, then put back (each `restored`, `git diff --stat` on the file empty):

| Mutant | Compiler tests | `tail_calls::` tests |
|---|---|---|
| m1 `check_interrupt` removed (`tail.rs:138`) | 59 passed | unit's `host_228` times out at 60 s; my bounded case red (m1b, above) |
| m2 `generator_slot.is_none()` → `true` (`function.rs:112`) | 59 passed | all green (survived, finding 4) |
| m3 `async_slot.is_none()` → `true` (`function.rs:113`) | `a_call_is_a_tail_call_only_where_the_draft_says` red | all green |
| m4 `!c.derived` → `true` (`function.rs:114`) | `a_call_is_a_tail_call_only_where_the_draft_says` red | all green |
| m5 `blocks_tail = false` (`statement.rs:1109`) | unit's table, `disassembly_matches_for_each_source` and my row case red | the unit's `frames_that_must_not_be_replaced_keep_their_frame` and my positions case red |
| m6 `is_ecmascript_function` check removed from the fallback list (`tail.rs:108`) | 59 passed | unit's `host_228` red; my shapes case and my frame-depth/reentry case red |
| m7 `replace_frame` pops without credit (`mod.rs:236`) | not run | unit's `a_tail_recursion_holds_one_frame_of_memory` red; my mutual case and my spread case red |
| m8 `credit(bytes)` removed in `tail_call_spread` (`tail.rs:68`) | not run | only my spread case red; all 5 of the unit's green (finding 2) |

## 4. Findings

1. `crates/swell/tests/tail_calls.rs:201` (`host_228`), CONFIRMED, introduced.
   - What was measured: with the replacement's interrupt check removed, `host_228` ends only at the runner's 60 s kill, the same gap the unit's report states.
   - What reaches it: any future edit of `replace_with_call_frame`.
   - My `adversary_a_thread_interrupt_ends_a_tail_loop_before_the_step_budget` turns it into an assertion (`StepBudget` against `Interrupted`).
   - The flag cannot be preset (the entry of a re-entry reads it) and a host function that sets it is checked on return, so I used a thread started by a host call, with nothing but tail calls after it.
   - The case relies on 5 ms of thread sleep staying under 5M steps, which would take far longer than 5 ms.

2. `crates/swell/src/interp/tail.rs:68` (`credit(bytes)` of `tail_call_spread`), NEEDS-CHANGE, introduced.
   - What was measured: with the credit removed, all five of the unit's tail tests stay green.
   - What reaches it: any `return f(...args)` in strict code leaks the list's charge on every call, to the memory budget.
   - The wave rule says each charge the story promises has one test that goes red when it is removed. My `adversary_a_spread_tail_recursion_credits_its_argument_list` is red under m8 and should be kept or folded into `tail_calls.rs`.

3. `crates/compiler/src/tail.rs:26`, CONFIRMED, introduced.
   - What was measured: the module doc says a block that holds a `using` declaration after the declaration is a blocker, and that "the compile of `using` calls the same two functions around it". `grep -i using` in `crates/syntax/src` and `crates/compiler/src` finds no `using` support, and no code calls `tail_blocker_raise` outside `statement.rs:1111`.
   - What reaches it: nothing; it is a stale claim about code that does not exist, either a doc line to drop or a missing blocker.
   - The brief also says arrows are excluded from `tail_allowed`; the code and the unit's own compile row (`(n) => g(n)` is 1 tail call) include them, which matches the draft.

4. `crates/compiler/src/function.rs:112`, INFEASIBLE (equivalent mutant, a dead guard), introduced.
   - What was measured: m2 passes every compiler and swell test.
   - Why: `generator_body` pushes a `Control::Finally` entry (`function.rs` near line 199), so `is_tail_return` is already false for generators and async generators.
   - What reaches it: nothing today. The guard that carries the generator rule is an accidental `Control::Finally`, and a change to `generator_body` would open generators to `Tail*` with no test going red.
   - `tail_callee`'s `Constructed::None` check also makes the `!c.derived` guard (m4) unobservable at run time; only the compile table catches it.

```findings
- file: crates/swell/tests/tail_calls.rs
  line: 201
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: host_228 ends a mutant without the replacement's interrupt check only at the runner's 60 s kill; the added adversary_a_thread_interrupt_ends_a_tail_loop_before_the_step_budget fails on an assertion instead (StepBudget against Interrupted).
- file: crates/swell/src/interp/tail.rs
  line: 68
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: removing the credit of the spread argument list in tail_call_spread leaves all five tail tests green, so a charge the story promises has no test; adversary_a_spread_tail_recursion_credits_its_argument_list goes red.
- file: crates/compiler/src/tail.rs
  line: 26
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the module doc promises a blocker for a block with a using declaration, but the engine has no using declaration and no code raises that blocker.
- file: crates/compiler/src/function.rs
  line: 112
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the generator_slot guard of tail_allowed is dead because generator_body pushes a Control::Finally entry that already blocks tail position, so replacing it with true leaves every test green.
```

## 5. Attacked and not broken

- **Task-list decision (point 1):**
  - Last-emit retargeting, comma, `?:`, `||`, `&&`, `??`, chains and `a?.b()()` all behave as the draft says, in both the call-count table and the run-time recursion table.
  - `new`, `super.m()`, tagged templates, `f.call`/`apply`, spread, direct and indirect `eval`, `typeof`/`void`/`!`/`+` and `delete` forms all behave as the draft says.
  - Sloppy code holds no `Tail*` instruction, `with` included.
- **What the replaced frame held (point 2):**
  - `try`/`catch`/`finally` in every block combination, the nested-`try` counter, a closure over block bindings, mapped and unmapped `arguments`, a callee with more parameters than the caller's and unequal frame sizes all behave correctly.
  - Both memory-flat cases hold (single and mutual recursion, plain and spread), and `frame_depth` with mixed calls matched my hand count (18 ends, 19 throws).
  - `reentry_depth` for bound, Proxy and detached-`call` callees still throws a `RangeError`.
- **Callee identity and realm (point 3):**
  - Another realm, a non-callable callee, `this`, `new.target`, the home object through `super`, and a global `eval` replaced by a script function (plain and spread) all behave correctly.
- **Interrupts and collection (point 4):**
  - Interrupt, step budget and memory budget each end a loop of tail calls; the collect mode (collection at every safe point) ran green over all 14 cases.
- **Earlier tests (point 5):**
  - The three changed earlier tests still test what their names say; the diff only adds `1 +`.
  - A grep of `crates/swell/tests` and `crates/cli/tests` for strict-code recursion expecting `RangeError` found none that now passes by a tail call; the one sloppy `return f()` at `errors.rs:552` is untouched.
- **Mutants beyond the unit's (point 6):** m3, m4, m5 and m6 were killed. m2 survived only because its guard is dead (finding 4). m7 and m8 test the memory credits.

Not reached:
- A tail call into an async or generator callee that suspends and resumes. It needs a job-running host, so only the first step of generator and async callees is covered (`a34`, `a35`).
- Stack trace or error position after a replacement (`record_throw_site` was read, not probed).
- The test262 run lines under `.out/` and the golden `tail-calls.disasm` against the document.
- A grep of the language scripts beyond `crates/swell/tests` and `crates/cli/tests` for recursion tests that now pass by a tail call.
- The collect mode over mutants (m1 to m8 ran in the default mode only).

## 6. Paths written outside the worktree

All under `<scratch>/wave4/tailcalls/adversary-1/`:
- Run logs: `run1.log` to `run8.log`, `final-compiler.log`, `final-swell.log`, `final-collect.log`.
- Mutant logs: `m1-no-interrupt.log`, `m1b-no-interrupt.log`, `m2-generator.log`, `m3-async.log`, `m4-derived.log`, `m5-trycatch.log`, `m6-ecmascript-check.log`, `m7-no-credit.log`, `m8-no-spread-credit.log`.
- Copies of the mutated files: `orig-m1-no-interrupt`, `orig-m1b-no-interrupt`, `orig-m2-generator`, `orig-m3-async`, `orig-m4-derived`, `orig-m5-trycatch`, `orig-m6-ecmascript-check`, `orig-m7-no-credit`, `orig-m8-no-spread-credit`.
- Scripts and markers: `mut.sh`, `batch.sh`, `final.sh`, `batch.done`, `final.done`.
- Output files of background commands under `<home>/.cache/claude-tmp/<session>/tasks/`.

I committed nothing, and no pool job of mine is running.
