---
format: aep.planning-md/3
id: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
kind: story
status: active
title: The tests that read the realm's room hold at every size of the realm
summary: 'The lane slow is red on the wave branch: 4 of the 8 runs of test-realm-sizes, 8 failures, and more with each unit that adds to the realm; the tests hold budgets fitted to one size of the realm. One unit makes them read the realm''s share from their own agent.'
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T05:20:51Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-30T05:20:51Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The lane `slow` runs `test-realm-sizes`: the tests of `swell::main` that read the realm's
room (`taskfiles/realm-room-tests.awk`), each with `k` properties more on the global object
(k = 11, 17, 38, 200), in the default mode and with a collection at every safe point. A
release waits for a green lane `slow` on its commit.

Read on 2026-11-30 in wave big-4, on the wave branch at `6b4c1cbd` (by the unit of
`story:async-disposable-stack`, on its base and on its head):

- On the wave branch, 4 runs of the 8 are red, 8 failures:
  - k 17, collect: `builtins_map_upsert::group_by_over_an_endless_iterable_ends_at_the_memory_budget`.
  - k 38, default: `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`,
    `builtins_string::an_html_method_of_a_long_string_throws_the_limit_error_and_not_a_fault`,
    `builtins_weak_ref_checkpoints::a_memory_budget_termination_leaves_the_kept_list`,
    `builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter`.
  - k 38, collect: the same two tests of `builtins_weak_ref_checkpoints`.
  - k 200, default: `tail_calls::a_spread_tail_recursion_credits_its_argument_list`.
- With one constructor and seven places more in the realm (the head of that unit), 7 runs
  are red, 19 failures, in 15 tests: the ones above and tests of `array_buffer_limits`
  (4), `builtins_object_integrity`, `builtins_string_transform`, `date_zone`,
  `builtins_bigint_json_and_number`, `builtins_weak_collections` and a second test of
  `tail_calls`.

Each of these tests sets a memory budget or a step budget as a constant fitted to one size
of the realm, or sweeps a range of budgets whose ends are such constants. Every unit of the
wave that adds a constructor or a function to the realm moves the boundary, so the list
grows with each merge. The units of the wave do not edit these tests on their own branches
(the same boundary moved on ten branches does not merge); they name them in their reports.

The wave made the lane red: it was green on the commit the wave started from.

## Change

Planned on 2026-11-30, when the wave branch at `b3a51e71` (428 places in the realm) turned
three of these tests red in the default mode of the gate, with no padding:

- `ops::disposal::tests::cases::memory_budget_sweep` (a unit test of the library): `finished
  [34, 0], terminated [23, 57]`.
- `builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter`: `161 steps: the
  counter returns`, 548,085 against 433,397.
- `private_methods::memory_budget_at_every_8_bytes_across_two_levels`: killed at 60 s.

So the unit is cut now and not after the last unit that adds to the realm; the lane is run
again after that merge, before the closes of the slices.

The cause is fixed, not the numbers: a budget is measured relative to a reading of the test's
own realm, so that adding a global moves no test's bar.

- A test that needs "a budget that the realm fits and the work does not" takes the realm's
  share from a reading of an agent of its own after the realm is made and after the same setup
  the measured agent runs, in the same order (the scripts parsed and held, the run that grows
  an arena or the table of atoms once, one collection), and adds the work's share as the
  constant. `story:bigint-json-number-and-joined-cases` did this for one file; its form is the
  model.
- A sweep takes both ends that way and has a fixed count of budgets, so that a room that grows
  makes the sweep no longer; a sweep whose count grew with the realm is the reason one test
  passed 60 s.
- One helper in `crates/swell/tests/support/` gives the reading (bytes and steps) for the
  integration tests; a unit test of the library that needs it has the same helper in the
  library's test support. No test keeps a number fitted to a size of the realm.
- A test that compares bytes after a run with bytes before it reads both after the growth that
  happens once (an arena's capacity, the table of atoms), or compares live bytes after a
  collection where the design says capacity is kept.
- The tests: the three above, and every test the lane names red at k = 4, 11, 17, 38, 64, 128
  and 200 in its three modes on the unit's base. The tests of
  `crates/swell/tests/builtins_bigint_json_and_number.rs` are the other story's and are not
  touched.
- No engine code changes. A test that is red because the engine charges something that grows
  with the realm where the design says it does not is named with its numbers and left for a
  story of its own.
- `taskfiles/realm-room-tests.awk` reads the helper as a reading of the room: a test that
  takes its budget through the helper stays in the lane's list. The unit shows the count of
  `room` lines before and after.

## Acceptance

- Every test of `swell` (the integration-test binary and the library's unit tests) passes in
  the default mode on the unit's head, the three tests of the Change among them, and none
  runs over 60 s.
- `task test-realm-sizes` exits 0 on the unit's head: `realm-sizes: 0 run(s) red` at the seven
  sizes (k = 4, 11, 17, 38, 64, 128, 200), in the default mode at opt-level 1 and 0 and with a
  collection at every safe point.
- The same lane with one more size above the largest (k = 400), run once by the unit and not
  added to the lane: none red, or each red test named with the reason it reads no room.
- No changed test keeps a memory budget or a step budget that is a literal fitted to a size of
  the realm. Each changed test still fails under the mutant it was written for: the unit names
  the mutant of each, planted once and put back.
- Each changed test stays under 1.5 CPU seconds alone in the default mode and under 2 s with a
  collection at every safe point; a sweep names its count of budgets.
- The count of `room` lines of `taskfiles/realm-room-tests.awk` does not fall.
- No file outside `crates/swell/tests/`, the test modules of `crates/swell/src/` and
  `taskfiles/realm-room-tests.awk` changes.

## As delivered

Delivered on 2026-11-30 by the unit `realmroom` (`impl/realmroom`: five commits from
`709fde38` to `272bf61d` on the start `27a57fb7`, the correction `13b00096` and `90d7c2c5`,
the head `4e6974e6`, with the wave branch taken at `fbf7f3e7`), read by one adversary pass
and by the coordinator.

- Two helpers. `support::host::realm_room(prepare)` (integration tests,
  `crates/swell/tests/support/host.rs`) makes a probe agent with a realm of the same size,
  runs `prepare` and answers `Room { bytes, live, steps }`. `test_host::room_of(agent, run)`
  (library tests, `crates/swell/src/host/hooks.rs`, `cfg(test)`) answers the peak of a run
  above the reading before it.
- The rule the tests follow now:
  - a test whose budget, heap reading or sweep depends on what the realm holds takes its
    base from a probe that ran the same setup and parsed every script the agent parses
    later, or reads `live_bytes()` where the arenas keep their capacity;
  - a test that reads `live_bytes()` also checks that the runs reuse their slots
    (`support::host::assert_the_runs_reuse_their_slots`: six runs, `heap_bytes()` after
    run 3 equals after run 6);
  - a probe never runs the work whose leak the test catches: it takes only the free room
    that work grew (`heap_bytes()` less `live_bytes()`).
- 29 tests in 14 test files and one library test (`ops/disposal.rs`) follow it. They are
  green at k = 0, 1, 2, 3, 5, 7, 8, 11, 17, 23, 38, 50, 90, 100, 150, 200, 256, 300, 400
  and 512 in the default mode and with a collection at every safe point. The lane's own
  list of sizes is unchanged.
- Two files of the engine change, both in test code: the helper in `host/hooks.rs` and
  the library test of `ops/disposal.rs`.
- Beside `builtins_bigint_json_and_number.rs`, which the story names as the other story's,
  that story's unit also changed `private_methods.rs` and the `STEPS` table of
  `list_steps.rs`; this unit kept those two as the wave had them.
- One limit: no reader of an arena's capacity is open to an integration test, so
  `tail_calls::a_spread_tail_recursion_credits_its_argument_list` does not fail for an
  arena that grows to three times its size where twice is enough.
- Left red, as the story says, at k = 200 in both modes:
  `host_objects::host_187_a_realm_of_300_host_functions_and_40_host_objects` (the rise of
  `heap_bytes()` 534,941 against the ceiling 506,112; the rise of `live_bytes()` 311,670
  at k = 128, 200 and 400). Its story is
  `story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm`.
- The collect rule keeps 652 tests (651 before): the slot-reuse test of the private-name
  evals.

Round 2, delivered on 2026-11-30 (`impl/realmroom`: the head `72dc23c0`, merged as
`5b2d8a69`; the correction `6640cbbb`, the head `5f115b5d` with the wave branch taken at
`c344e704`), read by a second adversary pass and by the coordinator.

- The cause: with every unit of slice 13 the realm holds 519 places, and five tests were
  red at a size of the lane `test-realm-sizes`.
- 21 tests in 17 files under `crates/swell/tests/` changed; no engine source. The lane
  reads `realm-sizes: 0 run(s) red` at its sizes (4, 11, 17, 38, 64, 128, 200), and the
  tests are green at k = 1 to 40, 100, 200, 300, 400, 512 and 1,024.
- After the second pass: the two tests that read `live_bytes()` of the await using scopes
  and of `filter` and `map` also check that six runs of a new agent reuse their slots; no
  test runs the measured work before its reading (the band test of base64 takes its room
  from free slots the host leaves and from a probe agent; the two `filter` tests make
  their garbage with `slice`); the four sweeps of `typed_array_from_of.rs` assert that
  they reach a refusal and a completion.
- Four tests claim "nothing stays charged" and not the reuse of slots; their doc comments
  say so (`builtins_weak_ref_checkpoints`, `using_scope_exits`, `builtins_map_and_set`,
  `builtins_function`).
- Not proven: the two reuse checks under the mutant at the other sizes of the lane.
- Three older tests that miss a planted fault are a backlog draft:
  `story:three-budget-tests-miss-a-balanced-charge-a-double-charge-and-a-small-overshoot`.
