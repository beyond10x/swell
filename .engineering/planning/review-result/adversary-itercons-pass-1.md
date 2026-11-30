---
format: aep.planning-md/3
id: review-result:adversary-itercons-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit itercons: the code matches the draft; 28 of 31 mutants passed the unit''s three tests (the step charge of each loop, the order of reads and closes, SameValueZero); corrected'
relations:
- reviews: story:iterator-consumers
revision: 1
---
Adversary pass 1 on the unit itercons of wave big-4, on impl/itercons at ee3309f5 (before the correction 56dfc36d), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: itercons (story iterator-consumers), unit's own change 22d28595..ee3309f5, branch impl/itercons, tree at ee3309f5 with my uncommitted files
verdict: NEEDS-CHANGE (the implementation matches the draft; the unit's three tests leave 28 of 31 planted defects green)
cases: executed 5→26 (default mode; 3→24 in collect mode), red 0 on the tree as delivered, red under 30 of 31 planted mutants
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, <scratch>/wave4/itercons/adversary-1 (81 files: run.sh, mutants.sh, mutants-collect.sh, part2.rs to part5.rs, logs, orig-consumers.rs, orig-iteration.rs)
needs-coordinator: no (one note: `crates/swell/tests/main.rs` has one added line for my module; regenerate it with `sh taskfiles/test-main.sh write`)
```

**1. `git --no-pager diff --stat`** (tracked files; my new file is untracked):
```
 crates/swell/tests/main.rs | 2 ++
 1 file changed, 2 insertions(+)
```
The untracked file is `crates/swell/tests/adversary_itercons.rs`. `git status --short` after every mutant shows only those two paths, so the implementation files are back to the original. No non-test path was changed.

**2. Cases added**

All 21 are in `crates/swell/tests/adversary_itercons.rs`. They are green on the delivered tree and written to be red under the mutants below. I did not run each case alone in its own red run before the suite.
- **Differential against the draft** (five tests):
  - `adversary_search_methods_match_the_draft` (`every`, `some`, `find`)
  - `adversary_for_each_matches_the_draft`
  - `adversary_reduce_matches_the_draft`
  - `adversary_includes_matches_the_draft`
  - `adversary_to_array_matches_the_draft`
  
  A reference written in script from the pinned draft runs beside each method on the same logging Proxy and getters. Both must leave the same log of reads and calls and the same answer or throw. The matrix covers:
  - **Iterators:** 0, 1 and 3 elements; a throw of `next`, `done` or `value`; a `next` that answers a primitive; a `next` that is not callable.
  - **`return` kinds:** undefined, null, normal, throws, answers a primitive, getter that throws, not callable.
  - **Callbacks:** throws, decides at index 0, 1 or 2.
  - **Arguments:** non-callable arguments; `reduce` with no initial value, with one and with `undefined`; 21 `skippedElements` values.
- **Single-property cases:**
  - `adversary_includes_compares_by_same_value_zero`
  - `adversary_a_this_that_is_not_an_object_reads_no_argument`
  - `adversary_each_method_has_the_shape_of_a_builtin`
  - `adversary_callback_arguments_and_this`
  - `adversary_to_array_makes_a_plain_array_of_the_realm`
  - `adversary_another_realm_iterator_and_generator`
  - `adversary_a_method_of_another_realm_makes_its_own_arrays_and_errors`
- **Collector and kept stack:**
  - `adversary_values_only_the_round_holds_survive_a_collection` (a forced collection from inside `next`, the callback and `return`)
  - `adversary_the_kept_stack_returns_to_its_mark`
- **Steps and budgets:**
  - `adversary_each_loop_charges_one_step_per_round`
  - `adversary_reduce_charges_a_step_for_its_first_read`
  - `adversary_the_methods_the_unit_leaves_out_end_in_the_step_budget`
  - `adversary_an_interrupt_in_next_or_the_callback_ends_the_call`
  - `adversary_recursion_through_the_callback_ends_at_the_depth_limit`
  - `adversary_growing_results_end_in_the_memory_budget_and_leave_nothing`
  - `adversary_the_memory_test_of_the_unit_does_not_need_its_last_doubling`

**3. Commands and results**

These were pool jobs of `cargo nextest run --locked -p swell --test main`. Collect mode used `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default`.
- **Default mode, my 21 cases plus the unit's three plus the two `builtins_symbol_values` cases:** `26 tests run: 26 passed`, exit 0. The slowest is 0.71 s.
- **Collect mode, my 21 and the unit's three:** `24 tests run: 24 passed`, exit 0.
  - Wall times came from nextest at `--test-threads 1` in pool jobs, not from user plus system CPU, so they bound CPU from above.
  - On the last full run the slowest were 1.35, 1.26 and 1.12 s.
  - The runs in between had cases at 2.5 to 5.3 s, which I cut down. The final run was not repeated after my last edit to the kept-stack test, which then ran alone in collect mode at 0.4 to 0.8 s.
- **Realm sizes 0, 64, 128, 200** (`SWELL_TEST_REALM_FUNCTIONS`, confirmed set on the node by a printed "200 padded functions"): the unit's `to_array_of_an_endless_iterator_ends_in_the_memory_budget` and my memory cases pass in both modes. My margin case shows the finite script fits the first room (4,096 bytes) at every size, so the test's doubling loop never runs.
- **Mutants, 31 planted and put back:** 30 killed (names below). Only m22 survives.
  - **Killed by the unit's three tests (3):** m15 (`includes` closes at the end), m17 (`2**53` accepted), m23 (`toArray` stores nothing).
  - **Killed only by my cases (27):**

  | Mutant | Killed by |
  |---|---|
  | m01 argument check after GetIteratorDirect | the `every`/`some`/`find`, `forEach` and `reduce` differential tests |
  | m02 failed check does not close | the `every`/`some`/`find`, `forEach` and `reduce` differential tests |
  | m03 `every` answers true on a falsy result | the `every`/`some`/`find` differential test, `adversary_another_realm_iterator_and_generator` |
  | m04 `some` and `find` swapped | the `every`/`some`/`find` differential test, `adversary_another_realm_iterator_and_generator`, the collector test |
  | m05 `find` answers the predicate's result | the `every`/`some`/`find` differential test, `adversary_another_realm_iterator_and_generator`, the collector test |
  | m06 counter starts at 1 | `adversary_callback_arguments_and_this`, the `every`/`some`/`find` and `forEach` differential tests |
  | m07 `reduce` counter 0 with no initial value | `adversary_callback_arguments_and_this`, the `reduce` differential test |
  | m08 `reduce` treats `undefined` as absent | `adversary_callback_arguments_and_this`, the `reduce` differential test |
  | m09 accumulator not kept | `adversary_values_only_the_round_holds_survive_a_collection` |
  | m10 `find` value not kept | `adversary_the_kept_stack_returns_to_its_mark`, in collect mode only |
  | m11 callback throw does not close | the differential tests, `adversary_another_realm_iterator_and_generator` |
  | m12 throw of `next` closes | the differential tests |
  | m13 termination closes | `adversary_an_interrupt_in_next_or_the_callback_ends_the_call` |
  | m14 `includes` with SameValue | `adversary_includes_compares_by_same_value_zero` |
  | m14b `includes` with strict equality | `adversary_includes_compares_by_same_value_zero` |
  | m16 RangeError before TypeError | the `includes` differential test (needs the `-1.5` input) |
  | m18 `toArray` through Set | `adversary_to_array_makes_a_plain_array_of_the_realm`, `adversary_each_loop_charges_one_step_per_round` |
  | m19 Array of `toArray` not kept | the collector test, `adversary_to_array_makes_a_plain_array_of_the_realm`, `adversary_growing_results_end_in_the_memory_budget_and_leave_nothing` |
  | m20 outer `release(mark)` removed | `adversary_the_kept_stack_returns_to_its_mark`, `adversary_growing_results_end_in_the_memory_budget_and_leave_nothing` |
  | m21 next method not kept | the collector test |
  | m24 `toArray` stores only 100 elements | `adversary_to_array_makes_a_plain_array_of_the_realm` (3,000 elements in default mode; 40 in collect mode, which stores 100 and cannot see it) |
  | s1 to s6 each `charge_steps(1)` removed | `adversary_each_loop_charges_one_step_per_round` (s1, s2, s4, s5, s6) and `adversary_reduce_charges_a_step_for_its_first_read` (s3) |

  - Gate tests that would catch each of these do not exist. Today test262 holds them, and the gate runs no part of it per unit.

**4. Findings**

1. **The unit's three tests kill 3 of 31 planted defects.** `crates/swell/tests/builtins_iterator_consumers.rs:41`. For m01 to m14b, m16, m18 to m21, m24 and s1 to s6, no test in the unit goes red. Nothing reaches these defects except a test262 run, and the gate runs none per unit. My file is the proposed fix: adopt the cases, or equivalent ones. Origin: introduced.
2. **A claim in the unit's report is wrong: removing `charge_steps(1)` from a loop is observable.** `crates/swell/src/builtins/iterator/consumers.rs:228`. The steps of a method over n+1 elements minus those over n, taken over an Array iterator with builtin callbacks (`Boolean`, `Object`) and minus the same difference for the Array method, is 1 for all seven methods. Removing a charge shifts that number by 1.
   - **The charges:** s1, s2, s4, s5 and s6 (lines 228, 281, 332, 370, 398). s3 (line 319, the first read of `reduce`) is a separate charge, pinned by its own case.
   - **The rule:** `rules.md` says one test per charge. Origin: introduced.
3. **The unit's memory test cannot see an element definition that stops early.** `crates/swell/tests/builtins_iterator_consumers.rs:107`. m24 (elements stored only up to index 99) leaves it green, and so does my memory case, because `index_key(index)` (`consumers.rs:406`) keeps charging memory per round. A test that reads back the length of `toArray` over 3,000 elements kills m24. m23 (nothing stored) does turn the unit's test red. Origin: introduced.
4. **`find`'s value keep is needed, but only collect mode shows it.** `consumers.rs:241`. m10 gives `Terminated(EngineFault)` in the "find" kind of my kept-stack case with a collection at every safe point, and is invisible in default mode. The kept-stack case runs in both modes, so the gate's collect step would catch it. The keep of `record.iterator` (`consumers.rs:161`, m22) is redundant, since `this` is held by the activation. It is harmless.

**5. Attacked and not broken**

- **Draft conformance:** across the differential matrix there is no difference from the draft. It covers:
  - **Close and error order:** a failed argument check closes before `next` is read, and the TypeError wins over a throw of `return` or a primitive `return`. A non-object `this` is a TypeError with no read of the arguments (14 methods × 7 primitives). A throw of `next`, `done` or `value` does not close, and the callback's throw wins over `return`'s.
  - **`return` handling:** `return` null, not callable, getter throwing and primitive-answering all behave as the draft says.
  - **`reduce`:** `undefined` as an initial value is present, an empty iterator with no initial value throws with no close, and the first value of a single-element iterator is the answer.
  - **`includes`:** SameValueZero for NaN, ±0, strings, BigInt, `undefined` and `null`; `skippedElements` for 21 values with the error kind and the close of each; no coercion runs code.
- **Callbacks and shape:** callback arguments, counters, and `this` (global in sloppy code, `undefined` in strict) are right. Name, length, attributes, no `prototype` and not a constructor hold for all seven.
- **`toArray`:** it makes an Array of the realm of the method, ignoring a replaced `Array`, `Symbol.species`, `constructor` and setters on `Array.prototype` and `Object.prototype`. It has no holes. Length is right at 0, 1, 3 and 3,000 elements in default mode, and 40 in collect mode. I did not run 70,000 elements.
- **Collector and kept stack:**
  - **Collector:** values only the round holds survive a forced collection. A dropped iterator and a dropped `next` also survive.
  - **Kept stack:** it returns to its mark over 13 call kinds (40 calls each in default mode, 8 in collect mode, not 1,000). It holds at realm sizes 0 to 200 in collect mode.
  - **`forEach`:** it keeps no value because the callee's frame holds the argument during the call and the value is not used afterwards.
- **Budgets:**
  - **Step budget:** all seven methods end in the step budget over an endless iterator with no `return` call. Mine adds `includes`, `toArray`, `reduce` with no initial value and `find`; the unit's test names `find`, `some`, `every`, `forEach` and `reduce`.
  - **Memory:** `reduce` with a growing accumulator and `toArray` over an endless iterator end in the memory budget, and the heap after one collection is identical on each repeated run.
  - **Interrupt and recursion:** an interrupt from `next` and from the callback ends the call at once with no `return`. A callback that recurses into the same method ends cleanly at the depth limit.
- **Cross-realm:** a method taken from another realm makes its own Array and its own errors.
- **Fixtures:** the fixture and partition cases `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and `the_parts_of_the_walk_cover_every_function_of_the_realm` pass.

**What I did not attack:** the `task test-realm-sizes` lane, the test262 part run and its run lines, and `task clippy`. I ran no 1,000-call loops (the kept-stack case is smaller, see above), no 70,000-element `toArray`, and no CPU timing beyond nextest wall times. A mutant on `iteration.rs` (m13) was the only change outside `consumers.rs`.

**6. Paths written outside the worktree:** only the scratch directory `<scratch>/wave4/itercons/adversary-1`.

```findings
- file: crates/swell/tests/builtins_iterator_consumers.rs
  line: 41
  category: mutant
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The unit's three tests kill 3 of 31 planted defects (the argument check order, no close on a failed check, every/some/find answers, the counters, the reduce initial value, the keeps, the closes, includes equality, toSkip order, toArray through Set, the outer release), so only a test262 run, which the gate does not run per unit, would catch them; adopt crates/swell/tests/adversary_itercons.rs or equivalent cases.
- file: crates/swell/src/builtins/iterator/consumers.rs
  line: 228
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The unit's report calls removing a loop's charge_steps(1) unobservable, but the per-round steps minus those of the Array method are 1 for all seven methods and any removed charge (lines 228, 281, 319, 332, 370, 398) shifts that by 1, which the rule of one test per charge requires a test for.
- file: crates/swell/tests/builtins_iterator_consumers.rs
  line: 107
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The memory test stays green when toArray stores elements only up to index 99 (index_key keeps charging memory per round), so a test that reads back the length of a long toArray is needed.
- file: crates/swell/src/builtins/iterator/consumers.rs
  line: 241
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Not keeping find's value gives Terminated(EngineFault) only with a collection at every safe point, so the keep is needed and a collect-mode test pins it, while the keep of the record's iterator at line 161 is redundant because this is held by the activation.
```
