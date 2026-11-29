---
format: aep.planning-md/3
id: review-result:adversary-bigarith-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigarith: green, 16 cases, none failing, 6 findings, 4 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-arithmetic-and-bitwise-operators
revision: 1
---
Adversary pass 1 on the unit bigarith of wave big-3, on impl/bigarith at 777b3993 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: bigarith
verdict: green
cases: executed 56→72, red 0
origin: introduced 6, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigarith/adversary-1/ (job scripts, logs, saved copies of the source files)
needs-coordinator: yes
```

**Result:** I found no defect in what the unit computes. All 72 cases pass in both collection modes on head `777b3993` plus my 16 uncommitted `adversary_*` cases. Four planted mutants pass every test the unit wrote, and only my cases catch them. One design question needs you: a single BigInt operation can't be interrupted while it runs.

**Findings**
1. **Memory charge of `~` untested** (`ops/bigint.rs:352`). With the scratch and result limbs removed from its charge, every unit test stays green. `adversary_the_temporary_of_not_is_charged` goes red. Reached by any `~` on a BigInt. Introduced.
2. **Limit check of `~` before computing untested** (`ops/bigint.rs:351`). With the check removed, the unit's tests stay green. `adversary_a_long_result_over_the_limit_is_refused_before_any_charge` goes red: `~a` runs past 100 steps instead of throwing at once. Introduced.
3. **Bound of `-` untested** (`ops/bigint.rs:98`). With `sub_bits` replaced by `add_bits(x, y, same_sign)`, the unit's tests stay green. Three of my cases go red: `adversary_host_24_*`, `adversary_each_growing_operator_at_bigint_bits_64` and `adversary_a_long_result_*` (for example `3n - 2n` at `bigint_bits` 1, and `1n - 1n` at 0). Introduced.
4. **Temporary never given back untested** (`ops/bigint.rs:341`). With `drop(charge)` replaced by `core::mem::forget(charge)`, all 38 of the unit's tests in the run stay green. Only `adversary_a_loop_of_operations_leaves_no_charge` goes red. Introduced.
5. **One operation cannot be interrupted while it runs** (`ops/bigint.rs:320`). The interrupt is read once, when the steps are charged, then the whole operation runs. Measured in one pool job at `bigint_bits` 2^20, opt-level 0, node load about 27:
   - a 2^20-bit value divided by a 2^19-bit value: 134,266,891 steps, 1,982 ms
   - the remainder of the same pair: 1,699 ms
   - a product of two 2^19-bit values: 338 ms
   - a power with a 2^20-bit result: 343 ms

   The work of `/` and `%` grows with the square of the length. With `bigint_bits` at `u64::MAX`, only `memory_bytes` bounds it. `host-interface.md` (lines 1376 to 1395) limits a parse's interrupt delay to a fixed amount of work for exactly this reason; nothing limits it here. Introduced. This is the item that needs you.
6. **The limit of `**` is only found after computing** (`ops/bigint.rs:340`). The lower bound `(b−1)·e+1` can sit `e` bits below the result. `3n ** 1048575n` at `bigint_bits` 2^20 charges 37,943,313 steps and runs 966 ms before its RangeError. Every other operator overshoots by at most one bit. This is within the design (the exact length is compared after) and stays bounded by the step charge made beforehand. Introduced.

**Cases added** (uncommitted; `git status --short` shows only these two files; the source files are byte-equal to my saved copies):
- `crates/swell/tests/bigint_arithmetic.rs`:
  - `adversary_add_sub_mul_div_rem_at_the_edges_of_a_limb_and_of_the_sign`
  - `adversary_powers_shifts_and_bitwise_at_the_edges`
  - `adversary_identities_hold_for_every_pair_of_edge_values`
  - `adversary_mixing_converts_both_operands_before_the_type_error`
  - `adversary_increment_and_decrement_on_references`
  - `adversary_each_growing_operator_at_bigint_bits_64`
  - `adversary_a_long_result_over_the_limit_is_refused_before_any_charge`
  - `adversary_bound_arithmetic_at_the_largest_limits`
  - `adversary_each_operator_is_charged_its_own_cost`
  - `adversary_the_temporary_of_not_is_charged`
  - `adversary_operands_held_only_by_the_operation_survive_a_collection`
  - `adversary_a_loop_of_operations_leaves_no_charge`
  - `adversary_numbers_through_bit_not_and_increment`
  - `adversary_the_shared_sources_of_this_story_answer_the_specification`
- `crates/swell/tests/limits_scripts.rs`:
  - `adversary_host_24_every_operator_answers_only_zero`
  - `adversary_host_23_through_the_compound_assignment`

**Commands and result lines** (logs in the work directory)
- Story filter, final tree (`final2.log`):
  - default mode: `72 tests run: 72 passed`
  - collect mode: `72 tests run: 72 passed`
- `cargo nextest run --locked -p swell --lib` (`accept.log`):
  - default mode: `307 passed`
  - collect mode: `303 passed`
- `cargo fmt --all -- --check`: exit 0.
- `slot task site-data-check`: "website/data/status.json equals its regeneration".
- `git diff --name-only 74a3eab6..HEAD`: the 9 files the unit names. No added `unsafe`, no `Cargo.toml` or `Cargo.lock` change.
- CPU seconds, three readings, collect mode, lowest first:
  - `mixing_a_bigint_and_a_number_throws_a_type_error`: 0.792, 0.928, 1.068
  - `add_sub_mul_agree_with_numbers_for_small_values`: 0.725, 0.912, 0.951
  - Both are under the 1.5 s line, so no finding.
- My own cases, lowest readings: the highest is 1.378 s in collect mode (identities) and 0.454 s in default mode (the loop, after I cut it from 10,000 to 2,000 iterations because it read 2.214 s and 4.629 s).
- Mutants, each planted alone and put back (`mutants.log`, `final2.log`). The unit's own tests catch:
  - the remainder taking the divisor's sign
  - division rounding toward minus infinity
  - `>>` of a negative value rounding toward zero
  - a left shift by a negative count not shifting right
  - `&` on magnitudes
  - `~x` computed as `-x`
  - `x--` adding
  - a negative exponent answering 0n
  - the charge made after computing (caught by the allocator test; the run took 42.6 s)
  - the record made without the limit
  - the mixing TypeError thrown before the right operand is converted
  - the binary limit check removed

  Caught only by my cases: findings 1 to 4.
- Edge arithmetic: every value at a limb and sign edge, for every operator and compound assignment, matches hand-computed literals. The specification's division, remainder, shift and two's-complement rules hold over all 17×17 edge pairs.

**Not attacked, or settled by reading**
- Not planted: the postfix mutant (answering the new value). That code is in the compiler, outside the unit's change.
- Not run, as the brief says: the stack lane and test262. By reading, the arms of `dispatch.rs:526-530` call `bit_not` and `increment`.
- No gate test asserts a step count of `++` or `~`. The only exact count, `dispatch.rs:2117`, is unrelated.
- By reading, not run: with `bigint_bits` 2^30 and the test step budget, `2n ** (2n ** 24n)` stops at the step budget before the memory budget, because steps are charged before memory. With the test `bigint_bits` of 2^20, the RangeError comes first.
- The other owners' shared sources: Number arms are unchanged in the diff, so their outcomes can't move.
- Interrupting from another thread in the middle of an operation was not tried; I measured only how long one operation runs.
- Outside this unit, not a finding:
  - A flat sum of 1,000 terms fails parsing at `parser_nesting` 1,000.
  - The BigInt arena grows once in a loop's second run (by 1 to 4 MiB at 10,000 iterations), then holds steady from the second run to the fifth. Arena capacity stays charged by design, so it isn't a leak.

```findings
- file: crates/swell/src/ops/bigint.rs
  line: 352
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With the scratch and result limbs removed from the charge of ~ no test of the unit fails, and adversary_the_temporary_of_not_is_charged now fails on it.
- file: crates/swell/src/ops/bigint.rs
  line: 351
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With the bigint_bits check of ~ before computing removed no test of the unit fails, and adversary_a_long_result_over_the_limit_is_refused_before_any_charge now fails on it.
- file: crates/swell/src/ops/bigint.rs
  line: 98
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With the lower bound of subtraction taken as add_bits with the same sign flag no test of the unit fails, and three adversary cases now fail on it.
- file: crates/swell/src/ops/bigint.rs
  line: 341
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With the temporary charge of an operation never given back no test of the unit fails, and adversary_a_loop_of_operations_leaves_no_charge now fails on it.
- file: crates/swell/src/ops/bigint.rs
  line: 320
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: One BigInt operation reads the interrupt only once before it computes, and a division at bigint_bits 2^20 ran 1,982 ms and 134,266,891 steps unpolled at opt-level 0, with no bound like the 4,096-unit poll the design gives a parse.
- file: crates/swell/src/ops/bigint.rs
  line: 340
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: For ** the limit is found only after computing when the lower bound is below the result, so 3n ** 1048575n at bigint_bits 2^20 charges 37,943,313 steps and runs 966 ms before its RangeError, within the design and the step charge made before.
```
