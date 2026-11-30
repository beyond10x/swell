---
format: aep.planning-md/3
id: review-result:adversary-iterground-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit iterground: no defect in the code; four mutants passed the unit''s tests and one keep was redundant; corrected'
relations:
- reviews: story:iterator-constructor-helper-objects-and-from
revision: 1
---
Adversary pass 1 on the unit iterground of wave big-4, on impl/iterground at 52984ad9 (before the correction 33a00cc2), 2026-11-30.
The adversary's own report follows as it was given.

unit: iterground (branch `impl/iterground`, head `52984ad9`, plus my uncommitted `adversary_*` cases in two files)
verdict: NEEDS-CHANGE (warnings only; I found no defect in the code, but four of my mutants pass the unit's own tests)
cases: executed 81→105 (lib 10→22, main 71→83), red 0 on the tree as handed (the one red is the known `builtins_iterators::iterator_prototype_iterator_answers_this`)
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/iterground/adversary-1/`
needs-coordinator: none

**1. Diff stat** (`git --no-pager diff --stat`)
```
 crates/swell/src/builtins/iterator/helper.rs   | 398 ++++++++++++++++++++-
 crates/swell/tests/builtins_iterator_ground.rs | 471 +++++++++++++++++++++++++
```
- Every hunk in `helper.rs` is at line 370 or later, inside `#[cfg(test)] mod probe` or `mod tests`. I extended the unit's `Probe` there with `CloseMode`, `ProbeMode::{Throw, YieldFresh}`, `Probe::closing` and three `Observed` fields. No non-test path is touched.
- Mutants were planted in `mod.rs`, `iteration.rs`, `helper.rs` and `ordinary.rs`, then restored. `cmp` against backups passed, and `.restored` markers exist for both batches. `git status --short` shows only the two files above.
- Process slips:
  - I edited `helper.rs` (test code only) while a main-test pool job was running.
  - I ran one empty heredoc in the shell; it was harmless. A second heredoc was blocked by the hook.

**2. Cases added.** All are green on the unit's tree. Each is red under the mutant named in parentheses.

In `crates/swell/tests/builtins_iterator_ground.rs`:
- `adversary_constructor`
- `adversary_constructor_through_bound_and_proxy`
- `adversary_setter`
- `adversary_setter_instances`
- `adversary_from_flattenable`
- `adversary_wrapper`
- `adversary_wrapper_survives_collections` (red under mutants 3a and 3b)
- `adversary_wrapper_bytes_return_to_the_base`
- `adversary_memory_budget_sweep`
- `adversary_step_budget_sweep`
- `adversary_other_realm`
- `adversary_re_enters_on_the_promised_stack`

In `helper.rs`, `mod tests`:
- `adversary_close_from_return_at_yield_is_executing`
- `adversary_close_from_return_at_start_is_completed`
- `adversary_close_throw_at_start`
- `adversary_close_throw_at_yield`
- `adversary_close_termination`
- `adversary_step_throw_completes_without_close`
- `adversary_collection_inside_close_keeps_the_state`
- `adversary_yielded_value_reaches_a_fresh_result`
- `adversary_this_and_prototype`
- `adversary_helper_bytes`
- `adversary_next_charges_one_step_beyond_the_call` (red under mutant 1)
- `adversary_helper_box_is_charged` (red under mutant 2)

Timing: none over 0.6 s in the default mode. Three cases pass in the collect mode but run over 2 s there: `adversary_re_enters_on_the_promised_stack` 2.4 s, `adversary_wrapper_survives_collections` 2.2 s, `adversary_setter` 2.1 s.

Red output captured when run alone: none, because no case is red on the unit's tree. I did not run a clean run before the cases existed.

Two things I got wrong along the way and fixed:
- Three of my own cases were wrong and reported failures that were not defects:
  - The first `adversary_helper_bytes` compared `heap_bytes()` after a collection. That reading keeps the arenas' room, so it does not fall back to the base; I switched it to `live_bytes()`.
  - The first `adversary_yielded_value_reaches_a_fresh_result` held its results unrooted in collect mode.
  - My first probe did not root its fresh object either.
- `adversary_helper_box_is_charged` first compared against `helper_box_bytes()` itself. It passed under mutant 2, so I rewrote it against `size_of::<IteratorHelper>()`.

**3. Runs** (commands in `adversary-1/run-final.sh`; logs `f-*.log` in the same directory)
- `cargo nextest run --locked -p swell --lib -E 'test(/iterator/)'`: default `22 tests run: 22 passed`, exit 0. With `--features collect-every-safe-point`: `22 passed`, exit 0.
- The unit's filter over `-p swell --test main`:
  - Default: `83 tests run: 82 passed, 1 failed`, exit 100.
  - Collect: `82 tests run: 81 passed, 1 failed`, exit 100.
  - The one red in both modes is the known `builtins_iterators::iterator_prototype_iterator_answers_this`.
- `cargo nextest run --locked -p swell-test262`: `87 tests run: 87 passed`, exit 0.
- I did not run `task test-realm-sizes`.
- Mutant runs (`mutants-a.sh`, `mutants-b.sh`): sixteen mutants planted in two batches.
  - Killed by the unit's tests, my cases, or both:
    - `new Iterator()` allowed.
    - The `this == home` test removed from the setter.
    - CreateDataProperty used even where an own property exists.
    - `Iterator.from` wraps an iterator that inherits from `%Iterator.prototype%`.
    - The wrapper's `return` calls `next`.
    - `PrimitiveHandling::IterateStrings` accepts a Number.
    - `Iterator.prototype` made writable.
    - The wrapper prototype inherits from `Object.prototype`.
    - The helper prototype has no prototype.
    - `return` at suspended-yield sets completed after the close.
    - `return` at suspended-start sets completed after the close.
    - An abrupt `step` does not complete the helper.
    - `next` on a completed helper runs `step` again.
    - `next` does not set the state to executing.
  - Survived the unit's tests and were killed by my cases: mutants 1, 2, 3a, 3b below.
  - Survived the unit's tests and killed by my case: mutant 4 below.
  - Survived everything: mutant 5, which is equivalent.

**4. Findings**
1. `helper.rs:205`. Mutant: `self.charge_steps(1).and_then(...)` becomes `self.helper_step(helper)`.
   - The unit's 10 lib tests stay green with it. No test checks the extra step that `next` charges before each `step` (the module doc promises it; the wrapper-only step test does not reach it).
   - `adversary_next_charges_one_step_beyond_the_call` fails on the mutant.
   - What reaches it: every later method group, through `next`.
   - Origin: introduced.
2. `helper.rs:127`. Mutant: `helper_box_bytes()` returns 0.
   - The unit's tests stay green. Nothing checks the box charge. The memory-budget refusal passes anyway because the object slot alone exceeds the limit.
   - `adversary_helper_box_is_charged` fails on the mutant.
   - What reaches it: every helper made by a later group.
   - Origin: introduced.
3. `object/ordinary.rs:121-122`. Mutants: `mark.object(iterator)` becomes `let _ = iterator`, and `mark.value(next)` becomes `let _ = next`.
   - Both pass the unit's collect-mode run. A wrapper held only by a variable would lose its iterator or its `next` method, and nothing tests that.
   - `adversary_wrapper_survives_collections` fails on each mutant in the collect mode.
   - What reaches it: any script that calls `Iterator.from` on a plain iterator and keeps only the wrapper.
   - Origin: introduced.
4. `builtins/iterator/mod.rs:485`. Mutant: the wrapper's `return` reads `"next"` instead of `"return"`.
   - The unit's two tests in `builtins_iterator_ground` stay green. Only test262's `Iterator/from/return-*` files and `adversary_wrapper` hold this.
   - Severity: note.
   - Origin: introduced.
5. `helper.rs:210`. The `keep(value)` in `next` is redundant. With it replaced by `keep(Value::Undefined)`, neither the unit's tests nor my `adversary_yielded_value_reaches_a_fresh_result` fail in the collect mode. Evidence: `create_iter_result_object` roots its own arguments, so I could not build an unrooted-value path.
   - Verdict INFEASIBLE.
   - Origin: introduced.

**Seam reading (item 4 of the brief; no finding).** A `step` reads and writes its state through short borrows and keeps the state in the helper's record the whole time. There is no path that takes the state out, so an abrupt completion cannot leave the record without it. A group with a `Vec` of underlying iterators must copy handles out before it calls. The Probe does it the same way, and the unit's seam doc says so.

**5. Attacked and could not break**
- Constructor:
  - NewTarget undefined, the active function, a bound function and a Proxy.
  - `class extends Iterator`, `Reflect.construct` with `Object`, and with NewTarget from another realm whose `prototype` is no object.
  - `length`, `name` and the property descriptors.
- Both setters (every clause of SetterThatIgnoresPrototypeProperties):
  - Non-object `this`, `this` being `%Iterator.prototype%`, a frozen object, a non-extensible object.
  - A non-writable own property, an own accessor with a setter, an own accessor without one.
  - A Proxy (`gopd` then `dp` order).
  - Instances: array iterator, generator, class instance, bare object; `toString` before and after.
- `Iterator.from`:
  - Strings by code point, a replaced `String.prototype[Symbol.iterator]`, a deleted one, the other primitives with a getter on the prototype that must not run.
  - `Symbol.iterator` as `undefined`, `null`, a non-callable, or returning a primitive.
  - `next` read once and never called by `from`.
  - Identity for six iterator kinds and a Proxy of an iterator, a throwing `getPrototypeOf` trap, and an iterator of another realm.
- The wrapper:
  - Prototype shape and names; `throw` absent.
  - `next` and `return` argument handling, `return` read afresh each call (`undefined`, `null`, non-callable, throwing), and primitive answers passed through.
  - Eight bad `this` values.
  - Held across collections, bytes the same after a drop, and step and memory budget sweeps.
  - Re-entry on the promised stack for `next`, `return` and `@@iterator` (the three cases the test runs).
  - The brief's wording "an answer that is no Object: TypeError" does not match the clause: it does not check. The code follows the clause.
- Helper:
  - Re-entry from `step` and from `close`.
  - Throw and termination from `close` at both suspended states.
  - A throwing `step`.
  - A completed helper called any number of times.
  - A collection inside `close`.
  - 1,000 helpers dropped.
  - `this` that is no helper.
  - The helper prototype's shape.
  - A refused box giving `Terminated(MemoryBudget)` with no leak.

**6. Paths written outside the worktree**
- `<scratch>/wave4/iterground/adversary-1/` holds:
  - the run scripts and mutant scripts,
  - all logs (`*.log`, `*.done`, `*.restored`, `*.diff`, `*.mutations`),
  - the file backups (`orig/`, `orig-b/`, `helper.rs.head`, `helper.rs.with-tests`),
  - split pieces of the test file (`new.rs`, `mid.rs`, `tail.rs`).

```findings
- file: crates/swell/src/builtins/iterator/helper.rs
  line: 205
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Removing the charge_steps(1) before each helper step leaves all of the unit's tests green; adversary_next_charges_one_step_beyond_the_call goes red on that mutant.
- file: crates/swell/src/builtins/iterator/helper.rs
  line: 127
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Making helper_box_bytes return 0 leaves all of the unit's tests green; adversary_helper_box_is_charged goes red on that mutant.
- file: crates/swell/src/object/ordinary.rs
  line: 121
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping mark.object(iterator) or mark.value(next) from the WrapForValidIterator trace passes the unit's collect-mode run; adversary_wrapper_survives_collections goes red on each mutant.
- file: crates/swell/src/builtins/iterator/mod.rs
  line: 485
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The wrapper's return reading the key next instead of return passes the unit's two ground tests and is held only by test262 and adversary_wrapper.
- file: crates/swell/src/builtins/iterator/helper.rs
  line: 210
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The keep(value) in next is redundant because create_iter_result_object roots its own arguments, so replacing it fails no test and no unrooted path could be built.
```
