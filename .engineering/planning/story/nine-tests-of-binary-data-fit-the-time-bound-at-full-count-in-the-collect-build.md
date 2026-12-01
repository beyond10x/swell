---
format: aep.planning-md/3
id: story:nine-tests-of-binary-data-fit-the-time-bound-at-full-count-in-the-collect-build
kind: story
status: active
title: Nine tests of binary data fit the time bound at full count in the collect build
summary: 'The lane slow is red on the head of the pull request of wave big-4: two tests of slice 13 are killed at 60 s at full count with a collection at every safe point, seven more run 17 to 46 s. Each gets a count for that build at which it takes at most 2.5 CPU seconds alone.'
revision: 4
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T02:24:33Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-12-01T02:24:34Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The lane `slow` is red on the head of the pull request of wave big-4 (`a9ccf58a`, run
46558548797 of 2026-12-01, a runner of 4 cores, AMD EPYC 7763): its part `slow-tests` ends
with `slow-tests collect-every-safe-point opt-level 1: 1 test binaries: 1452 passed, 2
failed, 1539 ignored`. Two tests of slice 13 are killed at 60 s, and seven more of the same
two files run 17 to 46 s there. The lane runs them with `SWELL_FULL_COUNTS=1` and a
collection at every safe point, at opt-level 1. Wall seconds of that run:

| test | seconds |
|---|---|
| `typed_array_slice_subarray::slice_and_subarray_reach_no_engine_fault_in_generated_scenarios` | killed at 60 |
| `uint8_array_base64::the_base64_decoders_match_a_model_of_the_clause_on_random_strings` | killed at 60 |
| `typed_array_slice_subarray::slice_of_one_type_over_one_buffer_equals_the_byte_loop` | 45.78 |
| `typed_array_slice_subarray::slice_of_two_types_over_one_buffer_equals_the_element_loop` | 45.20 |
| `uint8_array_base64::the_encoders_match_a_model_and_round_trip_through_the_decoders` | 27.34 |
| `uint8_array_base64::the_hex_decoders_match_a_model_of_the_clause` | 25.35 |
| `uint8_array_base64::the_base64_decoders_match_a_model_on_strings_of_each_length_to_512` | 21.75 |
| `uint8_array_base64::the_final_sextet_of_a_base64_text_matches_a_model_in_the_three_modes` | 21.38 |
| `uint8_array_base64::error_paths_give_the_charge_back` | 17.03 |

The rule of `AGENTS.md`: a test stays under 2.5 CPU seconds alone at its full count in
either mode, and a test whose count in collect mode is made smaller keeps the earlier
count under `SWELL_FULL_COUNTS=1` only when that count takes at most 2.5 s alone there.
Both files give the collect build a smaller count only without `SWELL_FULL_COUNTS=1`
(`full_counts()` in `crates/swell/tests/typed_array_slice_subarray.rs`, the count function
of `crates/swell/tests/uint8_array_base64.rs`), so the lane runs the default mode's full
count with a collection at every safe point. The release join of the wave did not run the
lane's part `slow-tests` before the pull request was pushed. A release waits for a green lane
`slow` on its commit, so this story is taken before the release.

## Change

- Each test of the two files that takes more than 2.5 CPU seconds alone in the lane's
  collect build (`SWELL_FULL_COUNTS=1`, feature `collect-every-safe-point`, opt-level 1)
  gets a count for that build at which it takes at most 2.5 CPU seconds alone, or is split
  into tests that do. The default mode keeps its full count. Every test of the two files
  is measured, not only the nine of the table.
- Each smaller count is shown red in the collect build with the defect the test exists for
  planted in a copy.
- The other test files that slice 13 added (`crates/swell/tests/typed_array_*.rs`,
  `array_buffer_*.rs`, `builtins_data_view.rs`, `uint8_array_*.rs`) are read from the log
  of one run of `slot --timeout 30m task slow-tests` on the head: a test over 2.5 s of
  wall time there is measured alone and treated the same way.
- `AGENTS.md` gains the rule that the coordinator runs `slot --timeout 30m task slow` on
  the head of a wave branch before the pull request is pushed (the coordinator's edit).

## Acceptance

- Each test of the table, alone on one thread in the lane's collect build with
  `SWELL_FULL_COUNTS=1`, takes at most 2.5 CPU seconds (user plus system), the figures in
  the report.
- For each changed count: the planted defect and the red line of the test at that count.
- `slot --timeout 30m task slow-tests` exits 0 on the unit's head, and no test of its log
  runs longer than 10 s of wall time on the build node.
- The gate's counts do not move: `task check` passes with the same number of tests, or the
  report names each test a split added.

## As delivered

Delivered on 2026-12-01 by the unit `slowfit` (`impl/slowfit`: `06d9e34f` and `4a86a377`,
on the base `8ebf59f6`), read by the coordinator.

- Ten tests take a count of their own, `full_collect`, in the build with a collection at
  every safe point and `SWELL_FULL_COUNTS=1`: the nine of the table and
  `typed_array_from_of::nesting_past_the_reentry_limit_is_a_range_error_not_a_fault`.
  Alone in that build they take 1.25 to 2.11 CPU seconds; before, 7.65 to 40.58.
- The default mode keeps every full count. The gate's counts and the count of the collect
  rule (719) do not move; no test is split.
- Each count is shown red in that build with a defect planted in the engine and taken
  back; the ten red lines are in `review-result:slowfit-coordinator-read`.
- `slot --timeout 30m task slow-tests` exits 0 on the unit's tests; its longest of the
  ten runs 2.63 s of wall time there. The acceptance line "no test of its log runs longer
  than 10 s" holds: the longest test of the log runs 5.77 s.
- The collect build at full count no longer runs the base64 lengths 127 to 512, 51 of
  the 64 final sextets and the mixes of types beyond the first 27 cases; the default mode
  at full count runs all of them.
- The second commit pins the shared gates' workflow at the revision that scans in
  batches, on the order of the session that decides for the operator.
- No adversary pass was run.
