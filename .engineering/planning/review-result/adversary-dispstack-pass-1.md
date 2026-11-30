---
format: aep.planning-md/3
id: review-result:adversary-dispstack-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit dispstack: use with a getter that moves the stack appended to the old list; the HOST-281 test passed with the termination ignored; step charges, three surface facts and the box charge held by no test of the unit; corrected'
relations:
- reviews: story:disposable-stack
revision: 1
---
Adversary pass 1 on the unit dispstack of wave big-4, on impl/dispstack at 06ea22ab (before the correction 7894dd06), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: dispstack (story disposable-stack), `git diff 5c5f393c..HEAD` at head 06ea22ab, branch impl/dispstack
verdict: NEEDS-CHANGE
cases: executed 4→18 (filter `builtins_disposable_stack adversary_`: the unit's 4 plus my 14; the whole binary was not run), red 1
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/dispstack/adversary-1/` (logs and scripts, listed in part 6)
needs-coordinator: no (no node gap hit; the join of `tests/main.rs` is below)
```

My brief named the base `b85ae4d1`. I used the coordinator's correction, `5c5f393c`. I never merged `wave/big-3`.

## 1. Diff stat

`git --no-pager diff --stat` shows one path, `crates/swell/tests/main.rs` (2 insertions, the two generated `mod` lines from `sh taskfiles/test-main.sh write`). The untracked `crates/swell/tests/adversary_disposable_stack.rs` (693 lines) is my only other change. `git diff --stat -- crates/swell/src` is empty.

I did edit three non-test files to plant mutants, as the brief and your message allowed, and put each back. Those files are `builtins/disposable_stack.rs`, `ops/disposal.rs` and `heap/accounting.rs`. After every plant and every restore I checked that `git diff --stat -- crates/swell/src` showed only the planted line. This departs from the procedure's "never mutate a file under attack, not even briefly". Nothing was committed.

## 2. Cases added (all in `adversary_disposable_stack.rs`)

| Case | Asserts | Now |
|---|---|---|
| `adversary_values_held_only_by_a_disposing_stack_survive_collections` | `use`/`adopt` (value and callback)/`defer` resources only the stack reaches; each method calls `gcNow` and allocates, then reads its own state | green |
| `adversary_pending_errors_survive_collections_in_later_methods` | three throws chain into nested SuppressedErrors across collections; the chain is read afterwards | green |
| `adversary_a_chain_of_many_throws_keeps_every_value` | 40 `adopt` resources that all throw; the chain is intact | green |
| `adversary_the_surface_matches_the_draft` | 81 checks: names, lengths, descriptors, `Reflect.ownKeys` order, `[Symbol.dispose] === dispose`, tag, `new`-less call, newTarget prototype, subclass, `move()` answers the intrinsic prototype | green |
| `adversary_a_this_that_is_no_stack_throws_a_type_error` | every method and `get disposed` on 12 kinds of `this` (Proxy of a stack, the prototype, `Object.create(stack)`, primitives) | green |
| `adversary_the_methods_take_the_steps_in_the_drafts_order` | disposed check before the getter read, `use(null)`, method read once, `this` and `arguments` of `adopt`/`defer`, double dispose, reentrant dispose, `move` | green |
| `adversary_errors_of_a_disposal_chain_as_the_draft_says` | later throw is `error`, earlier is `suppressed`, a lone throw is thrown as it is, a thrown `undefined` | green |
| `adversary_use_appends_to_the_list_it_began_with_when_a_getter_moves_the_stack` | a getter of `[Symbol.dispose]` that calls `s.move()` | **red** |
| `adversary_realms_of_construct_and_move` | second realm: newTarget with a non-object prototype in either realm, `move` made in the method's realm | green |
| `adversary_a_loop_of_use_ends_in_the_memory_budget` | `for (;;) s.use(o)` ends in `MemoryBudget`, heap within budget | green |
| `adversary_calls_and_disposals_are_charged_steps` | `last_entry_steps()` differences: 3 steps per method in a disposal, 1 beyond a builtin call for `use`/`defer`/`adopt`/`disposed`/`dispose` of a disposed stack | green |
| `adversary_reverse_order_and_room_with_two_hundred_resources` | the unit's give-back test with 200 resources | green |
| `adversary_a_memory_termination_in_a_dispose_method_runs_no_further_method` | a method that exhausts memory; two host-function methods registered earlier must not run | green |
| `adversary_a_stack_object_is_charged_for_its_slots` | 100 stacks hold at least 32 bytes each more than 100 `{}` | green |

Red output of the red case, run alone (`alone-use.log`):

```
FAIL adversary_disposable_stack::adversary_use_appends_to_the_list_it_began_with_when_a_getter_moves_the_stack
  left: Normal("\"first\"")
 right: Normal("\"o,first\"")
```

The case ran only after it existed. My first run of all cases came before the other fixes, and eight cases were red for bugs in my own tests (wrong counts and expectations). I corrected those and kept no red record of them.

## 3. Suite runs after the cases existed

All commands run from the worktree.

- **Default mode:** `cargo nextest run -p swell --test main --no-fail-fast builtins_disposable_stack adversary_` gave `18 tests run: 17 passed, 1 failed, 2301 skipped`. Exit 100, and the one failure is the `use`/`move` case.
- **Collect mode:** the collect-mode command (feature `collect-every-safe-point`, profile `collect`) gave `18 tests run: 17 passed, 1 failed, 2592 skipped`, with the same single failure. The slowest case was 1.04 s wall in a parallel run. In an earlier collect-mode run two of my cases failed with `Terminated(MemoryBudget)` at setup because the 8 KiB room was too small. I raised it to 24 KiB and lowered the loop counts.
- **Timing:** in default mode every case of mine is under 0.1 s wall, parallel. I did not time each one alone, so no CPU figure is given.
- **Whole workspace:** not run.

**Mutant runs** use the same command. "Unit" means one of the unit's four tests, "mine" one of my cases. The `m` number is the log name `m-<m..>.log` in the scratch directory.

| Mutant (planted, restored) | Killed by |
|---|---|
| m01 `Adopt`↔`Defer` arms | unit, all 4 |
| m02 `Use`↔`Defer` arms | unit (host_281, many_resources, keeps_resources) |
| m03 `Constructor` false→true | unit, all 4 |
| m04 `Adopt` false→true | unit (reverse_order, keeps_resources) |
| m05 `Defer` false→true | unit (host_281, many_resources, keeps_resources) |
| m06 `Dispose` false→true | unit (reverse_order, keeps_resources, host_281) |
| m07 `Move` false→true | unit `a_stack_keeps_its_resources_across_collect` only |
| m08 `Use` false→true | unit `a_stack_keeps_its_resources_across_collect` only |
| m09 `Disposed` false→true | unit (reverse_order, keeps_resources, host_281) |
| m10 dispose runs no list | unit (reverse_order, keeps_resources, host_281) |
| m11 `[Symbol.dispose]` a second function | not by the unit; mine `adversary_the_surface_matches_the_draft`; test262 `prototype/Symbol.dispose.js` (listed in the story, not run) |
| m12 `disposed` given a setter | not by the unit; mine `adversary_the_surface_matches_the_draft`; test262 `prototype/disposed/getter.js` (listed in the story, not run) |
| m13 `adopt` length 1 | not by the unit; mine `adversary_the_surface_matches_the_draft`; test262 `prototype/adopt/length.js` (listed in the story, not run) |
| m14 `box_bytes()` → 0 | not by the unit; mine `adversary_a_stack_object_is_charged_for_its_slots` |
| m15 `pending_stack` step removed | not by the unit; mine `adversary_calls_and_disposals_are_charged_steps` (defer 100 vs 200) |
| m16 loop step in `dispose_resources_sync` removed | not by the unit; mine `adversary_calls_and_disposals_are_charged_steps` |
| m17 step in `call_resource_method` removed | not by the unit; mine `adversary_calls_and_disposals_are_charged_steps` |
| m18 step in `stack_begin_dispose` removed | not by the unit; mine `adversary_calls_and_disposals_are_charged_steps` (dispose of a disposed stack, 100 vs 200) |
| m19 step in `stack_disposed` removed | not by the unit; mine `adversary_calls_and_disposals_are_charged_steps` (disposed vs `m.size`, 0 vs 100) |
| m20 list values not kept in `dispose_resources_sync` | unit `a_stack_keeps_its_resources_across_collect`; mine (4 cases) |
| m21 `Err(terminated) => return` → `Err(_) => {}` | **not by the unit's host_281 test**; mine `adversary_a_memory_termination_in_a_dispose_method_runs_no_further_method` (dispose answers `Normal`) |
| m22 list growth charge removed in `reserve_vec` (`accounting.rs`) | unit `many_resources_are_charged_…` and `a_stack_disposes_in_reverse_order_…`; mine (fill loop, 200-resource case) |

For m11 to m13 I did not run the corpus part run. The test262 cases above are named from the story list, and I read only the start of each file. The unit's gate does not kill m11 to m13.

## 4. Findings

1. `crates/swell/src/ops/disposal.rs:535` (`push_resource`, called from `stack_use` at `:614`). Verdict CONFIRMED, origin introduced (exposed by the new builtin; the unit did not edit the file).
   - Measured: a `[Symbol.dispose]` getter that calls `s.move()` makes `use` append the resource to the old, now disposed stack. The draft appends to the list that `move` handed to the new stack. `t.dispose()` then logs `first`, not `o,first`.
   - Reached by: any script with such a getter. test262's part passes, so no corpus case covers it.
   - Fix: take the list's identity at `use` entry, or re-read the stack after the getter.
2. `crates/swell/tests/builtins_disposable_stack.rs:111` (HOST-281 test). Verdict NEEDS-CHANGE, origin introduced.
   - Measured: with m21 the test still passes, against the report's "mutant fails it". An exhausted step budget ends every later `charge_steps`, so no later method can run an instruction, and the assertions (`a`, `b` stay 0, state `Alive`) would hold if a later method were called.
   - Reached by: the test's own form. A memory-budget termination is not sticky, which is what my case uses.
   - I did not run the core's own test of this behaviour (`ops/disposal.rs` `a_termination_in_a_dispose_method_runs_no_further_method`) against m21.
3. `crates/swell/tests/builtins_disposable_stack.rs:146` (step test) and `ops/disposal.rs:593`, `:343`, `:282`, `:706`, `:695`. Verdict NEEDS-CHANGE, origin introduced.
   - Measured: m15 to m19 (the step charge of every method call, of each disposal round and of each method call) leave all four unit tests green. The script loop spends at least 5 steps per iteration, so the loop test cannot isolate the charge.
   - The rule "for every charge of a step one test goes red" is not met by the unit's tests.
   - Fix: take my `adversary_calls_and_disposals_are_charged_steps` into the unit's file. Its literals (3 steps per method, +2 over a builtin call) were measured on this base only, and are pins on interpreter cost.
4. `crates/swell/src/builtins/disposable_stack.rs:120` (with `:93`, `:53`). Verdict NEEDS-CHANGE, origin introduced.
   - Measured: m11, m12 and m13 survive the unit's four tests, so these three properties are held only by test262 and the gate does not run the corpus per unit.
   - Fix: a surface test of the unit, such as my `adversary_the_surface_matches_the_draft`.
5. `crates/swell/src/ops/disposal.rs:123` (`box_bytes`). Verdict NEEDS-CHANGE, origin introduced.
   - Measured: m14 leaves all four unit tests green. With the box uncharged, 100 stacks held 527,410 bytes, the same as 100 plain objects.
   - The unit's memory test reads the heap against the list, not the box. My `adversary_a_stack_object_is_charged_for_its_slots` goes red.
6. `crates/swell/tests/builtins_disposable_stack.rs:202`. Verdict CONFIRMED (note), origin introduced.
   - Measured: 0.64 to 0.69 s wall in a parallel run. The count of 5,000 gives about 15,000 script-driven operations; the other three tests take 0.017 to 0.077 s.
   - A count of 200 proves the same things (order, list charged through doublings 16→256, give-back by `dispose()` and by collection) in 0.056 s. m01, m03, m04, m06, m10 and m22 turn it red.

On the memory-charge mutant the unit left out: a charge removed in `push_resource` is not possible in `disposal.rs`. `ChargedVec::push` returns `Full` and the call faults unless `reserve_vec` charged first. I removed the growth charge in `accounting.rs` instead (m22). Both unit tests (`many_resources_are_charged_…` and `a_stack_disposes_in_reverse_order_…`) went red, and so did my fill loop and the 200-resource case. The unit's memory test also proves the list is charged before the refusal: the array walk with a builtin ends normally in the same room, and `heap_bytes()` is above the realm reading by more than half the room.

**On the corrected core (item 6):**
- Read from `git diff 5c5f393c wave/big-3 -- crates/swell/src/ops/disposal.rs`.
- No signature of a call the unit makes changes. `stack_construct`, `stack_adopt`, `stack_defer`, `stack_move`, `stack_use`, `stack_disposed`, `stack_begin_dispose` and `dispose_resources_sync(&ResourceList, Completion<Value>)` are untouched in `disposal.rs`.
- Two meanings change in `dispose_resources_sync`. A termination handed in as `completion` is returned at once; the unit passes `Ok(undefined)`, so this has no effect. The reserved room for kept values goes from 5n+2 to 5n+3.
- On this base the extra room is only an uncharged growth of the kept Vec in the deepest chain; a 40-resource throw chain gives no visible failure.
- None of the unit's four tests depends on the old form.
- My step literals were not run against the wave branch.

## 5. Attacked and not broken

- **Item 1, collection while disposing:** values of `use`, `adopt` and `defer`, and of throwing resources, survive. The corrected-core keep loop is exercised (m20 turns the unit's keeps test and four of mine red).
- **Item 2, surface:** every property, name, length and attribute, the `Reflect.ownKeys` order, the second-realm prototype lookup, and the subclass `move()` all held.
- **Item 3, steps:** every order check held.
- **Item 4, errors:** the later throw is `error` and the earlier is `suppressed`; a lone throw and a thrown `undefined` held.
- **Item 5, budgets:** a loop of `use` ends in the memory termination within budget, and the dropped stack gives its room back.
- **Item 8, mutants:** every false→true mutant and both arm swaps died against the unit's four tests. m07 and m08 died only on `a_stack_keeps_its_resources_across_collect`.

**Not attacked:**
- test262 itself and the 88-case part run; I did not run the runner.
- `AsyncDisposableStack`: only the core's stack kind exists on the base, with no builtin.
- Kept-room accounting (the 5n+2 reserve); I only read it.
- The interrupt form of HOST-281; my case uses the memory budget.
- `task test-realm-sizes`, clippy and `forbid-unsafe` on my file.

## 6. Paths written outside the worktree

- `<scratch>/wave4/dispstack/adversary-1/`, holding:
  - the scripts `mutant.sh` and `collect.sh`;
  - the logs `m-*.log`, `c-*.log`, `run1.log` to `run4.log`, `base.log`, `alone-use.log`;
  - the scratch copies `head.rs`, `head2.rs` and `tail.rs`.

Nothing under `/tmp`.

```findings
- file: crates/swell/src/ops/disposal.rs
  line: 535
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'use appends to the stack''s list after reading the method, so a [Symbol.dispose] getter that calls move() leaves the resource on the old disposed stack instead of the list the new stack took (adversary case red: "first" vs "o,first")'
- file: crates/swell/tests/builtins_disposable_stack.rs
  line: 111
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the HOST-281 test passes when the dispose loop ignores a termination (Err(_) => {}) because an exhausted step budget stops every later method anyway, so it would also pass if a later method were called; a memory-budget termination tells the two apart'
- file: crates/swell/tests/builtins_disposable_stack.rs
  line: 146
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'removing the step charge of pending_stack, of stack_begin_dispose, of stack_disposed, of each disposal round or of each method call leaves all four unit tests green; only adversary_calls_and_disposals_are_charged_steps goes red'
- file: crates/swell/src/builtins/disposable_stack.rs
  line: 120
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'a second function object for [Symbol.dispose], a setter on disposed and adopt length 1 all survive the unit tests and are held only by test262, which the gate does not run per unit'
- file: crates/swell/src/ops/disposal.rs
  line: 123
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'box_bytes returning 0 (the stack object''s slots uncharged) leaves all four unit tests green; adversary_a_stack_object_is_charged_for_its_slots goes red'
- file: crates/swell/tests/builtins_disposable_stack.rs
  line: 202
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'a_stack_disposes_in_reverse_order_and_gives_its_room_back takes 0.64 s because of 15,000 script-driven operations; 200 resources prove the same order and give-back in 0.056 s'
```
