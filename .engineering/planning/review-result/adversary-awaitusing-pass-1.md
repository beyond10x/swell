---
format: aep.planning-md/3
id: review-result:adversary-awaitusing-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit awaitusing: the CPU of a disposal grew with the square of the resources of a scope; no test of await using in a catch or finally body, of the for-await heads or of the runner''s refused run; corrected'
relations:
- reviews: story:await-using-declarations-run
revision: 1
---
Adversary pass 1 on the unit awaitusing of wave big-4, on impl/awaitusing at 6413e654 (before the correction 2d2951ae), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: awaitusing (story await-using-declarations-run), head 6413e654 over base 1844b324, tree swell-impl-awaitusing
verdict: NEEDS-CHANGE
cases: executed 2753→2768 (swell::main), red 1
origin: introduced 5 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 (the work directory adversary-1 beside the unit's brief; files listed in part 6)
needs-coordinator: none
```

## 1. `git --no-pager diff --stat`

The tree is clean (`git status --porcelain` prints nothing). Every file below is uncommitted and was removed again. `main.rs` was restored byte for byte (sha256 eda54314…, same as before).

```
 crates/swell/tests/adversary_await_using.rs        | 709 +++
 crates/swell/tests/adversary_await_using/scenarios.js | 541 +++
 crates/swell/tests/adversary_await_using/syntax-scenario.js | 76 +++
 crates/swell/tests/main.rs                         |   2 +
 4 files changed, 1328 insertions(+)
```

I also planted `crates/test262/tests/adversary_refused.rs` with a one-line `mod` in `crates/test262/tests/main.rs`. Both are removed (sha1 d5c3c6a2…, same as before). The mutants went in through `mutate.sh`, which backs the file up and restores it, with a `cmp` check each time. No file outside the tests was left changed.

The part run wrote `.out/test262-result` and `.out/test262-part` in the worktree. Both are git-ignored. A copy of the unit's earlier `.out/test262-result` is saved in the work directory.

## 2. Cases added (file `adversary_await_using.rs`, module `adversary_await_using`; one extra file `adversary_refused.rs`)

Red now on head:
- `adversary_cpu_of_the_disposal_grows_linearly_with_the_resources`. Red output, the run of that case alone:
  ```
  n=500 ticks 7 steps 7496; n=2000 ticks 74 steps 29996
  assertion failed: CPU ticks 7 for 500 resources, 74 for 2000
  test result: FAILED. 0 passed; 1 failed
  ```
  Steps grow 4.0x and CPU 10.6x for 4x the declarations. An earlier run with 1000 and 4000 gave 15 and 189 ticks, 12.6x.

Green on head. Each fails under a mutant, with the red output captured:
- `adversary_await_using_in_catch_and_finally_bodies_awaits_the_disposal` asserts V8's answers for `await using` directly in a catch body, in a finally body, and in a try with a throwing finally.
  - Under mutant m13 (statement.rs:1327, catch body opened as a sync scope): `left: "SCRIPT Terminated(EngineFault)"` against `incatch,a,t1,ok:c,t2,…`.
  - Under mutant m15 (statement.rs:1369, finally body): `left: "SCRIPT Terminated(EngineFault)"` against `infin,a,t1,ok:v,…`.
- `adversary_for_await_heads_dispose_each_pass` asserts V8's order and tick counts for eight `for await` head scenarios.
  - Under m11 (ResourcesClose of the for-await head dropped): EngineFault.
  - Under m21 (head opened as a sync scope): `CHECKPOINT terminated EngineFault`.
  - Under m22 (AddDisposable(false) in the head): `rej:TypeError`.
- `adversary_refused::adversary_a_run_that_was_refused_is_a_refused_run` and `adversary_the_record_of_a_refused_run_counts_in_test262_refused` (runner).
  - Under runner mutant r1: `assertion failed: ran(None, 1).refused()`.
  - Under r2: `assertion failed: ran(Some(MessageKind::Refusal { slice: 15 }), 0).refused()`.
  - Under r6: `assertion failed: Record::of(&ran(Some(MessageKind::Refusal { slice: 15 }), 0)).refused`.
  - They do not kill r3, r4 or r5 (see the mutant table).
- `adversary_a_chained_rejection_keeps_the_methods_of_the_resources_left` is green in default and in collect mode. It holds the methods of resources still to be disposed that only the list reaches.

Probes, green, kept in the work directory only. Each is over the 1.5 CPU second cap, so none goes into the tree.
- `adversary_step_budget_at_every_count_of_one_disposal`: 585 terminated runs across every step count of one disposal. All ended Alive, no method ran after a termination, and no catch or finally ran before completion. 8.5 s.
- `adversary_memory_budget_sweep_over_one_disposal`: 90 terminated runs, all `MemoryBudget`.
- `adversary_500_terminated_disposals_leave_the_heap`: `live_bytes` equal after 500 terminated disposals.
- `adversary_interrupt_inside_the_job_that_resumes_leaves_the_heap`.
- `adversary_a_disposal_that_never_settles_leaves_the_heap`.
- `adversary_leak_controls`.
- `adversary_quadratic_keeps_over_n_declarations` (prints steps and CPU for n=250, 1000, 4000).
- `adversary_scenarios_a`, `adversary_scenarios_b`, `adversary_scenarios_c`: about 100 JS scenarios printed.
- `adversary_syntax_matrix`: 56 syntax cases.

Scenario answers matched V8 (deno) in log order and microtask ticks, with three exceptions. Swell follows the draft where V8 does not:
- Assignment to an `await using` binding throws.
- `for (await using x = …;;)` parses.
- `await using` directly in a case clause is a SyntaxError.

The collect-mode scenario output is identical to default.

## 3. Suite runs (alone, through the pool; CPU is user plus system on the node)

- `cargo nextest run -p swell --test main -E 'test(adversary_)'`, planted. Last lines:
  ```
  Summary [12.513s] 15 tests run: 14 passed, 1 failed
  FAIL … adversary_cpu_of_the_disposal_grows_linearly_with_the_resources
  cpu user 19.93 system 0.20
  exit 100
  ```
  This was before I shrank the CPU case to n=500/2000. The later single run of that case alone gave the red output in part 2: 0.96 s test time, `cpu user 37.28 system 2.39` for the job including its build.
- The unit's 10 tests, default mode: `10 passed … cpu user 1.08 system 0.13` (1.21 s), exit 0. The slowest test is 0.55 s.
- The unit's 10 tests with `SWELL_FULL_COUNTS=1`: `10 passed … cpu user 1.04 system 0.13`, exit 0. The unit's tests do not read that variable (`grep` finds no use), so the run says nothing more.
- The unit's 10 tests, collect mode, second run on a warm build: `10 passed … cpu user 0.27 system 0.12` (0.39 s), exit 0. The slowest test is 0.06 s. The first run of this pair, which also built, took `cpu user 181.61 system 6.50` (188 s).
- Collect step of the gate (`COLLECT_GATE_FILTER`, `-D warnings`): `661 tests run: 658 passed, 3 failed`.
  - The three failures are `ops::disposal::tests::cases::memory_budget_sweep`, `builtins_weak_ref_checkpoints::a_memory_budget_termination_leaves_the_kept_list` and `builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter`.
  - The unit's own logs list the same three on the base as realm-size reds of another unit, so they are no finding.
  - The count 661 equals `COLLECT_GATE_COUNT` 661.
  - `cpu user 380.58 system 13.28`.
- `-p swell-compiler -p swell-syntax -p swell-test262`: `364 tests run: 364 passed`, `cpu user 49.83 system 2.75`, exit 0.
- `using_declarations::`, `host_164`, `held`, `refusal` in `swell::main`: `70 tests run: 70 passed`, `cpu user 45.03 system 2.67`, exit 0.
- `cargo fmt --all -- --check`: exit 0.
- Part run on head: I passed the story list and both guard lists to `docs/plan/slice-15/run-part.sh`. That is 5561 cases, 503 more than the unit's 5058 because I added `guard-builtins`.
  - The runner printed `test262-refused 0` and `test262-slice 15 74 140 0 0 74 74 0 0`.
  - `check.sh` over the story list printed `passed 5561 bound 5561 B 5490 F 71 R 0`, exit 0.
  - The job took 302 s.

## 4. Findings

**1. Quadratic keeps in the disposal loop. Warning, NEEDS-CHANGE, introduced.**
- Location: `crates/swell/src/interp/using.rs:195`, calling `crates/swell/src/ops/disposal.rs:458-476`. The unit uses the local form `dispose_async_next`, which keeps `3n+1` values per call (room `5n+3`). The owner form `dispose_async_next_in` keeps O(1).
- Measured, with a resource whose method is `async [Symbol.asyncDispose]() {}`: steps linear (14996 for n=1000, 59996 for n=4000) but CPU about 10.6x to 12.6x for 4x n. At n=4000 the disposal took 1.9 to 2.8 s in debug on the node.
- Reaches it: any async function or module with n `await using` declarations in one scope. A source of a few hundred KB costs seconds of CPU while the step budget stays small. That breaks the engine rule that work is charged before it is done.
- The core's own doc comment names the trade-off. Not measured: n beyond 4000.

**2. No unit test covers `await using` directly in a catch body or a finally body. Warning, NEEDS-CHANGE, introduced.**
- Location: `crates/compiler/src/statement.rs:1327` and `:1369`. Mutants m13 and m15 (`holds_await_using(...)` replaced by `false`) pass all 84 unit and compiler tests, including the golden.
- Reaches it: a catch or finally body whose scope is opened as a sync scope would end in EngineFault. `adversary_await_using_in_catch_and_finally_bodies_awaits_the_disposal` shows it.

**3. `for await` and `for` heads with `await using` are pinned only by a bytecode golden. Note, CONFIRMED, introduced.**
- Location: `crates/compiler/src/statement.rs:1171` (ResourcesClose), `:1149` (ResourcesOpen flag), `:1157` (AddDisposable flag).
- Mutants m11, m21 and m22 fail only `compile::disassembly_matches_for_each_source`. No behavior test of the unit runs a `for await (await using …)` head.
- Related: m02 (the handler region starts at `head` instead of `awaited`, resources.rs:173) is also killed only by the golden. By reading the code it changes no behavior. The handler would then also cover `DisposeAsyncNext`, which can only terminate, and handlers do not catch a termination.

**4. The runner's refused-run path has no test that reaches it. Warning, NEEDS-CHANGE, introduced.**
- Location: `crates/test262/src/run.rs:137`, `crates/test262/src/count.rs:347` and `:418`, `crates/test262/src/parts.rs:160` and `:331-334`.
- The unit rewrote `a_held_construct_is_a_refused_run_counted_in_test262_refused` and `the_count_from_parts_of_the_held_tree_prints_what_the_whole_run_prints` to assert 0 refusals, and changed the two fixtures. Nothing can produce a refused run now.
- Six mutants survive all 99 `swell-test262` tests:
  - r1: `counted_refusals > 0` replaced by `false`
  - r2: the Refusal term replaced by `false`
  - r3: the count line skipped
  - r4: the parts writer always writes 0
  - r5: the parts reader reads `"1"` as false
  - r6: the record never carries `refused`
- Reaches it: a future held construct. Its refusal would count as 0 in `test262-refused` and the gate would stay green.
- Not run: the base-commit run of these mutants. That the base's removed assertions would have killed them is read from the deleted lines.
- My two direct tests (`adversary_refused.rs`) kill r1, r2 and r6. r3, r4 and r5 need a test that runs the lines and parts round trip with a refused record.

**5. `Parser::hold` and `HOLDS` are dead code. Note, CONFIRMED, introduced.**
- Location: `crates/syntax/src/parser/mod.rs`, the function behind `#[expect(dead_code)]`. The path from a held construct to the refusal at the end of a parse is untested now.
- Same cause as finding 4. Fine as the unit states it; named so the next hold brings its test.

## 5. Attacked and not broken

- **Spec and V8 order and ticks.** About 100 scenarios across every place (block, function, try/catch/finally, the three loop heads, module top, generators, nesting, closures) matched V8, apart from the three draft-versus-V8 cases above. The syntax matrix matched except the case clause.
- **Faults and terminations.**
  - Step counts from 40 to 123 gave 585 terminated runs, none an EngineFault; no further method ran after a termination.
  - 90 memory-budget terminations ended only in `MemoryBudget`.
  - An interrupt inside the resumed job or inside a method left the heap equal.
  - A disposal that never settles left the heap equal.
  - `live_bytes` returns to its baseline in every control. `heap_bytes` grows by arena capacity even in a plain async function, so I did not use it as a signal.
- **Collection-handle safety.**
  - In `dispose_async_resume` the progress is out of its box while a SuppressedError is made. That is safe only because no safe point lies inside that call (safe points are at instruction dispatch and builtin calls). The resume keeps only the reason and the pending error.
  - The case with fresh getter-made methods and chained rejections passes in collect mode.
  - The core's doc says the owner traces the progress; here it does not during that call. It holds today and would break if the call ever ran script.
  - The frame trace (`frame.rs:333-338`, `progress.trace`) and the core keeps (`disposal.rs:470-475`) cover the list, the pending completion and the awaited value across every safe point I could reach. Mutant m09 (the progress trace removed) is killed by `a_suspended_async_generator_in_an_await_using_scope_survives_collect`.
- **Tests changed outside the story's writes.**
  - `eval.rs` `host_164…`: it pinned refusals 1 to 4 for the held source. It now pins 0 everywhere. The counting arm stays held by the library test `count_refusal_counts_the_message_of_a_refusal_and_no_other`, which is not in the unit's diff.
  - `using-in-eval-and-function.js`: only the positive parse of `await using` changed (two `S` to `N`). No negative case lost.
  - `using_messages.rs` and `using_places.rs`: held expectations became ok. The grammar and early-error expectations are unchanged.
  - `parts.rs`, `run.rs` and the two fixtures: a refused-run behavior lost its only test (finding 4).
  - `collect-mode.yml`: the count is correct.

## Mutant table

Command: the unit's tests plus `swell-compiler`, unless stated. The two the unit calls equivalent are m26 and m27.

| mutant | the unit's test that fails |
|---|---|
| m01 handler `items` +2 changed to +1 | `a_throw_of_the_await_of_a_disposal_is_a_rejection_of_that_resource`, `compile::disassembly_matches_for_each_source` |
| m02 handler start `head` | golden only (equivalent in behavior, finding 3) |
| m03 handler target `done` | `a_throw_of_the_await…`, golden |
| m04 progress not put back at an Await | 9 unit tests |
| m05 progress not put back at resume | 9 unit tests |
| m06 `drop_entries(1)` at resume | 9 unit tests |
| m07 tag of the completion not stored at Done | `a_throw_of_the_await…`, `…survives_collect`, `…reverse_order_in_every_place…` |
| m08 no jump to `done` | 8 unit tests |
| m09 progress not traced | `a_suspended_async_generator_in_an_await_using_scope_survives_collect` |
| m10 begin reads the tag inverted | 7 unit tests |
| m11 for-await ResourcesClose dropped | golden only; my `adversary_for_await_heads_dispose_each_pass` fails (EngineFault) |
| m12 `AddDisposable(false)` in declarators | 9 unit tests plus golden |
| m13 catch body opened sync | none (passes); my catch/finally test fails (EngineFault) |
| m14 try block opened sync | 4 unit tests |
| m15 finally body opened sync | none (passes); my catch/finally test fails (EngineFault) |
| m16 module body opened sync | `await_using_at_the_top_of_a_module_disposes_after_the_last_statement` |
| m17 `LoopJump` to `Jump` | `the_steps_of_a_round…`, `every_backward_jump_is_a_loop_jump`, golden and more |
| m18 function body opened sync | 7 unit tests |
| m19 block opened sync | `…survives_collect`, `the_heap_returns…` and golden |
| m21 for-await head opened sync | golden only; my test fails |
| m22 for-await head `AddDisposable(false)` | golden only; my test fails |
| m23 for-of head `AddDisposable(false)` | `await_using_disposes_in_reverse_order_in_every_place…`, golden |
| m24 `holds_await_using` first statement only | `await_using_costs_one_await…`, `…reverse_order_in_every_place…` |
| m25 rejection read as fulfilled at resume | 4 unit tests |
| m26 `drop(progress)` at Done removed | passes: equivalent (the variable drops at the end of the same instruction, no safe point between) |
| m27 both tail-blocker calls removed (resources.rs:135, :195) | passes: equivalent (no tail calls in async functions, and the Finally control entry already stops them) |
| r1 … r6 (runner, see finding 4) | none (all pass); r1, r2, r6 fail my `adversary_refused` tests |

No mutant needs the part run to be caught.

## 6. Did not do and paths written

Not done:
- Base-commit runs of the runner mutants.
- n beyond 4000 for the quadratic case.
- The claim that `throw_site` is not put aside across the async disposal. I read where `throw_site` is used but did not attack it; its only consumer I looked at is diagnostics.
- The claim that `Frame` stays 232 bytes.
- The whole workspace suite.

Paths written outside the worktree: the work directory `adversary-1` beside the unit's brief. It holds the scenario files, the Rust cases (`adversary_await_using.rs`, `adversary_refused.rs`), the plant, unplant and mutant scripts, the run logs, the V8 result files and `unit-result` (the unit's earlier `.out/test262-result`). Scratch only. Nothing is left in `/tmp`.

```findings
- file: crates/swell/src/interp/using.rs
  line: 195
  category: quadratic-cost
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The disposal loop calls the local core dispose_async_next, whose keeps are O(n) per call: n resources that all await cost O(n^2) CPU for O(n) steps (n=500 to 2000: 7 to 74 CPU ticks, steps 4.0x; n=1000 to 4000: 15 to 189 ticks). The step budget does not bound the CPU. Use dispose_async_next_in or charge the keeps.'
- file: crates/compiler/src/statement.rs
  line: 1327
  category: test-gap
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No unit test covers await using directly in a catch body (line 1327) or a finally body (line 1369): replacing holds_await_using by false passes all 84 unit and compiler tests; the scope then ends in EngineFault (adversary_await_using_in_catch_and_finally_bodies_awaits_the_disposal).'
- file: crates/compiler/src/statement.rs
  line: 1171
  category: test-gap
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The for-await and for heads with await using (lines 1149, 1157, 1171) are pinned only by the bytecode golden; no behavior test of the unit runs such a head. The mutants fail only compile::disassembly_matches_for_each_source. adversary_for_await_heads_dispose_each_pass is red under each of them.'
- file: crates/test262/src/run.rs
  line: 137
  category: test-gap
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No test reaches the runner refused-run path since no construct is held: Ran::refused (run.rs:137), the record (count.rs:347), the count line (count.rs:418) and the parts write and read (parts.rs:160, :331) survive six mutants against all 99 swell-test262 tests. A future held construct would count 0 refused runs with a green gate.'
- file: crates/syntax/src/parser/mod.rs
  line: 576
  category: dead-code
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Parser::hold and the empty HOLDS are dead code behind #[expect(dead_code)]; the path from a held construct to the refusal at the end of a parse has no test left.'
```
