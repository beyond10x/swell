---
format: aep.planning-md/3
id: review-result:adversary-bigarith-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit bigarith: green, 7 cases, none failing, 3 findings, 3 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-arithmetic-and-bitwise-operators
revision: 1
---
Adversary pass 2 on the unit bigarith of wave big-3, on impl/bigarith at 37048abe (correction 1), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: bigarith
verdict: green
cases: executed 74→81, red 0
origin: introduced 3, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigarith/adversary-2/ (job scripts, logs, saved copies of the source files)
needs-coordinator: no
```

**Result:** On head `37048abe` I found no wrong answer and no fault. All 81 cases pass in both modes, my 7 new `adversary2_*` cases included. Three planted mutants still pass every test the unit has; my new cases catch two of them fully and the third except in one corner, which nothing catches (finding A, P2 in the collect mode).

**Findings**
- **A. The power test's 1,024-byte bound is too loose** (`crates/swell/tests/bigint_arithmetic.rs:414`). `a_power_over_the_limit_by_its_exact_length_throws_and_gives_back_its_temporary` stays green under three mutants:
  - P1, every refused power keeps its temporary: green in the collect mode.
  - P4, the temporary is never given back: green in the collect mode.
  - P2, one refused power in a hundred keeps it: green in the default mode.

  It goes red under P1 and P4 only in the default mode, and under P3 (each refused power keeps 8 bytes) only there too. My `adversary2_a_power_over_the_limit_gives_back_its_temporary_to_the_byte` requires the two readings to be exactly equal. It goes red under P1, P3 and P4 in both modes and under P2 in the default mode. Nothing fails P2 in the collect mode: with only 20 throws a run, the one-in-a-hundred throw never falls inside the compared runs. Introduced.
- **B. The loop case misses a leak in the collect mode** (`crates/swell/tests/bigint_arithmetic.rs:1517`). With P4 planted, `a_loop_of_operations_leaves_no_charge` passes there. The leak is 3 operations × 20 rounds × 16 bytes = 960 bytes, under its 1,024 bound. The cause is my own pass-1 cut from 100 to 20 rounds. The unit took the case over as it was. Now covered by finding A's exact-equality case. Introduced.
- **C. `>>>` thrown after the limit check is not caught by the unit's tests** (`crates/swell/src/ops/bigint.rs:308`). I moved the TypeError after `bigint_check_bits` and gave `>>>` the bound of `>>`. No test of the head fails. My `adversary2_lower_bounds_of_multiply_and_shift_and_unsigned_shift_first` fails: `18446744073709551616n >>> 0n` at `bigint_bits` 64 answers a RangeError instead of the TypeError. Introduced.

**Pass-1 findings**
1. Closed. With the memory charge of `~` removed, `the_temporary_of_not_is_charged` fails.
2. Closed. With the limit check of `~` removed, `a_long_result_over_the_limit_is_refused_before_any_charge` fails.
3. Closed. With the bound of `-` taken as `+`'s, `a_long_result_*`, `each_growing_operator_at_bigint_bits_64` and `host_24_every_operator_answers_only_zero` fail (the unit's report).
4. Closed in the default mode: the power test and the loop test fail (P4 in my run). Open in the collect mode until my new case is taken over (finding B).
5. Decided by ruling 2: no change in this unit, a backlog draft. The doc sentence is in `bigint_operation`.
6. Decided by ruling 3: stays a note. The power test was added.

**Your cases as the unit took them (item 1)**
- I compared the head with my saved copy (`adversary-1/bigint_arithmetic.rs.cases`), renamed and formatted. The only differences are the renames, my own later pass-1 edits (the setup of the `~` case, 2,000 and 20 loop rounds), and the split. No assertion was weakened and no shape was dropped.
- The two halves of the split together keep every count and assertion: the expected string `47,…,43`, the chain of 1,000 and 50 rounds, and the flat sum of 500 and 100 terms.
- With the `keep` of the left BigInt removed, in the collect mode, three tests fail: `operands_held_only_by_the_operation_survive_a_collection`, `mixing_a_bigint_and_a_number_throws_a_type_error`, and my new division case. The chain half does not fail. It has no `valueOf`, and the combined case could only fail through its `valueOf` part, so the split lost nothing.

**Mutants of item 6** (each planted alone, put back, and checked equal to HEAD with `git diff --quiet`):

| mutant | what fails |
|---|---|
| `++` charged as `--` | not planted: an equivalent mutant, since `sub_cost` returns `add_cost` |
| the bound of `+` taken as the bound of `-` (the one I planted in place of the `++` mutant) | `a_long_result_over_the_limit_is_refused_before_any_charge` |
| the bound of `*` taken as `+`'s | `host_24_every_operator_answers_only_zero`, `adversary2_lower_bounds_*` |
| the bound of `<<` ignoring the count's sign | `powers_shifts_and_bitwise_at_the_edges`, two `adversary2_*` cases |
| the cost of `%` taken as the cost of `&` | `each_operator_is_charged_its_own_cost` |
| `**` with exponent 0 answering the base | `exponentiation_rules` and 4 more |
| the RangeError of division by zero thrown before the right operand's `valueOf` | `operands_held_only_*`, `adversary2_division_*`, `adversary2_compound_*` |
| the TypeError of `>>>` after the limit check | only `adversary2_lower_bounds_*` (finding C) |

**Items 4 and 5:** all pass on the head, so no defect.
- `x++` and `x--` answer the old BigInt on a local, a closure variable, a property, an element, a `super` property and a private field. Getters run once and setters get the new BigInt.
- Every compound assignment on each kind of reference behaves the same way: with a throwing right operand, the getter runs, then `valueOf`, the throw comes out and no setter runs.
- `>>>=` throws its TypeError after the right operand's `valueOf` has run.
- `||=`, `??=` and `&&=` treat 0n as falsy and not nullish.
- Counts that do not fit 64 bits answer the specification's value in under 200 steps. The RangeErrors of the limit come in 503 to 511 steps, which includes making and reading the error.
- A shift to exactly `bigint_bits` succeeds in under 20,000 steps.

**Cases added** (uncommitted, in `crates/swell/tests/bigint_arithmetic.rs`):
- `adversary2_postfix_and_prefix_on_every_kind_of_reference`
- `adversary2_compound_assignments_on_every_kind_of_reference`
- `adversary2_logical_assignments_with_a_bigint`
- `adversary2_shifts_and_powers_by_counts_that_do_not_fit`
- `adversary2_lower_bounds_of_multiply_and_shift_and_unsigned_shift_first`
- `adversary2_division_by_zero_after_the_right_operand_is_converted`
- `adversary2_a_power_over_the_limit_gives_back_its_temporary_to_the_byte`

**Commands and result lines**
- Story filter on the head plus my cases (`final.log`):
  - default mode: `81 tests run: 81 passed`
  - collect mode: `81 tests run: 81 passed`
- `cargo fmt --all -- --check`: exit 0.
- `grep -ci adversary`:
  - at `37048abe`: `0` in both files
  - in the tree now: `bigint_arithmetic.rs:7` (my 7 cases), `limits_scripts.rs:0`
- `git diff --name-only 74a3eab6..37048abe`: the same 9 files. No added `unsafe`, no `Cargo.toml` or `Cargo.lock` change. The only source change in `37048abe` is the doc sentence.
- `git status --short`: only `M crates/swell/tests/bigint_arithmetic.rs`.
- CPU seconds with a collection at every safe point, three readings in one job, load about 15:
  - `a_loop_of_operations_leaves_no_charge`: 0.906, 0.911, 0.939
  - `powers_shifts_and_bitwise_at_the_edges`: 1.027, 1.036, 1.036
  - `identities_hold_for_every_pair_of_edge_values`: 1.160, 1.169, 1.218
  - None is over 1.5 s.
- My new cases, lowest reading: at most 0.883 s in the collect mode (`adversary2_compound_*`, after I cut it there to `%` and `>>>`) and 0.317 s in the default mode.

**Not attacked**
- The stack lane, test262 and clippy, as the order says.
- Rulings 2 and 3, as decided.
- Interrupting from another thread in the middle of an operation.
- A private accessor (`#x` with a getter and a setter) under `++`; I used only private fields.

```findings
- file: crates/swell/tests/bigint_arithmetic.rs
  line: 414
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The 1,024-byte bound of the power test passes when every refused power keeps its temporary or none is given back in the collect mode, and when one in a hundred keeps it in the default mode, and adversary2_a_power_over_the_limit_gives_back_its_temporary_to_the_byte fails on each but the last in the collect mode.
- file: crates/swell/tests/bigint_arithmetic.rs
  line: 1517
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With 20 rounds in the collect mode a_loop_of_operations_leaves_no_charge passes when the temporary is never given back, 960 bytes under its bound of 1,024.
- file: crates/swell/src/ops/bigint.rs
  line: 308
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With the TypeError of >>> moved after the bigint_bits check no test of the head fails, and adversary2_lower_bounds_of_multiply_and_shift_and_unsigned_shift_first fails on it.
```
