---
format: aep.planning-md/3
id: review-result:adversary-iterlazy-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit iterlazy: no wrong answer; 11 of 14 mutants passed the unit''s four tests (the step charge of a round of each helper held by nothing, five more by test262 only); corrected'
relations:
- reviews: story:iterator-lazy-helpers
revision: 1
---
Adversary pass 1 on the unit iterlazy of wave big-4, on impl/iterlazy at 55e2eb5f (before the correction c2a9afca), 2026-11-30.
The adversary's own report follows as it was given, but for one word: its six findings of
severity `info` are written `note`, the word the store reads.

```
unit: iterlazy
verdict: no defect found in lazy.rs; test gap found and filled (11 of 14 mutants survive the unit's 4 tests, all 11 but 1 equivalent killed by my cases)
cases: executed 4→50, red 0 (0 on the delivered code; 13 of 14 mutants red)
origin: introduced
wrote-outside-worktree: yes (scratch only, listed below)
needs-coordinator: no
```

Base `3672227b..HEAD` (`55e2eb5f`). The tree has two changes:

```
 crates/swell/tests/main.rs | 2 ++
 ?? crates/swell/tests/adversary_iterlazy.rs   (new, 1,339 lines, 46 tests)
```

`lazy.rs` is byte-identical to the delivered copy (`cmp` after every mutant: "restored"). The temporary `adversary-cpu*` files are removed.

## Cases added (46, module `adversary_iterlazy`, all green on the delivered code)

- **Re-entry:** `adversary_reentry_{map,filter,take,drop,flat_map}` hit `next`, `done`, `value` and the callback.
- **Callbacks:** `adversary_callbacks_get_value_counter_and_no_this`.
- **Arguments:**
  - `adversary_arguments_{take,drop,callables,this_and_close_order}` check the junk-argument matrix against the draft's step order.
  - `adversary_filter_uses_to_boolean` checks ToBoolean.
- **Helper protocol and closing:**
  - `adversary_helper_protocol_on_the_five_kinds`.
  - `adversary_a_chain_of_helpers_closes_innermost_last`.
  - `adversary_flat_map_against_the_draft` covers 16 shapes of a bad inner iterable, a throwing inner `next`, and `return` of the inner and outer.
  - `adversary_a_mapper_error_beats_an_error_of_return`.
  - `adversary_a_failing_source_is_not_closed_*` (2 tests).
  - `adversary_take_closes_once_and_never_steps_past_its_limit`.
  - `adversary_drop_skip_loop_matches_iterator_step`.
- **Collections (GC):**
  - Values alive only in a step (2 tests).
  - Values read by a getter (2 tests).
  - An error alive only in a close.
  - Inner records and dropped sources.
- **Budgets and HOST-280:**
  - `adversary_an_endless_source_ends_in_the_step_budget_{filter_and_flat_map,drop,for_of}`.
  - Eight round-cost pins:

    | Round | Steps |
    |---|---|
    | map | 35 |
    | filter reject | 24 |
    | filter accept | 35 |
    | flatMap empty | 29 |
    | flatMap one value | 44 |
    | take | 32 |
    | drop after skips | 32 |
    | drop skip | 21 |

  - `adversary_host_280_in_the_predicate_and_the_mapper`.
  - Two `adversary_host_280_in_return_of_the_underlying_iterator_*` tests.
- **Heap:** `adversary_a_chain_made_in_a_loop_is_given_back` and six `adversary_heap_after_*` tests.
- **Deep chain:** `adversary_a_deep_chain_answers_an_error_not_a_crash`. A 5,000-deep chain answers `RangeError` at the first `next`, with no crash. It returns early in collect mode, where it costs over 10 CPU s.

I measured each round pin on the delivered code, so these are regression pins and not draft values. Each checks that the cost is linear at three sizes before comparing.

## Suite run

| Run | Result |
|---|---|
| Unit tests plus mine, default mode | `Summary [2.611s] 50 tests run: 50 passed, 2302 skipped` |
| Same, `--features collect-every-safe-point` | `Summary [11.004s] 50 tests run: 50 passed, 2274 skipped` |
| test262 part, unmutated | `test262-slice 15 195 390 0 0 195 195 0 0`, as the unit reported |

CPU of the four unit tests alone, one pool job, user+sys, each `1 ok` (bounds 1.5 s default, 2 s collect):

| Test | Default | Collect |
|---|---|---|
| `host_280_a_termination_in_a_helpers_next_runs_no_return` | 0.03 | 0.74 |
| `take_and_drop_charge_a_step_per_skipped_value` | 0.08 | 0.80 |
| `a_collection_inside_a_map_callback_keeps_the_helper_state` | 0.00 | 0.17 |
| `a_helper_keeps_its_iterators_across_collect` | 0.01 | 0.11 |

My 46 cases were measured the same way in the last run (`cpu4.log`): 100 of 100 runs `1 ok`, none over the bound. The largest collect-mode case is `adversary_helper_protocol_on_the_five_kinds` at 1.9 s. My earlier versions went over, and I split them. None of my tests runs near 60 s.

## Mutants (14, with the five `charge_steps(1)` removals counted separately)

"Unit" means the unit's 4 tests. "t262" means the test262 part run (195 cases, 390 runs).

| Mutant (line) | Unit | Killed by | t262 |
|---|---|---|---|
| counter before the call (376) | killed | `adversary_reentry_map`, `adversary_callbacks_get_value_counter_and_no_this`, plus the unit's `a_collection_inside_a_map_callback_keeps_the_helper_state` | not run |
| close outer first (603, 608) | killed | `adversary_flat_map_against_the_draft`, `adversary_host_280_in_return_of_the_underlying_iterator_validation_and_flat_map`, plus the unit's `a_helper_keeps_its_iterators_across_collect` | not run |
| charge in drop skip loop (478) | killed | `adversary_a_drop_skip_costs_21_steps`, plus the unit's `take_and_drop_charge_a_step_per_skipped_value` | not run |
| filter counter not incremented (420) | survived | `adversary_callbacks_get_value_counter_and_no_this`, `adversary_reentry_filter` | red: 1 failed (`filter/predicate-args.js`) |
| take remaining not decremented (456) | survived | `adversary_take_closes_once_and_never_steps_past_its_limit` and 5 others | red: 4 failed, 1 more |
| take does not close at 0 (445) | survived | `adversary_take_closes_once_and_never_steps_past_its_limit` and 5 others | red: 10 failed |
| limit accepts NaN (233) | survived | `adversary_arguments_take`, `adversary_arguments_drop` and 3 others | red: 6 failed |
| `close_with` drops the return error (253) | survived | `adversary_a_mapper_error_beats_an_error_of_return` and 4 others | red: 3 failed (`*/…-then-closing-iterator-also-throws.js`) |
| charge removed in map (367) | survived | `adversary_a_map_round_costs_35_steps` | green: only my pin kills it |
| charge removed in filter (404) | survived | `adversary_a_filter_round_that_{rejects,accepts}_costs_*` | green: only my pins |
| charge removed in take (449) | survived | `adversary_a_take_round_costs_32_steps` | green: only my pin |
| charge removed in drop final (494) | survived | `adversary_a_drop_round_after_the_skips_costs_32_steps` | green: only my pin |
| charge removed in flatMap (510) | survived | `adversary_a_flat_map_round_over_*_costs_*` (2 tests) | green: only my pins |
| flatMap write-back after the inner ended (522-531 deleted) | survived | none | green: equivalent mutant |

Killed only by test262, not by the unit's tests: none. Every unit-test survivor except the equivalent one is killed by my cases. Five of them (the filter counter, take remaining, take close at 0, NaN, and the close error) are also killed by test262. Killed only by my pinned round tests, and by neither the unit nor test262: the five per-round charges (map, filter, take, drop final, flatMap). The flatMap write-back is killed by nothing.

## Findings

- `lazy.rs` 367, 404, 449, 494, 510: `charge_steps(1)` of map, filter, take, drop's final step and flatMap is untested by the unit and by test262. Removing it keeps all 4 unit tests and 195 test262 cases green, so an endless map/filter source could stop ending in the step budget. My pinned round tests fix this.
- `lazy.rs` 420, 456, 445, 233, 253: the unit's tests do not pin the filter counter, take's decrement, take's close at 0, NaN rejection, or the error precedence in `close_with`. Only test262 caught them, as above. My cases now catch them too.
- `lazy.rs` 522-531: the write-back after the inner ended is an equivalent mutant, so it cannot be tested. It could be removed. This is a note and needs no change.

## What I could not break

No defect in the code was found in any group: re-entry through `next`, `done`, `value` and callbacks; the argument matrix; the helper protocol; flatMap close order; a failing source is never closed; GC survival of values, errors, inner records and dropped sources; HOST-280 in callbacks and in `return`; endless sources ending in the step budget; heap reclaim after chains in loops; a 5,000-deep chain. The step order matches the pinned draft for all five methods.

## Not attacked

- Another realm's helper. I did not use `$262.createRealm`.
- `task test-realm-sizes`.
- Whole-workspace runs. I ran only the unit's tests and mine, plus the test262 part.

## Paths written outside the worktree

Scratch only, under `<scratch>/wave4/iterlazy/adversary-1/`:

- **Scripts:** `mutant.sh`, `mutants.sh`, `all.sh`, `cpu.sh`, `t262.sh`, `t262-all.sh`.
- **Logs:** `base-default.log`, `base-collect.log`, `cpu4.log` (final CPU run), `mutant-*.log`, `t262-*.log`, `t262-*.runs.tsv`.
- **Copies:** `lazy.rs.good` and the splice files.

```findings
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 367
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'agent.charge_steps(1) in step_map can be removed with all 4 unit tests and 195 test262 cases green; killed only by adversary_a_map_round_costs_35_steps'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 404
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'agent.charge_steps(1) in step_filter survives the unit tests and test262; killed only by the two adversary_a_filter_round_* pins'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 449
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'agent.charge_steps(1) in step_take survives the unit tests and test262; killed only by adversary_a_take_round_costs_32_steps'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 494
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'agent.charge_steps(1) of the final drop step survives the unit tests and test262; killed only by adversary_a_drop_round_after_the_skips_costs_32_steps'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 510
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'agent.charge_steps(1) in step_flat_map survives the unit tests and test262; killed only by the two adversary_a_flat_map_round_* pins'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 420
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'filter counter increment survives the unit tests; killed by adversary_callbacks_get_value_counter_and_no_this and adversary_reentry_filter, and by test262 filter/predicate-args.js'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 456
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'take remaining decrement survives the unit tests; killed by 6 adversary cases and by 4 test262 files (take/exhaustion-calls-return.js and others)'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 445
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'take closing at remaining 0 survives the unit tests; killed by 6 adversary cases and by 10 test262 runs'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 233
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'NaN accepted as a limit survives the unit tests; killed by adversary_arguments_take, adversary_arguments_drop and 3 others, and by 6 test262 runs'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 253
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'close_with dropping the error of return survives the unit tests; killed by adversary_a_mapper_error_beats_an_error_of_return and 4 others, and by 3 test262 runs'
- file: crates/swell/src/builtins/iterator/lazy.rs
  line: 522
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'deleting lines 522-531 (flatMap write-back after the inner ended) changes no observable result; equivalent mutant, the code could be removed'
```
