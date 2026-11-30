---
format: aep.planning-md/3
id: review-result:adversary-iterzip-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit iterzip: no wrong answer; 8 of 22 mutants passed the unit''s four tests (two step charges, the cap of the buffer, the trace of the keys, four held by test262 only), one guard is redundant; corrected'
relations:
- reviews: story:iterator-concat-zip-chunks-and-windows
revision: 1
---
Adversary pass 1 on the unit iterzip of wave big-4, on impl/iterzip at 1f138825 (before the correction 33005a8d), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: iterzip, branch impl/iterzip at 1f138825 (unit diff 2c23fbee..HEAD), tree plus my uncommitted adversary cases
verdict: NEEDS-CHANGE (no defect in the code found; the unit's own tests leave 8 planted mutants alive)
cases: executed 49→60 default (acceptance filter, plus my 11), 48→54 collect (plus my 6 run, 5 ignored there); red 0 on the unit's tree, red 17 of 22 planted mutants
origin: introduced 9 / pre-existing 0 / undecided 0
wrote-outside-worktree: <scratch>/wave4/iterzip/adversary-1/ (scripts, logs, mutated copies); `.out/test262-result` and `target/` inside the worktree (git-ignored, written by pool jobs)
needs-coordinator: no
```

**1. `git --no-pager diff --stat`** (tracked files only; `adversary_iterzip.rs` is untracked, 904 lines)
```
 crates/swell/tests/main.rs | 2 ++
 1 file changed, 2 insertions(+)
```
`git status --short` is `M crates/swell/tests/main.rs` and `?? crates/swell/tests/adversary_iterzip.rs`. `statics.rs` is byte-identical to HEAD after every mutant (`cmp` against the saved good copy, `git diff --quiet HEAD -- crates/swell/src`). No non-test path is touched. The `main.rs` line is in generated order (`sh taskfiles/test-main.sh check` exits 0).

**2. Cases added** (`crates/swell/tests/adversary_iterzip.rs`; all green on the unit's tree)

| Case | What it asserts |
|---|---|
| `adversary_concat_against_the_draft` | read order, lazy open, `return` before and mid, bad `next`/result/iterator, same iterable twice, String object, a `return` that throws or answers a non-object, property attributes |
| `adversary_zip_against_the_draft` | options and mode, `padding` read only in `longest`, padding longer, exact and shorter than the iterators, all `strict` cases, `shortest` closes in reverse, `longest` does not re-step, first error of `return` wins, a throw completion wins, no iterators |
| `adversary_zip_keyed_against_the_draft` | key order, undefined and non-enumerable skipped, null prototype, Proxy trap order, padding read by key, strict mismatch closes |
| `adversary_chunks_and_windows_against_the_draft` | 17 sizes × 2 methods with the order of the close, `undersized` cases, 2/2/1 chunks, ring wraps, fresh arrays, `return` after the partial, `next` after the end |
| `adversary_helper_protocol_and_reentry` | helper of a helper, zip of zips, `next` and `return` called inside a round, a `done` getter, a window, a chunk and a concat, two zips sharing one underlying iterator |
| `adversary_a_termination_inside_a_close_and_the_padding_runs_no_more_returns` | no further `return` after a termination in a `return`, in `padding`, in a `next` (both modes) |
| `adversary_loops_without_an_instruction_end_in_the_step_budget` | `chunks` and `windows` of 2^32-1, `zip` and a 200,000-argument `concat` end in the step budget |
| `adversary_the_lists_are_credited_when_the_helper_is_dropped` | after a warm-up the heap returns to the base for each kind (both modes) |
| `adversary_values_only_the_helper_holds_survive_a_growth_and_a_collection` | 18 fresh objects, Symbol and String keys made at run time, and ring and chunk buffers, kept across collections (both modes) |
| `adversary_a_round_charges_one_step_beside_the_call` | pins 3 steps per value for `chunks` and `windows` and 8 per empty iterable for `concat`; red under m17 and m18 |
| `adversary_a_buffer_grows_to_the_size_and_no_further` | the heap with `chunks(128)` is at least 28 values above `chunks(100)`, same for `windows`; red under m12 |

Red output of the last two cases on a mutant, from `mut-m17-default.log` and `mut-m12-default.log`: `adversary_a_round_charges_one_step_beside_the_call` and `adversary_a_buffer_grows_to_the_size_and_no_further` are the only failures in 15 tests.

**3. Commands**
- `cargo nextest run --locked -p swell --no-fail-fast <my cases>` default: 9 tests, 9 passed, exit 0. Before that, 5 reds were my own script errors, fixed.
- The same with `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect`: 4 tests, 4 passed, exit 0.
- Acceptance filters plus mine: default 79 passed, collect 73 passed, both exit 0. The 79 and 73 come from substring filters, so they are not comparable to the unit's 49 and 48.
- `slot --timeout 30m task test-stack-profiles`: exit 0, 57 s, no test failed.
- test262 part, base tree: `test262-slice 15 203 406 0 0 203 201 2 0`, which reproduces the unit's claim. I did not run `check.sh`, because no base `runs.tsv` is in the tree.
- CPU of each test alone (user plus sys, with cargo and nextest overhead of 0.18 s included):

| Test | Default | Collect |
|---|---|---|
| `a_chunk_buffer_is_charged_to_the_memory_budget` | 0.92 to 1.03 | 0.16 to 0.20 |
| `a_termination_in_a_zip_round_runs_no_return` | 0.17 | 0.26 |
| `the_helpers_keep_their_handles_and_values_across_a_collection` | 0.19 | 0.33 |
| `zip_charges_a_step_per_iterator_and_closes_all_in_reverse_on_an_error` | 0.25 | 0.26 |
| my slowest, `…lists_are_credited…` | 1.17 | 0.54 |
| my `…loops_without_an_instruction…` | 0.70 | 0.50 |
| my other cases | 0.21 to 0.26 | 0.18 to 0.45 |

  None is over 1.5 (default) or 2 (collect). The first row of the first job read 46 s and 305 s because it included a compile. I read the chunk test again in a second job.

**4. Findings**

1. `statics.rs:1303`, `window_step` loop charge: with it removed, all 4 unit tests, the part of test262 (not run for this mutant) and all my other cases stay green (mutant m17). Only my `adversary_a_round_charges_one_step_beside_the_call` goes red. The rule "one test red per promised charge" is not met. Introduced.
2. `statics.rs:609`, `concat_step` loop charge: same, mutant m18, red only under my case. A concat of empty iterables is still bounded through the call path, but the charge is unpinned. Introduced.
3. `statics.rs:1349`, the cap `most = size` of `grow`: with `usize::MAX` all unit tests stay green (m12). Only `adversary_a_buffer_grows_to_the_size_and_no_further` is red. Without the cap a `chunks(100)` buffer reserves 128. Introduced.
4. `statics.rs:534`, `trace` of `keys`: skipping it in collect mode leaves the unit's `the_helpers_keep_their_handles…` green (m14). Its zipKeyed keys are script literals. Only my case, which makes the Symbol and String keys at run time, is red. Introduced.
5. Mutants killed only by test262 in the unit's own lane (part run 201, passed cases after the mutant in brackets): `:424` `close_all` stops at the first `return` error (m02, 195), `:1143` and `:1168` strict mismatch closes nothing (m05, 197), `:1101` shortest steps the iterators after the ended one (m06, 197), `:172` `MAX_SIZE` is 2^32 (m11, 199). The unit's four tests stay green, and my cases are red on all four. Introduced.
6. `statics.rs:411`, the termination guard at the top of `close_all` (m04): all tests green. It is equivalent, because `Agent::iterator_close` answers a termination untouched (`ops/iteration.rs:297`). INFEASIBLE, a redundant guard. Introduced.
7. Killed by the unit's own tests: m01 forward order, m03 `close_all_error`, m07 ring `start` not advanced, m08 `window_array` from 0, m09 buffer not emptied, m10 `finished` not set, m13 `pending` untraced, m15 buffer untraced, m16 concat iterables untraced, m19 padding untraced, m20 iterators untraced, m21 `iterated` untraced, m22 concat `inner` untraced.
8. Not a defect, as asked: no value lives across a safe point. A collection runs only at calls of builtins, script and the host, and at the interpreter loop (`safe_point`). `reserve_vec_within`, `grow`, `array_create`, `create_data_property` and `make_iterator_helper` never reach one. So `zip_step` `result`, `window_step` `value`, `open_all` and `open_keyed` `record` and `key`, `fill_padding` `item`, `make_array` `array` and `keyed_results` `object` need no kept slot. My values case shows this in both modes.
9. The local `record.done` copy in `window_step`, `zip_member` and `strict_end` is not written back. No second step can follow, because the helper ends on done and on error. My "next after the end calls nothing" cases pass.
10. The memory points of brief item 4 held. The heap returns to the base after zip, zipKeyed, windows, chunks, concat and a mix, and I found no leak. `chunks` and `windows` of 2^32-1 end in the budget.
11. The unit's report says `the_helpers_keep…` takes 1.80 s in collect mode; I measured 0.33 s CPU.

**5. Attacked and not broken**
- Every draft step of the brief's item 3, in `adversary_*_against_the_draft`.
- Re-entry of `next` and `return` on the same helper (TypeError both) and through a second zip.
- A termination in a round, in a `return` and in `padding` (no further `return`).
- The step and memory budgets and the credit of the lists.
- The cut counts in collect mode still assert the same properties: reverse close order, no `return` after a termination, kept values.

**Not attacked:** a `this` or call from another realm; a zip of 10,000 iterators (I used 600 and 40); the full test262 run and `check.sh` against a base run; `task test-realm-sizes`, clippy and `forbid-unsafe-check`.

```findings
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 1303
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the per-round step charge of window_step can be removed with every unit test and the test262 part-run lane unchanged, only adversary_a_round_charges_one_step_beside_the_call goes red
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 609
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the per-round step charge of concat_step can be removed with every unit test green, only adversary_a_round_charges_one_step_beside_the_call goes red
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 1349
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: ignoring the cap most of grow for the chunks and windows buffer leaves every unit test green, only adversary_a_buffer_grows_to_the_size_and_no_further is red
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 534
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: trace skipping the zipKeyed keys leaves the unit's collect-mode tests green because their keys are script literals, only adversary_values_only_the_helper_holds_survive_a_growth_and_a_collection is red
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 424
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: close_all stopping at the first return error is killed only by test262 (201 to 195) and by my cases, the unit's four tests stay green
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 1143
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a strict-mode mismatch that closes no other iterator is killed only by test262 (201 to 197) and by my cases, the unit's four tests stay green
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 1101
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a shortest-mode zip that steps the iterators after the ended one is killed only by test262 (201 to 197) and by my cases, the unit's four tests stay green
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 172
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: MAX_SIZE of 2^32 instead of 2^32-1 is killed only by test262 (201 to 199) and by my cases, the unit's four tests stay green
- file: crates/swell/src/builtins/iterator/statics.rs
  line: 411
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the termination guard at the top of close_all is equivalent because Agent::iterator_close already answers a termination untouched, so no test can tell its removal
```
