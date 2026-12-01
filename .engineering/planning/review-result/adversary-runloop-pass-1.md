---
format: aep.planning-md/3
id: review-result:adversary-runloop-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit runloop: no box left unfreed, freed twice or credited twice; green, three notes'
relations:
- reviews: story:the-run-loop-runs-no-more-instructions-than-before-the-waves-merges
revision: 1
---
unit: runloop (the-run-loop-runs-no-more-instructions-than-before-the-waves-merges), adversary pass 1
verdict: green
cases: executed 3479→3539, red 0
origin: introduced 0, pre-existing 0, undecided 0
wrote-outside-worktree: the work directory of the pass (logs, `mutant.sh`)
needs-coordinator: no

I found no box left unfreed, freed twice, or credited twice or not at all after the three commits. Nothing is red at head, and every planted mutant was killed except the equivalent ones named below.

## 1. Where each box is freed

| Way out | Where | Enumerator / Iterator / Resources |
|---|---|---|
| Truncation (handler entry, `drop_entries`, `yield_return`) | `interp/mod.rs:462-483`: pop loop 470-477, `drop(entry)` at 475, `entry_held_bytes` at 474, `frame.charged` cut and `credit(held)` at 479-481 | all three: dropped, bytes counted and credited once |
| Replacement (`Agent::replace` → `replace_entries`) | `interp/dispatch.rs:330-382`: boxes above the lowest are popped and dropped at 338-343. A box that is the lowest is dropped by the overwrite `*lowest = Entry::Value(value)` at 355-358 with its bytes added to `held` first. Credit at 369-371 | all three, same accounting |
| `Pop` | `interp/dispatch.rs:400-417` (`drop_top`, unchanged by the unit): `drop(entry)` at 406, credit at 417 | all three |
| Plain loop (`Pop`, `StrictEq`/`StrictNotEq`/relational, `JumpIf*`, `PutIndex`) | `interp/plain.rs:102-107` (`discard_top`), 112-118 (`overwrite_value`), call sites 248, 308/310, 318, 359-362 | never reached with a box: each site first matches `Entry::Value` on every entry it removes or overwrites. A non-value would still go to `drop(other)` |
| Frame dropped whole (throw, termination, `replace_frame`) | `interp/mod.rs:257-262` (`pop_frame`) and 362-367 (`drop_frames`): `credit(frame.charged)`, which includes the box bytes. The `Vec<Entry>` drop frees the boxes | all three; no per-entry credit, none double |
| Suspended generator dropped or resumed | `interp/suspend.rs:45-49` (`CreditGuard::drop`), guard built at 89-92 from `frame.charged`, zeroed on resume at 55-58, `release_suspended_frame` at 103-106 | all three, credited once through `frame.charged` |

- **Skipped drops:** the drop is skipped only for `Entry::Value`, which holds no box. No box variant skips it.
- **Forbidden leaks:** the crate is `#![forbid(unsafe_code)]`. A grep of `crates/swell/src` finds one `core::mem::forget`, at `ops/operators.rs:213`, a root added by an operator, not on these paths. There is no `ManuallyDrop` and no `Box::leak`.

## 2. Cases

All are in `crates/swell/tests/adversary_boxes.rs` (uncommitted; a registering line in `crates/swell/tests/main.rs`). There are 56 case tests plus `adversary_probe_dropped`.

- **Rounds and sites:** `using` (normal, throw, return, labelled break and continue, overwrite under it, `switch`, `try`/`finally`); `for-in` and `for-of` (normal, break, labelled continue, return, throw, expression statements above the box, destructuring with a throwing target); the same nested three deep; sync and async generators suspended in each, closed with `return()`, thrown into, run to done, or dropped; `await using` and `for await` variants.
- **Round counts:** 10,000 where cheap, 1,500 for the nested and async ones. Collect mode uses 12, 4 and 3.
- **What each case asserts:**
  - Script side: LIFO order and count of the disposers, and the count of iterator `return` calls against the early exits.
  - Host side: `heap_bytes` and `live_bytes` equal after one round and after many. A leg of 100 rounds (6 in collect mode) is run first, because a double credit saturates the charge at zero over 10,000 rounds. Only the 100-round leg catches it.
- **Result at head:**
  - Default mode: 60 passed.
  - Collect mode: 56 passed with the depth cases left out, because they take about 50 s there. The four depth cases ran in collect mode in an earlier pass and passed, with room cut to 48 KiB.

## 3. Budget and depth

- **Budget:** `adversary_budget_{using,forin,forof,overwrite}` run 10,000 rounds under a limit equal to the probe's base plus the setup's parse room plus 4 KiB. They end normally on base and head. A missing credit would end in `MemoryBudget`.
- **Depth:** a recursion that holds every scope open ends in `MemoryBudget` at the same depth on base `552cbd70` and on head `fea250a7`, with the same room and an equal base reading:

| Recursion | Depth on base | Depth on head |
|---|---|---|
| `using` | 607 | 607 |
| `for-in` | 3563 | 3563 |
| `for-of` | 580 | 580 |
| `for-in` > `for-of` > `using` | 255 | 255 |

- **Not read in collect mode:** the room was 48 KiB there, so its depths are not comparable with the default-mode ones above.

## 4. `replace_entries` with a lowest entry that is no value

- **Reachable:** only the name-reference instructions reach a non-value lowest, for example `PutNameRef` (`dispatch.rs:1471`, `replace(2, …)` over `[Reference, value]`). That entry holds no bytes, so `entry_held_bytes` returns 0.
- **Not reachable:** an `Enumerator`, `Iterator` or `Resources` as the lowest. Every other call site reads its operands through `peek_value`, `operands` or `charged_arguments` first, and each of those faults on a non-value. Only some of the sites were read line by line, and the instruction set was not enumerated. I could write no script case for it.
- **Other differences:** the change to `replace_entries(0)` is INFEASIBLE through a script (finding 2). I looked for no other behaviour difference.

## 5. Mutants

Each ran against the suite's filter in both modes. "Unit" means a test that existed before my cases. The filter reads 284 tests in default mode and 260 in collect mode.

| Mutant | Default mode | Collect mode |
|---|---|---|
| (a) no credit in `truncate_stack` | killed: 6 unit tests (`using_scope_exits::the_heap_returns_after_every_way_out_of_a_scope`, `await_using_declarations::the_heap_returns_after_every_way_out_of_an_await_using_scope`, `using_declarations::a_loop_of_using_scopes_credits_the_list_at_every_exit`, `using_scope_exits::a_generator_that_yields_many_times_in_a_scope_credits_once`, `proxy_shape_traps::for_in_ends_at_a_revoked_proxy_and_at_a_cycle_of_trap_answers_and_gives_back_its_bytes`, `ops::objects::tests::every_exit_of_a_for_in_credits_its_key_list::throw_caught_outside_the_loop`), plus 16 of my cases | killed: the same 6, plus 17 of mine |
| (b) credit twice | killed: the same 6, plus 14 of mine at first and 16 of mine after the 100-round leg was added | killed: the same 6, plus 17 of mine |
| (c) skip `entry_held_bytes(lowest)` | killed by one unit test, `interp::loop_tests::a_replace_of_none_one_and_several_entries_credits_what_the_removed_ones_held`, which calls `replace_entries` directly; none of my cases fail | same |
| (d) pops one entry too few | killed: 182 unit tests, plus 56 of mine | killed: 164 unit tests, plus 59 of mine |
| (e) `discard_top` once in `PutIndex` | killed: 9 `interp::plain::tests::*` unit tests (for example `puts_at_keys_and_chains_at_every_step`, `the_entry_by_kind_at_every_step`), plus 5 of mine (`u_overwrite`, `a_overwrite`, `fi_expr`, `fo_expr`, `budget_overwrite`) | no test fails: the plain loop is not entered when a collection is asked at every safe point, so the mutant is dead code there |

The collect-mode runs of mutants (a), (b), (c) and (e) each also show `adversary_probe_dropped` timing out. That is my probe, which the final runs leave out.

## Findings

1. A box as the lowest entry of `replace_entries` is not reachable from compiled code: `dispatch.rs:355`. Mutant (c) is killed only by the unit's direct test. The attack is INFEASIBLE; origin introduced, as the arm is new.
2. `replace_entries(0, …)` now answers a fault where it used to return `Ok` with nothing done: `dispatch.rs:330`. `replace` sends count 0 to `push_operand` (`dispatch.rs:300-306`) and nothing else calls it, so it is unreachable. INFEASIBLE; origin introduced.
3. A double credit in `truncate_stack` is invisible to a 10,000-round heap comparison once the credit exceeds the base charge, because `credit` saturates at 0 (`heap/accounting.rs:373`). This is a limit of my case design, not of the unit's code, and I closed it with the 100-round leg. INFEASIBLE; origin pre-existing.

Commands (build is `cargo`, `SLOT_TIMEOUT=30m`, `-p swell --locked`):

| Command | Result |
|---|---|
| `cargo nextest run … -E 'test(adversary_) & !test(adversary_probe)'`, final run | `60 tests run: 60 passed, 3483 skipped`, exit 0 |
| same with `--features collect-every-safe-point`, depth cases left out | `56 tests run: 56 passed, 3431 skipped`, exit 0 |
| earlier collect-mode run with the depth cases | passed, `adversary_depth_forin` 54 s, `adversary_depth_forof` 48 s |
| base depth and budget run (three interp files temporarily set to `552cbd70`, then restored with `git checkout fea250a7`) | `8 tests run: 8 passed` |
| ten mutant runs through `adversary-1/mutant.sh` | results in the table above |
| extra (b) re-runs | default: `22 failed`; collect: `22 failed, 1 timed out` |

I did not run the whole workspace, the full test262 run, a benchmark, or a valgrind run.

Over the test budget: several of my cases showed 5 to 9 s of wall time under 20-way parallelism, for example `adversary_fo_label` at 9.2 s. Whole default run: 60 tests in 10.7 s. I took no CPU timing, so the 1.5 s bound is neither proven nor refuted. The collect-mode depth cases are the slowest. If any of these are kept, cut the round counts first.

Not attacked:
- The async `Resources` progress across awaits (`DisposeAsyncNext`/`DisposeAsyncResume`) beyond the cases above.
- Modules and workers.
- Cross-realm frames.
- Every `replace(...)` call site individually (item 4 reads a pattern).
- `bury`/`nip`, which pop and re-push entries and are untouched by the unit.

Case file: `crates/swell/tests/adversary_boxes.rs`, registered in `crates/swell/tests/main.rs`. Logs are in the work directory of the pass.

```findings
- file: crates/swell/src/interp/dispatch.rs
  line: 355
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: No instruction reaches replace_entries with an Enumerator, Iterator or Resources as the lowest entry, so mutant (c) is killed only by the unit's direct test loop_tests::a_replace_of_none_one_and_several_entries_credits_what_the_removed_ones_held and by no script.
- file: crates/swell/src/interp/dispatch.rs
  line: 330
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: replace_entries with count 0 now faults where it used to be an Ok no-op, but replace() sends count 0 to push_operand and nothing else calls it.
- file: crates/swell/src/heap/accounting.rs
  line: 373
  category: property
  severity: note
  verdict: INFEASIBLE
  origin: pre-existing
  message: credit saturates at zero, so a heap_bytes comparison over 10,000 rounds hides a double credit larger than the base charge, and the adversary cases compare a 100-round leg as well.
```
