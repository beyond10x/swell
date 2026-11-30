---
format: aep.planning-md/3
id: review-result:adversary-taslice-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit taslice: no wrong answer; 7 of 11 behaviour mutants passed the unit''s four tests, the forward copy of an overlapping slice made 64 reads and 64 writes a step; corrected'
relations:
- reviews: story:typed-array-slice-and-subarray
revision: 1
---
Adversary pass 1 on the unit taslice of wave big-4, on impl/taslice at da5794e5 (before the correction 840fda92), 2026-11-30.
The adversary's own report follows as it was given.

unit: taslice
verdict: green
cases: executed 4→25 (filter `slice_subarray::`: the unit's 4 plus my 21), red 0
origin: introduced 5, pre-existing 0, undecided 0
wrote-outside-worktree: the work directory `adversary-1` beside the unit's brief (logs, mutant and round scripts)
needs-coordinator: no

No blocker. No `EngineFault` was reachable from a script. Seven of the eleven mutants that change behaviour survive the unit's four tests. The forward copy costs about 30 times more CPU per step than the other branches.

## Findings

1. **warning, mutant, introduced.** The unit's four tests catch four of eleven behaviour-changing mutants: m02 (no re-clamp), m04 (target offset dropped), m08 (`end` converted when undefined) and m13 (length read after `start`). Seven survive them and fail only my cases (the part run decides whether test262 catches them; I did not run it per mutant, and the gate does not run it):
   - m01: no out-of-bounds check on the second validation.
   - m03: source byte offset dropped.
   - m06: overlap test without the buffer comparison.
   - m07: three-argument form for a length-tracking source.
   - m09: element branch for equal types.
   - m11: re-check done for count 0.
   - m12: `subarray` byte offset dropped.
   - m06 is the sharpest. With a result in another buffer at an offset inside the range read, the bytes go into the source's buffer. My case `adversary_result_in_another_buffer_at_an_offset` fails on it.
   - m09 is caught by a bound, not a floor: the unit's step test only shows the budget is hit. My `adversary_byte_branch_stays_under_a_step_per_64_bytes` fails on it.

2. **warning, boundary, introduced.** `slice_subarray.rs:252-277` (`copy_bytes_forward`) charges one step per 64 bytes but makes 64 `read_bytes` and 64 `write_bytes` calls. The timings below are wall time in the pool, one test at a time, not CPU seconds (I used no CPU timer). So a step budget bounds CPU about 30 times more loosely here than on the memmove path.

   | Branch | Time | Steps | Per step |
   |---|---|---|---|
   | Overlapping copy, 2^22 bytes | 0.675 s | 2^16 | about 9 µs |
   | Element branch, 2^18 elements | 0.341 s | 2^18 | about 1.3 µs |
   | Memmove branch, 2^22 bytes | 0.063 s | 2^16 | about 0.3 µs |

   The memmove branch includes the make and the 2^16-step copy. Copying in chunks of `min(distance, 64)` through `copy_data_block_bytes` would not overlap inside a chunk and would cost the same per step.

3. **note, mutant, introduced.** Two mutants cannot go red:
   - m10 (no keep, `slice_subarray.rs:71`) passes all 25 tests, also with `collect-every-safe-point`. After `typed_array_species_create` returns, the path has no safe point or allocation. `validate_typed_array` allocates only on its `Err` path, where the result is dropped. `charge_steps` only counts. `typed_array_element_get` and `typed_array_element_set` take Numbers, and the BigInt copy makes no BigInt. `read_bytes` and `write_bytes` touch bytes only. The keep is harmless but not provable by a test.
   - m05 (`to >= from`, line 193) is equivalent: a copy onto itself changes no byte.

4. **note, contract-drift, introduced.** The story (`.engineering/planning/story/typed-array-slice-and-subarray.md:42`) asks for one test with `2 ** 24` and a count of 1, and for `F 167` / `passed 3179`. The head has four tests with `2 ** 22`, and the part run reads `passed 3181 bound 3181 B 3012 F 169 R 0`. The two extra cases are the `HasProperty/**/inherited-property.js` pair. Both lines of the BigInt and Number cases pass in both modes.

5. **note, judgement, introduced.** The doc comment at `slice_subarray.rs:145` says `copy_element_bits` is the byte loop of the branch of equal types. It serves the branch of different types.

## Attack results

- **Item 1, faults.**
  - All twelve `Err(self.fault())` sites are unreachable:
    - Index arithmetic cannot overflow, because every index is at most the buffer length.
    - Both records exist: the source passed validation, and the species result passed `validate_typed_array`.
    - After the species result is validated, nothing in `slice_copy` runs script, so the second validation fixes the source length and the result keeps a length of at least the first count.
    - `copy_bytes_forward` stays inside both ranges.
  - Five generated runs of 150 scenarios each (seeds 1, 777777, 31337, 2024 and 99), 247 to 267 successful calls each, ended only in `TypeError` or `RangeError`. They covered:
    - resizable and fixed buffers, with shrink, grow and detach in the `start` or `end` `valueOf` and in the species constructor;
    - results that were fresh, views of the source's buffer, length-tracking, the source itself, too short, or of another element type;
    - all Number types, and BigInt64 and BigUint64.
  - Sources ending at the last byte of the buffer, for every element type and four result placements, copy right.
- **Item 2, clause order.** All pass:
  - the detached source with count 0 answers empty, and with count 1 gives `TypeError` after the constructor ran;
  - the out-of-bounds source after `valueOf` gives `TypeError`;
  - the end is clamped again, a start past the new length copies nothing, and the unwritten elements keep the constructor's fill;
  - the source as its own species gives `2,3,3,4`.
- **Item 3, model.** My case `adversary_model_same_type_over_one_buffer` ran 270 cases (seed 20261130), with overlap in some of them, and found no difference from the byte-loop model. `adversary_model_other_type_over_one_buffer` ran 269 cases (seed 4711, one skipped; pairs Int8/Uint8, Int16/Uint16, BigInt64/BigUint64, Float32/Int32, Uint16/Uint8 and others), again no difference. The raw BigInt copy matches `ToBigInt64` and `ToBigUint64` at `-1n`, `2n**63n`, `2n**64n-1n` and `0n`.
- **Item 4, subarray.**
  - The arguments the species constructor sees are right for fixed and length-tracking sources. That covers `-0`, `NaN`, the infinities and values of 2^60, and two arguments for a tracking source with `end` undefined, three when `end` is given.
  - `start` throws first, the `end` conversion is skipped for undefined, and an out-of-bounds source has length 0.
  - The array record and `srcLength` may be read before the `start` conversion; the slots (buffer, byte offset, element type, array length) never change.
  - m13 (reading the length after `start`) is caught by the unit's handles test.
- **Item 5, handles.**
  - The buffer in `subarray` stays reachable from `this` through an immutable slot.
  - In collect mode all 25 tests pass, and the unit's four take 0.096 s in total.
  - My handles case runs `slice`/`subarray` with churning species and `valueOf` under collection at every safe point and passes.
- **Item 6, budgets.** The byte, element, BigInt-element and forward branches each end in `Terminated(StepBudget)` and the agent runs the next entry. A `slice` over a 3 MiB memory budget ends in `RangeError`, with no fault.
- **Item 7, mutants.** Eleven behaviour-changing mutants and two equivalent ones (m05, m10) in `slice_subarray.rs`; the survivors are in finding 1. All were removed; `git diff` on `crates/swell/src` is empty.
- **Item 8, shape.** `length` 2 and `name` for both, no `prototype`, `new` throws `TypeError`, attributes writable and configurable but not enumerable. In the own keys, `slice` is at 8 and `subarray` at 9, as in the places file.
- **Item 9, runs and costs.**
  - The part run on the head gives `passed 3181 bound 3181 B 3012 F 169 R 0` with no `failing`, `regressed` or `missing` line and exit 0. The two `inherited-property.js` cases (the Number and the BigInt one) each pass in both strict modes.
  - `cargo fmt --all -- --check` is clean for the unit's files; I formatted only my own file.
  - Times, one test at a time (wall time, not CPU seconds): the unit's four tests take 0.02 s each in default mode and 0.096 s in total in collect mode.
  - My cases (default mode, one at a time) all stay under 1.5 s, but in collect mode the two model cases take about 30 s each and each generated-scenario case 13 s with other tests running in parallel. They are not named for the gate's collect filter. They would need fewer cases to join the gate, because I kept the 200-plus case count the brief asks for.

## Cases added

All uncommitted, all pass on the head, in `crates/swell/tests/adversary_slice_subarray.rs`. `crates/swell/tests/main.rs` has one generated line (`sh taskfiles/test-main.sh write`) that adds the module.
- `adversary_clause_order_of_slice`
- `adversary_subarray_arguments_and_order`
- `adversary_shape_of_slice_and_subarray`
- `adversary_raw_bigint_copy_at_the_edges`
- `adversary_model_same_type_over_one_buffer`
- `adversary_model_other_type_over_one_buffer`
- `adversary_generated_scenarios_reach_no_engine_fault_a` to `_e`
- `adversary_bigint_element_branch_ends_in_the_step_budget`
- `adversary_forward_copy_ends_in_the_step_budget_and_the_agent_goes_on`
- `adversary_slice_over_the_memory_budget_does_not_fault`
- `adversary_slice_and_subarray_hold_handles_collect`
- `adversary_sources_ending_at_the_last_byte_of_the_buffer`
- `adversary_result_in_another_buffer_at_an_offset`
- `adversary_byte_branch_stays_under_a_step_per_64_bytes`
- `adversary_time_overlapping_forward_copy_2_22_bytes`, `adversary_time_memmove_copy_2_22_bytes`, `adversary_time_element_copy_2_18_elements`

## Commands

- `cargo nextest run --locked -p swell --test main --no-fail-fast --test-threads 1 -E 'test(/slice_subarray::/)'` gave `25 tests run: 25 passed, 2755 skipped`, exit 0.
- The same with `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect` over the 25 tests gave `25 tests run: 25 passed, 2727 skipped`. Over the unit's four alone it gave `4 passed`.
- `sh docs/plan/slice-13/part.sh` plus `swell-test262 count`, then `sh docs/plan/slice-13/check.sh …` gave `passed 3181 bound 3181 B 3012 F 169 R 0`, exit 0.
- `cargo fmt --all -- --check` was clean on the unit's files. It was red only on my first draft, then clean after `cargo fmt --all`.
- Mutant runs, per mutant: m01, m03, m06, m07, m09, m11 and m12 failed at least one of my cases and none of the unit's tests. m02, m04, m08 and m13 failed at least one of the unit's tests. m05 and m10 gave `23 passed`/`25 passed`.

## Not attacked

- The gate's `task check-runner`, `test-realm-sizes` and `slow-tests`, and the part run per mutant.
- SharedArrayBuffer-backed arrays (slice 14).
- Typed array methods owned by other units (`fill`, `set` and the like).
- The build-node load itself: timings are wall time on a busy pool.

The tree holds only my cases: `git status --short` shows `crates/swell/tests/main.rs` (modified, one line) and `crates/swell/tests/adversary_slice_subarray.rs` (new); the implementation files are unchanged.

```findings
- file: crates/swell/tests/typed_array_slice_subarray.rs
  line: 1
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Seven of eleven behaviour-changing mutants (no out-of-bounds check on the second validation, source offset dropped, overlap test without the buffer comparison, three-argument form for a tracking source, element branch for equal types, count-0 re-check, subarray offset dropped) pass the unit''s four tests and fail only adversary cases.'
- file: crates/swell/src/builtins/typed_array/slice_subarray.rs
  line: 252
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'copy_bytes_forward charges one step per 64 bytes but makes 64 byte reads and writes: about 9 microseconds a step against about 1.3 for the element branch and about 0.3 for the memmove branch, so the step budget bounds this branch about 30 times more loosely.'
- file: crates/swell/src/builtins/typed_array/slice_subarray.rs
  line: 71
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The keep of the result cannot be proved by a test: no safe point or allocation lies between the species call and the return, so removing it passes the unit''s collect test and all adversary cases in collect mode.'
- file: .engineering/planning/story/typed-array-slice-and-subarray.md
  line: 42
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The story asks for one test on 2 ** 24 and a part count of F 167 / passed 3179; the head has four tests on 2 ** 22 and the part run reads F 169 / passed 3181 with the two inherited-property cases.'
- file: crates/swell/src/builtins/typed_array/slice_subarray.rs
  line: 145
  category: judgement
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The doc comment of copy_element_bits calls it the byte loop of the branch of equal types, but it serves the branch of different element types.'
```
