---
format: aep.planning-md/3
id: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
kind: story
status: active
title: The tests that read the realm's room hold at every size of the realm
summary: 'The lane slow is red on the wave branch: 4 of the 8 runs of test-realm-sizes, 8 failures, and more with each unit that adds to the realm; the tests hold budgets fitted to one size of the realm. One unit makes them read the realm''s share from their own agent.'
revision: 3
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

To be written when the story is planned. The direction:

- A test that needs "a budget that the realm fits and the work does not" takes the realm's
  share from a reading of its own agent after the realm is made (bytes and steps), and adds
  the work's share as the constant; a sweep takes its ends the same way.
- One helper in the tests' common module gives that reading, so that no test carries a
  number fitted to a size of the realm.
- The unit runs after the last unit of the wave that adds to the realm is merged, on the
  wave branch, and before the closes of the slices.

## Acceptance

To be written when the story is planned. At least:

- `task test-realm-sizes` exits 0 on the wave branch: 8 runs, none red.
- The same lane with one more size above the largest (k = 400), run once by the unit and
  not added to the lane: none red, or each red test named with the reason it reads no room.
- No test named in the Context keeps a memory or step budget that is a literal fitted to a
  size of the realm; each test still fails under the mutant it was written for (the unit
  names the mutant of each, planted once).
- Each changed test under 1.5 CPU seconds alone in the default mode and 2 s with a
  collection at every safe point.
- The gate's `test` and `test-collect` steps read no more CPU seconds than before the unit.
