---
format: aep.planning-md/3
id: review-result:adversary-tasort-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tasort: a BigInt array of 65,536 elements under 4 MiB ended in the memory budget on all four methods; seven mutants passed the unit''s five tests; corrected'
relations:
- reviews: story:typed-array-sort-and-copies
revision: 1
---
Adversary pass 1 on the unit tasort of wave big-4, on impl/tasort at a9afce6a (before the correction 87c11230), 2026-11-30.
The adversary's own report follows as it was given.

unit: sort, toReversed, toSorted and with of %TypedArray.prototype% (impl/tasort, head a9afce6a, base faebee43)
verdict: red
cases: executed 5→25, red 1
origin: introduced 1, pre-existing 0, undecided 0
wrote-outside-worktree: no (scratch directory only)
needs-coordinator: yes

`git status --short` is empty at the end, and the head is still a9afce6a.

**Findings**

1. A BigInt64Array or BigUint64Array of 65536 elements under a 4 MiB memory budget ends in `Terminated(MemoryBudget)` on `sort`, `toSorted`, `toReversed` and `with`. Origin: introduced.
   - Each write or copy loop makes one BigInt per element (`typed_sort_item_value`, `typed_sort_write_items`, `typed_with_steps`). Nothing collects inside the loop, because safe points are only at call boundaries.
   - The unit's memory test shows the intent: values are charged to the budget and credited back. It never reaches this size.
   - The case that shows it: `adversary_a_large_bigint_array_under_the_memory_budget`. It is red on the head in default mode, and in collect mode it returns early.
   - The agent stays Alive.
   - It also failed in the earlier runs at 2^20 elements under 64 MiB and at 2^18 under 16 MiB.
   - Fix: write elements from the raw `Item` without making a BigInt, or make a safe point for the loop.
2. The unit's own five tests do not catch seven of my mutants. Origin: introduced.
   - Not caught: `>` to `>=` (stability, m01), `-0` equal to `+0` (m03), NaN first (m04), signed compare of BigUint64 (m05), NaN comparator result kept (m06), `with` converting after the range check (m08), and a leak on a refused second list (p3).
   - Only my cases kill them.
3. Mutants m8 and m11 of the brief are equivalent, so I added no case for them. Origin: introduced (note).
   - Each argument is rooted before any safe point: `builtin_call` pushes the activation with the arguments first, `proxy_call` uses `with_kept_arguments`, and `ecmascript_function::call` uses `enter_code`.
4. Removing any one of five `keep` calls survives in collect mode with all 25 tests green. Origin: introduced (note).
   - The calls are `keep(x)`, `keep(y)`, `keep(value)` in the reversed copy, `keep(value)` in the write, and `keep(from)` in `with`.
   - No safe point lies between making each value and using it today. The calls are harmless, but nothing proves they are needed.

**Cases added** (file `crates/swell/tests/adversary_typed_array_sort_copies.rs`, line 1168; it is removed from the tree and copied to the scratch directory, and `main.rs` is restored to head)

All 20 names start with `adversary_`.
- Order against a model:
  - `default_order_of_every_type_equals_the_model`
  - `a_comparator_of_part_of_the_value_is_stable`
  - `every_kind_of_comparator_answer_gives_the_numeric_order`
  - `an_inconsistent_comparator_gives_a_permutation`
  - `offsets_and_lengths_around_powers_of_two`
- Comparator and `with` behaviour:
  - `a_comparator_answer_that_throws_leaves_the_array_alone`
  - `a_comparator_that_changes_the_array`
  - `with_orders_its_steps_and_reads_its_index`
  - `with_after_a_conversion_that_resizes`
- Memory, credit and rooting:
  - `an_allocating_comparator_of_each_kind_keeps_what_the_sort_holds`
  - `every_way_out_of_a_sort_credits_its_lists`
  - `a_refused_second_list_gives_the_first_back`
  - `a_large_bigint_array_under_the_memory_budget` (the red one)
- Steps, shape and receivers:
  - `the_steps_of_sort_follow_the_formula`
  - `a_step_budget_ends_each_method_and_leaves_the_agent_usable`
  - `shape_of_the_four_functions`
  - `receivers_that_are_not_valid`
- Stack:
  - `sort_reaches_the_reentry_limit_on_the_promised_stack`
  - `with_reaches_the_reentry_limit_on_the_promised_stack`
  - `to_sorted_of_bigints_reaches_the_reentry_limit_on_the_promised_stack`

Cases over 5 s, each run in default mode on the head:
- `default_order_of_every_type_equals_the_model`: 8.4 s.
- `a_refused_second_list_gives_the_first_back`: 6.7 s.
- `a_large_bigint_array_under_the_memory_budget`: 5.5 s (it fails).
- `offsets_and_lengths_around_powers_of_two`: 5.1 s.

In collect mode, `the_steps_of_sort_follow_the_formula` takes 27.8 s and `an_allocating_comparator_of_each_kind_keeps_what_the_sort_holds` takes 9.4 s. Both are under 60 s. The six heaviest cases return early in collect mode.

**Mutants** (my own, planted in `sort_copies.rs` one at a time and restored)

Mutants m01 to m10 and p1 to p3, each followed by the 25-test run; every one is killed:
- m01 `>=` instead of `>`: killed by 3 tests.
- m02 flip branch off: killed by 9.
- m03 `-0` equal to `+0`: killed by 2.
- m04 NaN first: killed by 2.
- m05 BigUint signed compare: killed by 3.
- m06 NaN result not mapped to 0: killed by 1.
- m07 write into the wrong object: killed by 9.
- m08 `with` converts after the check: killed by 3.
- m09 `with` from off by one: killed by 6.
- m10 comparator arguments swapped: killed by 8.
- p1 list of length 0: killed by 18.
- p2 insertion sort: killed by 3, plus one timeout.
- p3 leak on a refused second list: killed by 2.

The five `keep`-removal mutants s1 to s5 (finding 4) all survive in collect mode.

**Commands run** (each through the pool, one at a time)
- Default timing, my cases plus the unit's five, `--test-threads 1`: `25 tests run: 24 passed, 1 failed`, 53.1 s.
- Collect timing, the same set: `25 tests run: 25 passed`, 50.2 s.
- Unit's five alone at `SWELL_FULL_COUNTS=1`:
  - default mode: `5 passed`, 0.71 s;
  - collect mode: `5 passed`, 3.16 s, slowest test 1.59 s.
- Walk parts (`every_function_of_the_realm_given_a_symbol...` and `..._part_2`, plus `the_realm_places_file_equals_the_walk`), 3 runs per cell, wall seconds with one test thread. Each cell lists the slowest part of the run.

  | | default | collect at the gate count | collect at full counts |
  |---|---|---|---|
  | head | 0.044 / 0.031 / 0.033 | 0.855 / 0.649 / 0.634 | 1.373 / 1.107 / 1.911 |
  | base | 0.031 / 0.034 / 0.031 | 1.161 / 0.625 / 0.863 | 1.270 / 2.061 / 1.538 |

  - The bounds are 4/5 of 1.2, 1.6 and 2.0, that is 0.96, 1.28 and 1.6.
  - A part went over 1.6 once in the collect full-count cell on each side (head 1.911, base 2.061). That is noise from the pool's load, not the change.
  - Four places cost about 1 % of a part, a few milliseconds. The file test takes 0.09 to 0.10 s on both sides.
  - These are wall seconds, not CPU seconds.
- Part run (`slot --timeout 30m`, 77 s wall): `passed 3093 bound 3093`. All 6131 rows are `Passed`, and `runs.tsv` is byte-identical to the previous run.
- `cargo fmt --all -- --check`: exit 0.

**Not attacked**
- No test262 run beyond the part run.
- No SharedArrayBuffer cases: it is a ReferenceError on this base.
- `join`, `set` and `slice` of typed arrays are missing on the base, so I used `Array.from`, a helper and `Array.prototype.slice`.
- No walk timing in CPU seconds.

```findings
- file: crates/swell/src/builtins/typed_array/sort_copies.rs
  line: 414
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A BigInt64Array or BigUint64Array of 65536 elements under a 4 MiB memory budget ends in Terminated(MemoryBudget) on sort, toSorted, toReversed and with, because each element makes a BigInt in a loop with no safe point.'
- file: crates/swell/tests/typed_array_sort_copies.rs
  line: 1
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The unit tests do not catch a stability change from > to >=, -0 equal to +0, NaN first, signed order of BigUint64, a NaN comparator result kept, with converting after the range check, or a leak on a refused second list.'
- file: crates/swell/src/builtins/typed_array/sort_copies.rs
  line: 429
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing any one of five keep calls (x, y, value in the reversed copy, value in the write, from in with) survives collect-every-safe-point with all tests green, so those calls are redundant today and unproven.'
- file: crates/swell/src/builtins/typed_array/sort_copies.rs
  line: 315
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'The two surviving mutants of the brief are equivalent, since every argument is rooted before any safe point in builtin_call, proxy_call and ecmascript_function call.'
```
