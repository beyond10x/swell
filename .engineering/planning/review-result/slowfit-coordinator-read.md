---
format: aep.planning-md/3
id: review-result:slowfit-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit slowfit: ten tests fit 2.5 CPU seconds at full count in the collect build, the shared gates pinned at the batch scanner, ready to merge'
relations:
- reviews: story:nine-tests-of-binary-data-fit-the-time-bound-at-full-count-in-the-collect-build
revision: 1
---
Coordinator's read of the unit `slowfit`
(`story:nine-tests-of-binary-data-fit-the-time-bound-at-full-count-in-the-collect-build`,
wave big-4), 2026-12-01. Verdict: ready to merge into the wave branch.

What the unit is. Two commits on `impl/slowfit`, cut at `8ebf59f6` (85 lines added, 44
removed, in three test files and one workflow file):

- `06d9e34f`: ten tests of `crates/swell/tests/typed_array_slice_subarray.rs`,
  `uint8_array_base64.rs` and `typed_array_from_of.rs` take a fourth count, `full_collect`,
  in the build with a collection at every safe point and `SWELL_FULL_COUNTS=1`. The
  default mode keeps its full counts and the gate's counts do not move. No test is split,
  no name changes, so the count of the collect rule stays 719.
- `4a86a377`: `.github/workflows/shared-gates.yml` pins the reusable workflow of the shared
  gates at `44f4a083`, which scans a candidate in batches. The pin before it, `09654b13`,
  refused the pull request of the wave as a whole (`candidate exceeds scan limit`, run
  46558544374). The session that decides for the operator ordered the pin.

The diff holds no `forget`, no `unsafe` and no `#[ignore]`; no file under `crates/*/src`
changes. The tenth test, `typed_array_from_of::nesting_past_the_reentry_limit_is_a_range_error_not_a_fault`, is not in the story's table: it took 9.91 s of wall time in the lane's
collect run and is a file slice 13 added, which the story's third item covers.

The unit's tables, as it reports them:

## CPU seconds alone
Each test ran alone with `--exact --test-threads 1`, user plus system, in the lane's collect build. That build is feature `collect-every-safe-point`, profile `collect` at opt-level 1, `SWELL_FULL_COUNTS=1`, run as a pool job. The nesting test runs in the collect-feature test profile at opt-level 0.

| test | before | after | new count in that build (default mode keeps its full count) |
|---|---|---|---|
| `typed_array_slice_subarray::slice_and_subarray_reach_no_engine_fault_in_generated_scenarios` | 40.58 | 2.11 | 5 seeds × 7 scenarios (was 150) |
| `typed_array_slice_subarray::slice_of_one_type_over_one_buffer_equals_the_byte_loop` | 19.69 | 2.00 | 27 cases (was 270) |
| `typed_array_slice_subarray::slice_of_two_types_over_one_buffer_equals_the_element_loop` | 19.75 | 1.98 | 27 cases (was 270) |
| `uint8_array_base64::the_base64_decoders_match_a_model_of_the_clause_on_random_strings` | 32.72 | 1.81 | 140 cases (was 2100) |
| `uint8_array_base64::the_hex_decoders_match_a_model_of_the_clause` | 16.33 | 1.80 | 170 cases (was 1500) |
| `uint8_array_base64::the_encoders_match_a_model_and_round_trip_through_the_decoders` | 12.04 | 1.44 | 1 array of each length 0 to 20 (was 8 per length) |
| `uint8_array_base64::the_base64_decoders_match_a_model_on_strings_of_each_length_to_512` | 9.46 | 1.25 | n = 6, lengths to 64 (was 9) |
| `uint8_array_base64::the_final_sextet_of_a_base64_text_matches_a_model_in_the_three_modes` | 9.35 | 1.86 | every fifth sextet, 13 of 64 |
| `uint8_array_base64::error_paths_give_the_charge_back` | 7.65 | 1.91 | 250 iterations (was 1000) |
| `typed_array_from_of::nesting_past_the_reentry_limit_is_a_range_error_not_a_fault` | 9.73 | 1.69 | `reentry_depth` 50, shallow nesting 20 (was 256 and 50) |

The nesting test is a slice-13 file that took 9.91 s of wall time in the lane's collect run, so I treated it the same way. Its cost grows with the square of the depth under a collection at every safe point. It now runs at depth 50 as the other collect-mode stack tests do. The default mode keeps 256.

Every other test of the two files measured 0.01 to 0.95 CPU seconds, unchanged. The largest are `a_step_budget_in_the_middle_of_a_decode_gives_the_charge_back` at 0.94 and `results_survive_option_getters_that_churn_the_heap` at 0.36.

## Planted defects and red lines
Each defect was planted in the engine source, the test run alone in the collect build with the variable, and the edit taken back with `git checkout`.

| count | planted defect | red line |
|---|---|---|
| byte loop, 27 | `copy_slice_bytes` never takes the forward copy (`&& count > (1 << 40)`) | `Float64Array>Float64Array ... tOff=16 real=...,47,246,... model=...,177,97,...` |
| element loop, 27 | `slice_copy`'s element loop ends one short (`end_index.saturating_sub(1)`) | `Int8Array>Uint8Array sOff=16 ... tOff=17 real=...5,213,70... model=...5,5,70...` |
| reach scenarios, 5×7 | `subarray` computes `end_index - start_index` unsaturated | `slice_subarray.rs:244:26: attempt to subtract with overflow` |
| final sextet, every 5th | the extra-bit check never throws (`&& chunk_length == 9`) | `14 differences, first: ... last=Some("strict") t=0: got ok:8c/... want SyntaxError/...` |
| lengths, n=6 | loose chunk of one character decodes (`chunk_length == 9`) | `4 differences ... 'A' last=Some("loose") t=0: got ok:0000/... want SyntaxError/...` |
| random base64, 140 | form feed is no white space | `3 differences ... '\u000C' ... got SyntaxError/ok:0,0/ want ok:/ok:0,0/` |
| hex, 170 | `bytes.len() <= max_length` in `run_from_hex` | `script ended Terminated(EngineFault)` |
| encoders, 1 per length | `place < take` in `toBase64` | `"ERR SyntaxError the string is not base64"` |
| error paths, 250 | `core::mem::forget(decoded.bytes)` on a failed `fromHex` | `nothing stays charged left: (753555, 516171) right: (703805, 466421)` |
| nesting, depth 50 | both re-entry bounds `+ 1_000_000` (`interp/mod.rs`, `builtin_function.rs`) | `on a stack of 921760 bytes: signal: 6 (SIGABRT)` |

Defects that did not turn the test red at the reduced count, so I replaced them:
- **Reach test:**
  - dropping the end clamp in `slice_copy` (`min(witness.length() + 1000)`),
  - the BigInt element copy reading one byte short, and
  - dropping the `keep` of the slice result.

  The 5×7 scenarios do not reach those paths. I did not measure whether the full 5×150 reaches them.
- **Nesting test:** removing only one of the two re-entry bounds also stays green, because the other still stops the recursion. The red line above removes both.

What the collect build no longer runs at full count, as the unit names it: the base64
lengths 127 to 512, 51 of the 64 final sextets, and the mixes of types beyond the first
27 cases. The default mode at full count, which the lane runs at opt-level 1, still runs
all of it. Three defects planted for the reach test stay green at 5 seeds of 7 scenarios
(the end clamp of `slice_copy`, the BigInt element copy one byte short, the dropped keep
of the slice result); the unit replaced them with one that is red and did not measure
whether the 5 seeds of 150 scenarios reach them.

The unit's checks: `slot --timeout 30m task slow-tests` exit 0 (`1383 passed` at
opt-level 1, `127 passed` at opt-level 0, `433 passed` in the collect library, `99 passed`
and `1454 passed` in the two collect parts); 64 tests of the three files pass in the
default mode and 37 of the two files in the collect mode; `cargo fmt --check` and clippy
exit 0. `gate-selftest-check` is red on the unit's head, as expected: the workflow file is
a source of the planted scripts, and the coordinator writes the digest after the merge.

No adversary pass: the unit changes counts of tests and one pinned revision, each count
is shown red with a planted defect, and no engine source changes.

Named and not changed: 16 tests of the stack part and of the collect part run 2.5 to 5.8 s
of wall time in the lane on the build node (`builtins_object::a_lookup_through_fresh_proxies_survives_collections` 5.77 s the longest); the eight `fuzz::host_3_*` parts run
3.2 to 3.7 s at opt-level 0. They are older than this unit.
