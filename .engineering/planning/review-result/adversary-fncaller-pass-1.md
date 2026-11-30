---
format: aep.planning-md/3
id: review-result:adversary-fncaller-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit fncaller: no defect in the engine; three weak points of the tests (an accessor read as the data property, no key order, two prefix checks); corrected'
relations:
- reviews: story:annexb-function-caller
revision: 1
---
Adversary pass 1 on the unit fncaller of wave big-4, on impl/fncaller at 572cd63f (before the correction 9762b9f3), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: annexb-function-caller (own `caller` of non-strict functions), branch impl/fncaller head 572cd63f, base c4a79e4a
verdict: CONFIRMED (two test weaknesses, no defect in the engine change)
cases: executed 2550→2557 (my 7 added; the whole workspace not run, 2550 is the unit's own count), red 0 on the head (every case is green on the head; each is red against at least one planted mutant, below)
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory (below)
needs-coordinator: none
```

**1. `git --no-pager diff --stat` (my tree state after the work; only test files)**
```
 crates/swell/tests/builtins_function.rs            | 227 +++++++++++++++++++++
 crates/swell/tests/classes.rs                      |  13 ++
 crates/swell/tests/computed_names_and_object_spread.rs |  10 +
 3 files changed, 250 insertions(+)
```
These are the three files against the unit's head. `crates/swell/src/object/ecmascript_function.rs` was mutated only in planted mutants and put back byte for byte. `git diff --stat -- crates/swell/src` is empty after each series. No non-test path is left in the diff.

**2. Cases added (uncommitted)**

All are green on the head. They are red only against the mutants named.

- `builtins_function::adversary_which_functions_get_caller`: about 55 function kinds, with the expected word for each.
  - Declaration in a block, direct and indirect `eval`, `Function` body and its strict form.
  - A function nested in strict code and one in a strict `eval`.
  - Class field, static field, static block, computed key; parameter default.
  - `bind`, getter, setter, computed-key and generator methods.
  - Async generator, async arrow, `GeneratorFunction`, `AsyncFunction`, `AsyncGeneratorFunction`.
  - Rest, default and destructured parameters; arrow; class; `arguments.callee`.
  - Red against: `!strict` removed, `constructor` removed, base, writable, enumerable, configurable false, null.
- `builtins_function::adversary_caller_is_an_ordinary_property`
  - Covers key order, `Object.keys`, for-in, `JSON.stringify`, `Object.assign`, `f.arguments`, `delete`, set in sloppy and strict code, `defineProperty`, `freeze`, Proxy, `prototype.constructor.caller`.
  - Red against: key order before `length`, an accessor in place of the data property, and every attribute or value mutant.
- `builtins_function::adversary_function_bytes_equal_until_the_fifth_property`: sloppy equals strict with no extra property, sloppy is larger with one extra property, and the collection credits back.
- `builtins_function::adversary_making_a_function_spends_no_steps_for_caller`: a loop of sloppy and strict functions spends equal steps.
- `builtins_function::adversary_functions_in_a_loop_end_in_the_memory_budget_and_give_back`: 2,000 functions (100 under the collect feature) with the budget one byte under the held bytes end in `Terminated(MemoryBudget)`, the agent stays `Alive`, and sloppy and strict leave the same heap. Termination also leaves the heap about 3.5 MB over its pre-run size (the `{}` control leaves 0.8 MB), so I did not assert a return to the pre-run size. It was not run on the base commit, so the leftover is an unexplained observation, not a pre-existing finding.
- `classes::adversary_computed_function_keys_are_exact_in_both_modes` and `computed_names_and_object_spread::adversary_computed_method_function_keys_are_exact_in_both_modes`: exact key lists, with the mode read inside the source.

**3. Commands and results**

All commands started with `cd` into the worktree.

- Case alone, first runs. Cases written before any other run; the first two runs were red because of my own typos, then green.
  - Run 1 (`run1.log`): `3 passed, 2 failed`. Both failures were my script's: Annex B block-function hoisting is not defined in this build, and the memory case dropped its array too late.
  - Runs 2 to 5: the same two cases, fixed one error at a time. Run 2 failed on a wrong expectation about `Function.prototype`, then three runs on the memory case. `Function.prototype.caller` is an own accessor, and my `word()` reads an accessor as `undefinedc`.
- `cargo nextest run --locked -p swell --test main -E 'test(/adversary_/) | test(/^builtins_function::a_/)'`: `9 tests run: 9 passed`, exit 0 (`final2.log`).
- The same with `--features collect-every-safe-point` (`final-collect.log`): `9 tests run: 9 passed`, exit 0. Slowest case: the memory case at 2.6 s wall, on a loaded node.
- `cargo nextest run --locked -p swell-test262`: `87 tests run: 87 passed`, exit 0.
- Mutant series (`mutants.sh`, filter `builtins_function::` plus the three edited tests). The base run is `if false && constructor && !strict`, with each mutant planted by sed and restored afterwards.

| mutant | red tests |
|---|---|
| head | 15 passed |
| base | the unit's two tests, 3 of mine, the for-in 70-step pin |
| `!strict` removed | unit test 1 and 2, 3 of mine; the three edited older tests stay green |
| `constructor` removed (`!strict` only) | unit test 1, 2 of mine, `classes::a_computed_key_names…` |
| writable | unit test 1, 2 of mine |
| enumerable | unit test 1, 2 of mine, the 70-step for-in test (`proxy_shape_traps::for_in_over_ordinary_shapes_spends_the_steps_it_spent`) |
| configurable false | unit test 1, 2 of mine |
| null | unit test 1, 2 of mine |
| `caller` added before `length` | only `classes::a_computed_key_names…`, `computed_names_and_object_spread::a_computed_method…` and my property case; both unit tests and `builtins_function::a_*` stay green |
| accessor (get/set undefined, not enumerable, configurable) in place of the data property | only my property case; both unit tests, the three edited older tests and the step pin stay green |

**4. Findings**

- **Unit test 1 cannot tell an own accessor from the data property** (`crates/swell/tests/builtins_function.rs:456`, introduced, commit 572cd63f, verdict CONFIRMED).
  - `CALLER_WORD` prints `undefined` plus the flags. An accessor with get and set undefined, not enumerable, configurable reads `undefinedc`, the same word as the data property (not writable).
  - The accessor mutant passes the whole unit suite; only my case (`adversary_caller_is_an_ordinary_property`, "frozen desc" and "proxy desc") is red.
  - Smallest change: add `"value" in d` or `d.writable === false` to the word.
  - What reaches it: any future edit of line 807 of `ecmascript_function.rs`. The story promises a data property, so the contract is unpinned.
- **The unit's two tests do not pin the key order** (`caller` after `length`, `name`, `prototype`) (`builtins_function.rs:471`, introduced, CONFIRMED). The report's "later stories can rely on" promises the order.
  - The `caller`-before-`length` mutant is killed only by the two older tests through their prefix checks, so the order is pinned only by the tests the unit weakened.
  - Fix: assert `Reflect.ownKeys(f).join() === "length,name,prototype,caller"` in unit test 1; my case already does.
- **The prefix checks in the two older tests accept any key after `prototype`** (`classes.rs:959`, `computed_names_and_object_spread.rs:69`, introduced, CONFIRMED).
  - With `!strict` removed (strict functions get `caller`), both stay green; the unit's tests are what catches that mutant.
  - They can be exact again, in a source that runs sloppy and strict. The smallest change is `var tail = (function () { return this === undefined; })() ? "" : ",caller";` and comparing `=== "length,name,prototype" + tail`. My two cases show this green in both modes.
  - The third edit, the 70-step pin, is sound. It fails when `caller` is made enumerable (the one extra step is the visited non-enumerable key) and when the property is removed, so it is consistent with the other pins not moving.

**5. Attacked and not broken**

- Which functions get the property: every kind in my first case, including eval in strict code, `Function` from strict code, class elements and parameter defaults, matches the claim.
- `constructor` is true only for Declaration and Expression kinds that are neither generator nor async, so arrows, methods, accessors, class constructors and `GeneratorFunction("")` get none.
- Ordinary-property behaviour all holds:
  - `delete` gives true, and the next read throws `TypeError`.
  - Assignment is silent in sloppy code and a `TypeError` in strict code, including after `delete`.
  - `defineProperty` works and `freeze` freezes it.
  - `ownKeys` order, `Object.keys`, for-in, `JSON.stringify`, `Object.assign` and the Proxy descriptor are as expected. The `prototype.constructor.caller` read gives `undefined`.
  - `hasOwnProperty("arguments")` is false, and `f.arguments` throws `TypeError` as before. The unit adds no `arguments`.
- Bytes: sloppy and strict functions cost the same bytes with no extra property, and sloppy costs more once a fifth property is added.
- Steps: no extra step per function made.
- `name_key("caller")` uses the same non-interned path as `length`, `name`, `prototype` and `constructor`, so it is no outlier.
- Probe of 200,000 functions in a debug build on the node (wall time, not CPU, and the node was loaded).
  - Head sloppy: 9.9, 10.1, 10.6 s. Head strict: 11.2, 8.3, 9.6 s.
  - Base-equivalent sloppy: 13.0, 9.7, 12.5 s. Base strict: 10.2, 9.5 s.
  - The noise is larger than any difference, so I measured no cost. The base-equivalent run ended in a test-runner error after its fifth reading; that probe is removed from the tree.
- Memory: 10,000 functions were not run; 2,000 (100 in collect mode) were. The budget one byte under the held bytes ends in `MemoryBudget` with no fault.

**Not attacked:** module functions, a function made in a second realm (the support has `create_realm`, unused), `structuredClone` (absent: `typeof` is `undefined`), the real `caller`, and the 13 slice-19 cases. Whole-workspace and realm-size runs were not made.

**6. Paths written outside the worktree**

`<scratch>/wave4/fncaller/adversary-1/` holds all my logs, part files, copies of the original test and implementation files, and the scripts `mutants.sh` and `final.sh`.

```findings
- file: crates/swell/tests/builtins_function.rs
  line: 456
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'CALLER_WORD cannot tell an own accessor (get and set undefined, not enumerable, configurable) from the data property, so that mutant passes both unit tests and every older test; only adversary_caller_is_an_ordinary_property is red'
- file: crates/swell/tests/builtins_function.rs
  line: 471
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'neither unit test pins the key order (caller after length, name, prototype); the caller-before-length mutant is killed only by the two older prefix checks and my property case'
- file: crates/swell/tests/classes.rs
  line: 959
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the prefix check accepts any key after prototype, so strict functions gaining caller go unseen by it and by the sibling edit in computed_names_and_object_spread.rs:69; an exact comparison with the mode read in the source passes in both modes (adversary_computed_function_keys_are_exact_in_both_modes and its sibling)'
```
