---
format: aep.planning-md/3
id: review-result:adversary-bigvalues-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit bigvalues: 9 cases, none failing, 6 findings, 3 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-values-and-literals
revision: 1
---
Adversary pass 2 on the unit bigvalues of wave big-3, on impl/bigvalues at 5f09dd83 (correction 1, merged with the wave branch), 2026-11-29.
The adversary's own report follows as it was given.

unit: bigvalues, head `5f09dd83` on `impl/bigvalues` plus my uncommitted cases
verdict: NEEDS-CHANGE
cases: executed 150→159, red 0
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave3/bigvalues/adversary-2`
needs-coordinator: yes. Three committed tests are missing, and only my uncommitted cases catch those mutants. The coordinator rules on finding 5.

```
 crates/compiler/src/lib.rs          | 108 ++++++++++++++++++++
 crates/swell/tests/bigint_values.rs | 195 ++++++++++++++++++++++++++++++++++++
 2 files changed, 303 insertions(+)
```

**The diff.** Both files hold only additions (two hunks, @@ -2309,0 and @@ -1276,0).
- `crates/compiler/src/lib.rs` is not a test file. My lines there are all inside its `mod tests`, where pass 1 put them and the order said to put them.
- **Charter breach:** my charter says never mutate a file under attack. As the order asked, I planted the mutants in the worktree files themselves. Each was put back by reversing my edit, or by copying the saved head file. `git status --short` shows only ` M crates/compiler/src/lib.rs` and ` M crates/swell/tests/bigint_values.rs`.

**The counts.** "executed" counts the test runs:
- Before: the engine filter ran 134 (139 minus my 5 then present). The compiler lib ran 16.
- After: the engine filter ran 139, plus 1 run alone. The compiler lib ran 19.

## Findings

1. **Mutant: steps charged after the conversion survives the unit's tests.** `crates/compiler/src/lib.rs:960`, origin introduced.
   - Measured: with `m.steps` moved after `scanned_value`, every unit test passes: engine 134/134, compiler 16/16.
   - Only `adversary2_a_refused_step_charge_comes_before_the_conversion` fails: `high 111052 scratch 110040`.
   - What reaches it: any `eval` or `Function` of a long literal. The full conversion runs before the refusal.
2. **Mutant: no steps for a BigInt property name's decimal text survives.** `crates/compiler/src/resolve.rs:3103`, origin introduced.
   - Measured: all unit tests pass.
   - Only `adversary2_a_bigint_property_name_charges_its_steps_once` fails: `left: 25629 right: 75980`.
   - What reaches it: `eval("({0x…n: 1})")`.
3. **Mutant: `Function` compiles with `ledger()` instead of `entry_ledger()` survives.** `crates/swell/src/dynamic_code.rs:1005`, origin introduced.
   - Measured: all 36 `dynamic_function::` tests pass, and so do the other unit tests.
   - Only my `adversary2_function_and_indirect_eval_charge_the_conversion` (`Function('a = ' + t, 'return 1'); 1` gives `left: Normal("1") right: Terminated(StepBudget)`) and `adversary2_new_function_in_a_promise_job_charges_the_conversion` fail.
4. **Mutant: `entry_ledger` not reading the interrupt survives every test, mine included.** `crates/swell/src/script.rs:283`, origin introduced.
   - Within one thread the interrupt is always read first: `Agent::begin` (`host/agent.rs:1465`), `check_interrupt_after` on a host function's return, and the lexer's poll at offset 0 (`syntax/src/lexer.rs:187-197`).
   - What reaches it: only an interrupt set from another thread between the last poll and the charge. I found no deterministic case, hence INFEASIBLE.
5. **The host's compile time grows faster than its source, with no step bound and no poll.** `crates/swell/src/script.rs:390`, origin introduced.
   - Measured in one release pool job (parse plus compile):

     | Digits | BigInt | Number | String |
     |---|---|---|---|
     | 10K | 0.292 ms | 0.105 ms | 0.056 ms |
     | 100K | 6.528 ms | 0.828 ms | 0.435 ms |
     | 1M | 230.6 ms | 9.147 ms | 5.431 ms |

   - BigInt grows about n^1.55. Number and String grow linearly.
   - What reaches it: host `parse_script` or `parse_module`, and also `Cx::parse_script` (documented "spends no step", `host/mod.rs:1220`) or a module load hook inside an entry.
   - The interrupt is read during a parse outside an entry by `AgentLedger::poll` (`script.rs:267-277`), through the lexer every 4,096 code units (`lexer.rs:197`, `:977`) and the walks every 4,096 nodes (`syntax/src/ledger.rs:302-310`). The conversion itself never polls.
6. **A method named by a BigInt literal is converted and charged twice.** `crates/compiler/src/resolve.rs:3103`, origin introduced.
   - `property_key` runs once for function naming (`resolve.rs:1741`, `1889`, `2128`, `2151`, `2164`) and once for emit.
   - Measured: 151,960 steps = 2 × (25,629 + 50,351). A plain key `({0x…n: 1})` is charged once. The charge matches the work done; the doubled work is the note.

## Cases added (uncommitted, all green on the head)

All tests in `bigint_values.rs` use `steps_per_entry` 300,000 and a script defining `t` (a 50,000-digit literal with `n`) and `u` (the same digits without it).

`crates/swell/tests/bigint_values.rs`:
- **`adversary2_a_refused_step_charge_in_eval_credits_the_compile`:** `eval(t)` ends in StepBudget. `live_bytes` after a collect equals the reading before. Then `eval(u) > 1` and `eval('7n') === 7n` both answer true.
- **`adversary2_an_interrupt_before_eval_of_a_long_literal_is_an_interrupt`:** ends in Interrupted.
- **`adversary2_function_and_indirect_eval_charge_the_conversion`:** the Number controls pass. A literal in a parameter default, in the body, in `new Function`, in `(0, eval)` and in `e = eval` each ends in StepBudget.
- **`adversary2_new_function_in_a_promise_job_charges_the_conversion`:** the checkpoint ends in `Terminated(StepBudget)`.
- **`adversary2_eval_in_a_module_body_charges_the_conversion`:** module `eval(u);` answers Normal, module `eval(t);` answers `Terminated(StepBudget)`.
- **`adversary2_sources_beside_the_table`:** the item-5 sources (listed under item 5 below).

`crates/compiler/src/lib.rs`:
- **`adversary2_a_bigint_property_name_charges_its_steps_once`**
- **`adversary2_a_refused_step_charge_comes_before_the_conversion`:** `Err(Stopped(StepBudget))`, high 1,348 below scratch 110,040, held 0.
- **`adversary2_host_compile_times`:** prints only.

Red outputs, captured under the mutants: quoted in findings 1-3.

## The order's items

1. **My taken-over cases.** None was weakened beyond the two cuts and two rows the report names. The literal-forms test was regrouped into one script, with the same rows and assertions.
   - Lexer mutant (drop `&& integer` at `lexer.rs:575`): `literal_forms_parse_or_are_syntax_errors` fails (`0.n: Terminated(EngineFault)`). So do syntax `sources::early_error_sources_fail_with_their_message` and `sources::message_kind_tells_refusals_from_early_errors`.
   - Holding 0 bytes at `ops/bigint.rs:77`: `the_temporary_of_a_negation_is_charged` fails (`left: Normal("1") right: Terminated(MemoryBudget)`).
2. **Pass-1 findings:**
   - F1: closed by ruling 2. `no_script_with_a_bigint_reaches_an_engine_fault` holds the 6 places and `PENDING`.
   - F2: closed for `eval`, `Function`, indirect eval, module-body eval and promise jobs. Host compiles stay unbounded in time (finding 5).
   - F3, F4, F5: closed. The cases are taken over and their mutants fail.
   - F6: closed by ruling 5 (second table).
   - F7: closed by ruling 6. `a_literal_in_eval_code_is_not_limited_by_bigint_bits` passes.
3. **Step channel.**
   - Double charges: only finding 6. Missing charges: only the in-entry host compiles of finding 5.
   - Step-count tests did not move, all passed: `budgets::host_177_host_steps_end_in_step_budget`, `host_6_…`, `host_7_…`, `host_8_…`, `host_9_…`, `frontend_ledger::eval_charges_a_step_per_code_unit_before_its_parse`, all 12 `eval::` and all 36 `dynamic_function::` tests.
   - Regexp arm (`syntax/src/regexp.rs:34`): it is unreachable, because the pattern parse never calls `steps`. If it did arrive, the meter is already halted, and `early.rs:1210-1222` keeps the meter's stop, so it would end as StepBudget.
4. **Host compile:** finding 5. The BigInt literal is the only measured path that grows faster than its source. I did not time regexp patterns.
5. **Item-5 sources.**
   - These answer right: tagged template, `switch`, `1n in {1:0}`, `instanceof` (TypeError), computed class member `[1n]`, `[10,20][1n]`, `Symbol(5n).description`, `o.f?.()`, `void`, throw/catch, generator return and yield, `for-of`, `'' + 1n`, `${1n}`, await, `Promise.resolve`, an async return.
   - `typeof 1n.x`, `delete 1n.x` and `1n.f?.()` reach ToObject (`ops/conversion.rs:334`), already in the table under its owner.
6. **Mutants**, run as separable batches: engine 5 failed out of 139, compiler 2 out of 19, syntax 2 out of 133.
   - Steps after the conversion: finding 1.
   - Property-name steps dropped: finding 2.
   - Interrupt not read by `entry_ledger`: finding 4.
   - `Function` not using `entry_ledger`: finding 3.
   - `PENDING` emptied: the fault test goes red ("44 sources do not end as their owner's place…").
   - A source moved to the wrong owner: no test notices if the new owner is also in `PENDING`. A move to the comparison owner turns the test red. No finding.
7. **Acceptance on the head, with my cases.**

   | Command | Result |
   |---|---|
   | Engine filter (the order's 4 modules plus `eval|budgets|frontend_ledger`), default mode | 139 tests run: 139 passed |
   | Same, `--features collect-every-safe-point` | 139 tests run: 139 passed |
   | Module case alone | 1 test run: 1 passed |
   | `cargo nextest run --locked -p swell-compiler --lib` | 19 tests run: 19 passed |
   | `cargo nextest run --locked -p swell-syntax --test main` | 133 tests run: 133 passed |
   | `cargo fmt --all -- --check` | exit 1. All 10 diffs are inside my added hunks (lib.rs from 2359, bigint_values.rs from 1293); the head's own lines are clean |
   | `grep -c adversary` | head 0 and 0; now 12 and 3 |
   | `git diff --name-only 5f09f906..489781ef -- crates` | 35 paths |
   | `unsafe` | none added |
   | Cargo.toml and Cargo.lock | unchanged |
   | `bigint_values::` over 1 s, default mode | none (max `a_second_round_of_keys_reuses_the_key_table_room` 0.874 s) |
   | `bigint_values::` over 1 s, collect mode | `literal_forms_parse_or_are_syntax_errors` 1.418 s, `the_temporary_of_a_negation_is_charged` 1.029 s |
   | My cases | all ≤ 0.287 s |

## Not attacked

- Regexp-pattern parse time.
- Class fields with BigInt names.
- The collect mode for the module case.
- A threaded interrupt race (finding 4).
- A full test262 run.

## Written outside the worktree

`<scratch>/wave3/bigvalues/adversary-2` holds:
- the saved head copies (`orig/`);
- comparison copies;
- `wait-for.sh`;
- the logs `p2-run1` to `p2-run10`, plus `p2-fmt.log`.

```findings
- file: crates/compiler/src/lib.rs
  line: 960
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Moving the literal's step charge after the conversion passes every unit test and only adversary2_a_refused_step_charge_comes_before_the_conversion catches it.
- file: crates/compiler/src/resolve.rs
  line: 3103
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Dropping the step charge of a BigInt property name's decimal text passes every unit test and only adversary2_a_bigint_property_name_charges_its_steps_once catches it.
- file: crates/swell/src/dynamic_code.rs
  line: 1005
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Compiling Function code with ledger() instead of entry_ledger() passes all unit tests and only the adversary2 Function and promise-job cases catch it.
- file: crates/swell/src/script.rs
  line: 283
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: Removing the interrupt read in entry_ledger survives every test because within one thread the interrupt is always read earlier, so only a cross-thread race reaches it.
- file: crates/swell/src/script.rs
  line: 390
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A host compile of a 1,000,000-digit BigInt literal takes 230.6 ms in release against 9.1 ms for a Number and 5.4 ms for a String, growing about n^1.55 with no step charge and no interrupt poll during the conversion, also for Cx::parse_script inside an entry.
- file: crates/compiler/src/resolve.rs
  line: 3103
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A method named by a BigInt literal is converted to decimal and charged twice (151,960 steps for a 200-limb name) because property_key runs once for naming and once for emit.
```
