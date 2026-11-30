---
format: aep.planning-md/3
id: review-result:adversary-usingrun-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit usingrun: the site of an uncaught throw was lost across a clean disposal; bytes stay charged after a generator resumed many times is terminated, with and without using (the arenas'' capacity, older than the unit); corrected'
relations:
- reviews: story:using-declarations-run
revision: 1
---
Adversary pass 1 on the unit usingrun of wave big-4, on impl/usingrun at ff86eef5 (before the correction 597ae1dc), 2026-11-30.
The adversary's own report follows as it was given.

unit: usingrun
verdict: red
cases: executed 11→26, red 2
origin: introduced 1, pre-existing 0, undecided 1
wrote-outside-worktree: <scratch>/wave4/usingrun/adversary-1/ (logs only: run1-8, final-default, cpu-default, cpu-collect, mut-swallow, mut-m1 to mut-m10)
needs-coordinator: no

## 1. Findings

**F1. The restore of the throw site in `DisposeResources` is dead code (introduced, warning).**
- `crates/swell/src/interp/using.rs:109-115`. `dispose_resources_sync` returns `Err(Throw(v))` for a throw completion. The `Ok(_)` arm that does `self.throw_site = pending` therefore never runs for a throw.
- Result: after a clean disposal the uncaught-throw site is not the body's `throw`.
  - Source `function f() {\n  using a = o;\n  throw 1;\n}` with an empty `[Symbol.dispose]` gives site (2,1) where (4,3) is expected. Code: `crates/swell/tests/adversary_using.rs:797`.
  - Five of seven forms fail: a null resource, a clean disposal, a method that calls, an empty method, and a block.
  - The two controls with `try`/`finally` pass.
- Mutant M5 (`let _ = pending;`) leaves all 11 unit tests green, so no unit test sees this path.
- The test is red in default mode and in collect mode.
- Decision 13 is not met for `using`.

**F2. A heap leak after a termination of a generator resumed many times (undecided, warning).**
- `adversary_using.rs:557`, default mode only; green in collect mode.
- Heap after two collections, before the run and after it:
  - 4000 steps: 413468 → 528156.
  - 16000 steps: 413468 → 757532, about 344 KB more.
  - The same run with `using false`: 412728 → 756792, the same growth.
- The leak is not specific to `using`; the scope list is credited. Its origin is undecided: I did not bisect it against `ae6c7cda`, and the unit is not shown to cause it. It is not a using-declarations blocker, but the coordinator should give it a story.

**F3. The termination (HOST-283) behaviour is confirmed.**
- A deterministic host-function interrupt from inside a dispose method runs no further method and enters no handler. The test is `adversary_an_interrupt_from_a_dispose_method_runs_no_further_method`.
- The swallow mutant (`Err(_terminated) => Ok(Flow::Next)`) is killed by it and by the unit's `host_283_...`. The unit's wall-clock test alone also catches it.

**Tail blocker.** None found. A call after the scope stays a tail call; a call inside the scope is not one (`adversary_a_tail_call_after_the_scope_is_a_tail_call_and_inside_it_is_not`, 2000 passes in default mode and 150 in collect mode).

## 2. Cases added (uncommitted)

`crates/swell/tests/adversary_using.rs` is new. `crates/swell/tests/main.rs` has one sorted module line added. The tests:

- `adversary_every_way_out_runs_the_methods_in_order`
- `adversary_completion_values_match_a_block_without_using`
- `adversary_the_declaration_follows_the_draft` (includes a getter that sees the TDZ)
- `adversary_using_still_refuses_its_wrong_places` (I rewrote two wrong syntax cases and dropped two)
- `adversary_a_throw_from_a_deep_stack_leaves_the_frame_consistent`
- `adversary_a_scope_in_an_async_function_disposes_around_the_await`
- `adversary_a_collection_while_the_list_is_off_the_stack_keeps_every_resource`
- `adversary_the_heap_returns_after_every_way_out_of_a_scope`
- `adversary_a_generator_that_yields_many_times_in_a_scope_credits_once`
- `adversary_a_termination_after_many_resumptions_of_a_scope_generator_leaks_nothing` (RED, F2)
- `adversary_a_termination_inside_scopes_credits_their_lists`
- `adversary_a_recursion_of_scopes_ends_in_the_memory_budget_and_credits_every_frame`
- `adversary_a_tail_call_after_the_scope_is_a_tail_call_and_inside_it_is_not`
- `adversary_an_interrupt_from_a_dispose_method_runs_no_further_method`
- `adversary_the_site_of_an_uncaught_throw_survives_a_clean_disposal` (RED, F1)

I deleted my helper scripts `adversary-cpu.sh` and `adversary-mutant.sh`. `git status` shows only the two test paths above.

## 3. Mutants

Run on the unit's 11 tests, my 15 and `swell-compiler` (59). "Mine" below excludes the two cases that are red on the unmutated tree.

| # | Mutant | Unit tests failing | Mine failing | Compiler failing |
|---|---|---|---|---|
| swallow | `Err(_terminated) => Ok(Flow::Next)` | 1 | 1 (interrupt) | 0 |
| M1 | `take_resources(1)` in dispose | 11 | 12 | 0 |
| M2 | `pushed?` before `put_resources` in `AddDisposable` | 0 | 0 | 0 |
| M3 | dispose runs on an empty list | 10 | 10 | 0 |
| M4 | final tag written as `TAG_NORMAL` | 9 | 7 | 0 |
| M5 | `let _ = pending` (the dead restore) | 0 | 0 | 0 |
| M6 | box not charged to `frame.charged` | 0 | 4 | 0 |
| M7 | `holds_using` true for every non-empty body | 0 | 1 | 5 |
| M8 | `Pop` after `finally_dispatch` removed | 3 | 2 | 1 |
| M9 | handler `items` minus one | 9 | 8 | 1 |
| M10 | `AddDisposable` after the store | 0 | 1 | 1 (disassembly table) |

- M2 survives everything. It matters only when `push_vec` fails on the budget, after which the list is lost. I did not build a test for it.
- M5 survives because its path is dead (F1). The F1 test is red whether or not M5 is planted.
- M6, M7 and M10 survive the unit's tests. Mine, or the compiler's disassembly table, kill them. No mutant needs test262 alone.
- M7 as I planted it used non-empty lists, not "every list".
- Every mutant was put back. `git diff` shows no change to implementation files.

## 4. CPU per test

- Default mode: the heaviest is `adversary_the_heap_returns_after_every_way_out_of_a_scope` at 0.596 s user. The tail test is 0.266 s. Nothing is over 5 s.
- Collect mode, before I added `TAIL_PASSES` and `YIELDS`:
  - the tail test took 11.255 s;
  - the generator test took 2.649 s.
- Collect mode, after:
  - 150 tail passes and 20 yields;
  - the collect run's heap test passed in 1.485 s wall.
- The slowest test over 5 s before my reduction was the tail test in collect mode: 11.255 s CPU.

## 5. Commands and results

- `cargo nextest run -p swell --test main using_declarations:: adversary_using::`, default mode, final: 26 run, 24 passed, 2 failed (F1, F2).
- The same in collect mode (`--config .cargo/collect-profile.toml --cargo-profile collect`): 26 run, 25 passed, 1 failed (F1).
- `swell-compiler` on the unmutated tree: 59 passed (seen in the M1 to M6 logs, where the compiler is untouched).
- Mutant runs: logs `mut-*.log`.

## 6. Not attacked

- test262 and `await using` (not compiled yet).
- The unit's own wall-clock HOST-283 test, beyond the interrupt replacement I wrote.
- M2's budget-failure path, and a bisect of F2 against `ae6c7cda`.

## 7. Next

- F1: the restore must run on the `Err(Throw)` arm too.
- F2: needs a story; I recommend a bisect of the leak against `ae6c7cda`.

```findings
- file: crates/swell/src/interp/using.rs
  line: 111
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The throw_site restore sits in the Ok arm of DisposeResources and never runs for a throw completion, so the site of an uncaught throw is lost after a clean disposal (decision 13).'
- file: crates/swell/tests/adversary_using.rs
  line: 557
  category: property
  severity: warning
  verdict: NEEDS-CHANGE
  origin: undecided
  message: 'After a termination, a generator resumed many times leaves heap bytes behind in default mode, with and without using, so the leak is not using-specific and its origin is not decided.'
```
