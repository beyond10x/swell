---
format: aep.planning-md/3
id: review-result:adversary-tafill-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tafill: no wrong answer in 1,872 model cases; eight mutants passed the unit''s four tests; corrected'
relations:
- reviews: story:typed-array-fill-copywithin-reverse
revision: 1
---
Adversary pass 1 on the unit tafill of wave big-4, on impl/tafill at 70522245 (before the correction bad0fc50), 2026-11-30.
The adversary's own report follows as it was given.

unit: tafill
verdict: green
cases: executed 4→15, red 0 (all 15 pass on the head in both modes)
origin: introduced 3, pre-existing 0, undecided 0
wrote-outside-worktree: the work directory `adversary-1` beside the unit's brief (logs, mutant scripts, the sources of my cases, backups of the planted files)
needs-coordinator: no

I found no blocker and no warning. A script that ends in `EngineFault` was not found.

## Findings

1. **note, introduced, mutants (item 6).** The unit's four tests leave 8 of the 16 mutants I planted green. Only a test of mine, a library test or the part run catches them. The gate runs none of those.
   - Affected lines in `crates/swell/src/builtins/typed_array/fill_copy_reverse.rs`: 82-84 (count not clamped by the target in step 7), 86 (`count > 0`), 94-95 (the clamp by the start index), 162-166 (`fill` converting after `start` and `end`), 183-184 (offset dropped in `fill`), 212-217 (offset dropped in `reverse`).
   - The copy direction in `copy_data_block_bytes` (`crates/swell/src/object/array_buffer.rs`) is also not covered by the unit's tests. The library test `object::array_buffer::tests::copy_within_one_buffer_matches_memmove` fails that mutant.
   - `reverse` over `length / 2 + 1` pairs is red only in the part run (R 5, panics at `fill_copy_reverse.rs:211`) and in my cases.
   - Reached by: any caller of the three methods. The cases that close the gap are `adversary_bytes_against_a_model_copy_within`, `_fill`, `_reverse` and `adversary_order_and_resizing`.

2. **note, introduced, mutant not planted by the unit (item 4).** Without the keep of the array (line 55) every test stays green in both modes, and the part run passes (`passed 143 bound 143 R 0`).
   - I read the reason, I did not prove it: `this` is already held by the call's activation across the conversions. The header of `object/builtin_function.rs` says the activation holds the callee, `this` and the arguments.
   - No test can turn it red as the code stands. The keep is redundant, not wrong.
   - I covered `Reflect.apply`, a bound function and an allocating `valueOf` in `adversary_handles_across_conversions_that_allocate`. It passes with and without the keep.

3. **note, introduced, fmt (item 8).** `cargo fmt --all -- --check` exits 1. The diffs are only in my uncommitted `crates/swell/tests/adversary_fill_copy_reverse.rs` and in the order of my added `mod` line in `crates/swell/tests/main.rs`. The unit's files are clean.

Item 3: the `saturating_mul` in `copyWithin` cannot saturate. After the second `validate_typed_array` the array is in bounds, so `start_index` and `target_index` are at most `length`. `length * size` plus the offset is then at most the buffer length, which is far below `usize::MAX`. The count is clamped to `length - index` the same way. The `checked_add` and `checked_mul` calls in the fault paths therefore only guard what an in-bounds array cannot reach.

## Items checked, no finding

- **Item 1, bytes against a model:**
  - Compared for 12 element types, with `Float16Array` included, over three array shapes: with a byte offset, length-tracking and fixed.
  - Targets, starts and ends reach past both ends of the range, with overlap in both directions.
  - `reverse` runs for every length from 0 to 17. NaN payloads and `-0` keep their bytes.
  - The bytes `fill` writes are correct for NaN, `-0`, values past the range (the modulo and the clamp), and a BigInt over 64 bits.
  - 1,872 model cases run in the default mode, none red.
- **Item 2, clause order:**
  - `valueOf` logs give `vse` for `fill` and `tse` for `copyWithin`.
  - `TypeError` comes before `start` is read, for a Number into a BigInt array and the reverse.
  - An undefined `end` is not converted.
  - A detach gives `TypeError`, except `copyWithin` with a count of 0, which answers the array.
  - A shrink clamps, a grow keeps the first length, an out-of-bounds array gives `TypeError`.
  - The answer is the same object each time.
- **Item 3, faults:** no `EngineFault` for a byte offset at the end of the buffer, a tracking array at length 0 and at its largest, a buffer shrunk to exactly the offset or below it, and indices of ±2**53 and ±Infinity.
- **Item 4, handles:** the three methods work through `Reflect.apply` and a bound function with an allocating `valueOf`, in the collect mode.
- **Coordinator's item (BigInt per element):** `fill(1n)`, `copyWithin(1, 0)` and `reverse()` on a `BigInt64Array` and a `BigUint64Array` of 65,536 elements, under a memory budget of base plus 4 MiB in the default mode. No call ends in the memory budget. The heap rose by at most about 2.4 KiB per call, where one BigInt is about 9.1 KiB. The three methods hold no BigInt per element. Test: `adversary_bigint_arrays_do_not_allocate_a_bigint_an_element`.
- **Item 5, budgets:**
  - All three end in `StepBudget` and the agent stays alive.
  - A `fill` that the budget ended in the middle leaves a prefix of ones followed by zeros (first zero at 8181 of 10,000 under 8,192 steps).
  - A `reverse` cut in the middle leaves a swapped prefix and an unswapped rest (boundary at 8182).
  - The step counts match the formulas for lengths 0, 1, 2, 3, 64 and 65 with three element sizes: `fill` n, `reverse` n/2, `copyWithin` ceil(bytes/64).
- **Item 7, shape:** `length` is 2, 1 and 0, with the right `name`. The three are writable, non-enumerable and configurable. They have no `prototype`, are not constructors, and sit in the own keys after `values` and before the `toStringTag` key, as `realm_places.txt` has them.

## Mutants

The mutants are in `fill_copy_reverse.rs` except M4, which is in `array_buffer.rs`. "Unit" is a test of the unit's four. "Mine" is a test of mine, and where the unit's tests pass it is the only red.

| Mutant | Red test |
|---|---|
| M1 `reverse` over `length / 2 + 1` pairs | unit: none; mine: `model_reverse`, `edges_and_faults`, `step_formulas`, `handles_across_conversions`; the part run (R 5) catches it, and the gate does not run it |
| M2 upper index off by one | unit: `reverse_copy_within_and_fill_move_whole_elements_in_the_range_the_clauses_give`; mine: 4 |
| M3a count not clamped by the target (step 7) | unit: none; mine: `order_and_resizing` |
| M3b step f without the target clamp | unit: `a_conversion_that_allocates_and_resizes_keeps_what_fill_and_copy_within_hold` |
| M4 copy forward only (`array_buffer.rs`) | unit: none; mine: `model_copy_within`; the library test `copy_within_one_buffer_matches_memmove` also fails |
| M5a offset dropped, `copyWithin` target | unit: `reverse_copy_within_and_fill...` |
| M5b offset dropped, `copyWithin` source | unit: `reverse_copy_within_and_fill...` |
| M5c offset dropped in `fill` | unit: none; mine: `model_fill`, `edges_and_faults`, `order_and_resizing` |
| M5d offset dropped in `reverse` (low) | unit: none; mine: `model_reverse` |
| M5e offset dropped in `reverse` (high) | unit: none; mine: `model_reverse` |
| M6 `fill` converts after `start` and `end` | unit: none; mine: `order_and_resizing` |
| M7 first length used for the end of `fill` | unit: `a_conversion_that_allocates_and_resizes_keeps...`; mine: 2 |
| M8 `fill` writes the first byte only | unit: `reverse_copy_within_and_fill...`; mine: 5 |
| M9 `copyWithin` validates also at count 0 | unit: none; mine: `order_and_resizing` |
| M10 `reverse` charges two steps | unit: `the_three_methods_charge_a_step_for_each_element_pair_and_block_of_bytes`; mine: 2 |
| M11 no keep of the array | passes: nothing fails, in either mode and in the part run (finding 2) |
| M12 `copyWithin` target reads the start argument | unit: 2; mine: 5 |
| M13 `copyWithin` end default 0 | unit: 3; mine: 3 |
| M14 count not clamped by the start (step f) | unit: none; mine: `order_and_resizing` |

M3a, M5c, M5d, M5e, M6, M9 and M14 are the mutants that only my cases catch among those still in `fill_copy_reverse.rs`. I ran the part run only for M1 and M11, since a test of the unit or of mine fails for every other mutant but M11. M1 gives R 5. M11 gives `passed 143 bound 143 B 0 F 143 R 0`. I did not run the part run for M3a to M14 (the other 7 mutants where only my cases fail).

## Runs and CPU seconds

All were run alone, as user plus system seconds, default / collect.

- **Unit's four tests:** 0.74 / 0.06, 0.03 / 0.01, 0.02 / 0.10, 0.03 / 0.03. The 0.74 is `reverse_of_a_long_typed_array_ends_in_the_step_budget` in the default mode; the unit's other three run under 0.1 in both modes.
- **My tests:** `model_copy_within` 0.97 / 0.82, `model_fill` 0.52 / 1.23, `model_reverse` 0.65 / 0.94, `budget_prefix_and_usable` 1.00 / 0.03, `order_and_resizing` 0.05 / 0.40, `handles_across_conversions` 0.03 / 0.39, `fill_bytes_of_special_values` 0.03 / 0.10, `step_formulas` 0.03 / 0.10, `edges_and_faults` 0.02 / 0.05, `bigint_arrays` 0.18 / 0.02, `shape` 0.01 / 0.03. None is over 1.5 in the default mode or 2 in the collect mode. In the collect mode `model_*` and `budget_prefix_and_usable` run a smaller sample.
- **Both modes, last line:** `Summary [...] 15 tests run: 15 passed, 2755 skipped` (default). In the collect mode I ran 12 of my 15 (before `bigint_arrays` and the model split) and got `12 tests run: 12 passed, 3131 skipped`.
- **Part run on the head** (story list plus `guard-arrays`, `check.sh` exit 0): `passed 3155 bound 3155 B 3012 F 143 R 0` and `test262-errors 0`.
- **Format:** `cargo fmt --all -- --check` gives exit 1, only in my files (finding 3).

## Cases added

Only the following are in the tree, uncommitted: `crates/swell/tests/adversary_fill_copy_reverse.rs` and its `mod` line in `crates/swell/tests/main.rs`. The test names are:
- `adversary_bytes_against_a_model_copy_within`
- `adversary_bytes_against_a_model_fill`
- `adversary_bytes_against_a_model_reverse`
- `adversary_fill_bytes_of_special_values`
- `adversary_order_and_resizing`
- `adversary_edges_and_faults`
- `adversary_handles_across_conversions_that_allocate`
- `adversary_shape`
- `adversary_step_formulas`
- `adversary_budget_prefix_and_usable`
- `adversary_bigint_arrays_do_not_allocate_a_bigint_an_element`

`git status --short` prints only those two entries. The two job scripts are moved out of the tree root. The planted files `fill_copy_reverse.rs` and `array_buffer.rs` are byte for byte as before (`cmp` equal). The `main.rs` change is only my two added lines.

## Not done

- The part runs of M3a, M4, M5c, M5d, M5e, M6, M9 and M14. A test of the unit or of mine fails for each, as the pause note and the coordinator allowed.
- A model against the pinned draft's HTML. I took the steps from the pinned text of 23.2.3.6, 23.2.3.9 and 23.2.3.25.
- The whole workspace, the gate, `task test262`, and `test-realm-sizes`.
- A test that proves the keep of the array is needed. I found none that can.

```findings
- file: crates/swell/src/builtins/typed_array/fill_copy_reverse.rs
  line: 82
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The unit''s four tests stay green for the mutants of lines 82-84, 86, 94-95, 162-166, 183-184 and 212-217 and for the copy direction in array_buffer.rs; only adversary cases, a library test or the part run catch them, and the gate runs neither part run.'
- file: crates/swell/src/builtins/typed_array/fill_copy_reverse.rs
  line: 55
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'No test can turn red when the keep of the array is removed, because the call activation already holds this, so the keep is redundant but not wrong.'
- file: crates/swell/tests/adversary_fill_copy_reverse.rs
  line: 1
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'cargo fmt --all -- --check fails only on the uncommitted adversary file and its mod line in tests/main.rs; the unit''s files are clean.'
```
