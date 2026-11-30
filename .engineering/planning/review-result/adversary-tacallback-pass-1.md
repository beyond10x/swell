---
format: aep.planning-md/3
id: review-result:adversary-tacallback-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tacallback: no wrong answer; 6 of 9 behaviour mutants passed the unit''s three tests, the first-element charge of reduce was held by no test, two keeps no test can hold; corrected'
relations:
- reviews: story:typed-array-callback-methods
revision: 1
---
Adversary pass 1 on the unit tacallback of wave big-4, on impl/tacallback at f2c95280 (before the correction e1562373), 2026-11-30.
The adversary's own report follows as it was given.

unit: tacallback
verdict: green
cases: executed 3→17, red 0
origin: introduced 2, pre-existing 0, undecided 0
wrote-outside-worktree: none, besides the work directory `adversary-1` beside the unit's brief (logs, scripts, a copy of my cases as `adversary_cases.patch`)
needs-coordinator: no

No blocker. The unit's `callbacks.rs` behaves as the clauses say in every case I tried, in both modes. Its own three tests are thin: six of nine behaviour mutants survive them.

**Findings**

1. The survived mutant cannot go red. Origin: introduced by the unit; severity note.
   - I planted the accumulator of `reduce` and `reduceRight` in a local and ran all 12 tests in both modes. All passed, in default mode and with a collection at every safe point.
   - The code shows why. `safe_point` runs only at `host/agent.rs:559,721,781,871,1328`, `object/builtin_function.rs:863`, `interp/dispatch.rs:72` and `host/mod.rs:200`.
   - Between the callback's answer and the next `call_value` there is only `charge_steps` and `typed_array_element_get`. `new_bigint` (`ops/bigint.rs:149-156`) can only end the run in `MemoryBudget`; it never collects.
   - Every callee roots its arguments before its first safe point: a builtin or host function through `Activation.args` (`builtin_function.rs:855-863`, traced at `:446-451`), a Proxy through `with_kept_arguments` (`object/proxy.rs:1061`), and a script function through its frame.
   - The `keep` of the typed array (`callbacks.rs:69`) is also redundant, because `Activation.this` is traced. A mutant without it passed 12 of 12 in collect mode. The keeps are harmless but pinned by nothing.
   - I could not set a collection threshold from the test host, since it is the constant `MIN_TRIGGER_BYTES`.
   - The callback kinds you named (bound, bound of bound, Proxy with `apply`, host function, fresh String, object and BigInt answers, a `thisArg` nothing else holds) all pass in both modes in `adversary_callbacks_of_every_kind_keep_what_the_walk_reads`.

2. The first-element charge of `reduce` and `reduceRight` without an initial value is pinned by none of the unit's tests. Origin: introduced; severity warning.
   - With `callbacks.rs:210` removed, the unit's three tests stay green: 11 of 12 passed.
   - `adversary_the_first_element_of_a_reduce_without_an_initial_value_charges_its_step` goes red under that mutant.
   - The pin: with an initial value minus without it is exactly 4 steps (284 against 280 over 64 elements, for both methods). That is the extra callback (4) plus the literal (1) less the first charge (1).
   - The wave rule asks for one test per charge the story promises.

3. Behaviour mutants that no test of the unit kills. Origin: introduced; severity warning.
   - Survive all three unit tests: `some` never stopping, `thisArg` passed to the `reduce` callback, the mark not released on the error path (`callbacks.rs:71`), `reduce` of length 0 with an initial value throwing, and an `undefined` initial value counted as absent.
   - Killed by the unit's tests: `every` answering at the first true (`each_element_of_a_callback_walk_charges_its_step` and `the_values_a_walk_holds_across_its_callbacks_are_kept`), `reduceRight` from `length`, and the index off by one (both `the_values_a_walk_holds_across_its_callbacks_are_kept`).
   - Each survivor dies in one of my cases (list below).
   - I did not run the part run on each survivor, so I cannot say which of them test262 alone would catch.

4. Story drift. Origin: introduced; severity note. The story's acceptance says the filter counts 1 test; the unit has 3, which its report states. Only `the_values_a_walk_holds_across_its_callbacks_are_kept` falls in the collect gate filter. The collect-mode constants of the other two (`LONG_EXPONENT` 18, `ROUND` 64) run only in the lane. I ran them and they pass.

**Mutants, with the cases that kill them**

| Mutant | Killed by |
|---|---|
| `every` at the first true | unit: `each_element_of_a_callback_walk_charges_its_step`, `the_values_a_walk_holds_across_its_callbacks_are_kept`; mine: 4 more |
| `some` never stops | mine: `adversary_arguments_this_and_stopping`, `adversary_callbacks_of_every_kind_keep_what_the_walk_reads` |
| `reduceRight` from `length` | unit: `the_values_a_walk_holds_across_its_callbacks_are_kept`; mine: 4 more |
| index off by one | unit: `the_values_a_walk_holds_across_its_callbacks_are_kept`; mine: `adversary_arguments_this_and_stopping`, `adversary_a_walk_visits_the_length_read_at_the_start` |
| `thisArg` to `reduce` | mine: `adversary_arguments_this_and_stopping` |
| mark not released on error | mine: `adversary_a_walk_that_throws_leaves_nothing_kept` |
| first charge removed | mine: `adversary_the_first_element_of_a_reduce_without_an_initial_value_charges_its_step` |
| empty array with initial value throws | mine: `adversary_validation_comes_before_the_callback_and_the_walk` |
| `undefined` initial counts as absent | mine: `adversary_validation_comes_before_the_callback_and_the_walk` |
| accumulator in a local | none, in either mode (finding 1) |
| typed array not kept | none, collect mode only (finding 1) |

**Cases added** in `crates/swell/tests/typed_array_callbacks.rs`, uncommitted. 14 tests, all green on the unmodified head in both modes. Each is under 1.2 s alone; the slowest is `adversary_reduce_right_without_initial_ends_in_the_step_budget` at 1.12 s wall. The six `adversary_*_ends_in_the_step_budget` cases take about 1.1 s wall each.
- `adversary_validation_comes_before_the_callback_and_the_walk`
- `adversary_arguments_this_and_stopping`
- `adversary_a_walk_visits_the_length_read_at_the_start`
- `adversary_float_elements_reach_the_callback_exactly`
- `adversary_callbacks_of_every_kind_keep_what_the_walk_reads`
- `adversary_every_ends_in_the_step_budget`
- `adversary_some_ends_in_the_step_budget`
- `adversary_reduce_ends_in_the_step_budget`
- `adversary_reduce_without_initial_ends_in_the_step_budget`
- `adversary_reduce_right_ends_in_the_step_budget`
- `adversary_reduce_right_without_initial_ends_in_the_step_budget`
- `adversary_a_walk_that_throws_leaves_nothing_kept`
- `adversary_a_reduce_that_grows_a_string_ends_in_the_memory_budget`
- `adversary_the_first_element_of_a_reduce_without_an_initial_value_charges_its_step`

Two of mine went red on first run and were my own errors, fixed: a `buf.transfer()` on an already detached buffer, and a string-doubling callback that hit the step budget first.

**What the cases show about items 3 to 5 and 7.** Everything not listed under a mutant above passed.
- Clause order: a `this` that is no typed array, a detached one or an out-of-bounds one throws `TypeError` before the callback is checked. A non-callable callback over length 0 throws. `reduce` of length 0 throws with no initial value and returns it when one is given, `undefined` included.
- A callback that shrinks the buffer makes the walk read `undefined` past it; one that grows it adds no element; one that detaches it makes the rest read `undefined`. A `length` getter on the instance is never read. Length-tracking arrays walk the length read at the start. Elements a callback writes ahead or behind are seen by later reads.
- Arguments are the value, the index as a Number and the same object. `this` is `thisArg` for `every`, `some` and `forEach`, and `undefined` for `reduce` and `reduceRight`. ToBoolean decides `every` and `some` for 0n, '', NaN, objects, Symbols, '0' and 'false'; I used no `[[IsHTMLDDA]]` object.
- Float elements: `-0` and NaN arrive as `Object.is` says, for Float64 and Float32.
- Budgets: every, some, reduce and reduceRight, each with and without an initial value, end in `Terminated(StepBudget)` over 2^22 elements. The agent is `Alive` and the next entry runs. A throwing walk leaves the live bytes after two collections moving as a plain throw does. A String-doubling `reduce` ends in `Terminated(MemoryBudget)`.
- Shape: `length` 1, `name`, no `prototype`, `new` throws, attributes writable, non-enumerable, configurable. `the_realm_places_file_equals_the_walk` and `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` pass.

**Not a finding.** A NaN with a payload in a Float64Array does not keep its payload through the ground's element read or write: `out[0] = pay[0]` gives payload 0 without any callback involved. The spec leaves this implementation-defined, and it is not this unit's code.

**Runs**
- Default mode on the head, unit's tests plus my 14: `17 tests run: 17 passed, 3186 skipped`.
- Collect mode on the head, an earlier run with 11 of my cases: `12 tests run: 12 passed` and 3131 skipped. I did not rerun collect mode on the final set of 14.
- CPU seconds alone on the build node, user plus system of the child, five runs each:

| Test | Default | Collect |
|---|---|---|
| `for_each_over_a_long_typed_array_ends_in_the_step_budget` | 1.02 to 1.05 | 0.09 to 0.10 |
| `each_element_of_a_callback_walk_charges_its_step` | 0.21 to 0.25 | 0.14 to 0.17 |
| `the_values_a_walk_holds_across_its_callbacks_are_kept` | 0.02 to 0.03 | 0.15 to 0.17 |

  None is over 1.2 s in default mode or 1.6 s in collect mode. The unit's tests do not read `SWELL_FULL_COUNTS`, so I did not run a separate full-counts pass.
- Part run of the story on the head, made again from the pinned checkout: `test262 total 3252 0 0 3252 3252 0 0`, and `check.sh` printed `passed 3252 bound 3252 B 3012 F 240 R 0`, exit 0.
- `cargo fmt --all -- --check`: only my own cases (lines 458, 503, 545, 561 of the test file) are flagged. `callbacks.rs` and the unit's tests are clean.
- `git status --short` ends as ` M crates/swell/tests/typed_array_callbacks.rs`. The brief says both "cases uncommitted in the tree" and "tree clean when you end"; I left the cases in. A copy is in the work directory as `adversary_cases.patch`, so the tree can be made clean with `git checkout` of that one file. All planted mutants were taken out and `crates/swell/src` shows no diff.

**Not attacked.** A real `[[IsHTMLDDA]]` object, a Proxy as the typed array itself, `SWELL_FULL_COUNTS=1` (the unit's tests do not read it), `task test-realm-sizes`, and the part run per surviving mutant.

```findings
- file: crates/swell/src/builtins/typed_array/callbacks.rs
  line: 224
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'The accumulator of reduce held in a local instead of the kept stack stays green in both modes with 12 of 12 tests passing, because no safe point lies between a callback answer and the next call_value and every callee roots its arguments before its first safe point; the keep of the typed array at line 69 is redundant for the same reason.'
- file: crates/swell/src/builtins/typed_array/callbacks.rs
  line: 210
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The first-element charge of reduce and reduceRight without an initial value is pinned by none of the unit three tests; removing it leaves all three green, while the with-minus-without step difference of 4 (284 against 280 at 64 elements) goes red in adversary_the_first_element_of_a_reduce_without_an_initial_value_charges_its_step.'
- file: crates/swell/tests/typed_array_callbacks.rs
  line: 1
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Five behaviour mutants survive the three unit tests (some never stopping, thisArg to the reduce callback, mark not released on the error path at callbacks.rs:71, empty array with initial value throwing, undefined initial value counted absent) and each is killed by an adversary case.'
- file: .engineering/planning/story/typed-array-callback-methods.md
  line: 1
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The story acceptance counts 1 test for the filter while the unit adds 3, and only one of the 3 is in the collect gate filter, so the collect-mode constants of the other two run only in the lane.'
```
