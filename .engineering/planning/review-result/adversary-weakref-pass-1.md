---
format: aep.planning-md/3
id: review-result:adversary-weakref-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit weakref: a checkpoint made by a host function inside a running script cleared the kept list; four mutants passed the unit''s tests; corrected'
relations:
- reviews: story:weak-ref-and-kept-objects
revision: 1
---
Adversary pass 1 on the unit weakref of wave big-4, on impl/weakref at 0809754e (before the correction aff8d5b8), 2026-11-30.
The adversary's own report follows as it was given.

```
unit:                     weakref @ 0809754e (impl/weakref, base 88b4acdf)
verdict:                  1 CONFIRMED (warning) and 4 mutant gaps (note); no blocker
cases:                    executed 76 (+2 runner) -> 91 (+3 runner); red 1
origin:                   introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree:   <scratch>/wave4/weakref/adversary-1/ only
needs-coordinator:        no
```

## git diff --stat

```
 crates/swell/tests/main.rs  |  2 ++
 crates/test262/tests/run.rs | 20 ++++++++++++++++++++
 2 files changed, 22 insertions(+)
```

Untracked, all `adversary_*` or fixtures for them:
- `crates/swell/tests/adversary_weak_ref.rs`
- `crates/test262/tests/fixtures/gc/test/language/gc/adversary-gc-inside-a-job.js`
- `crates/test262/tests/fixtures/gc/harness/doneprintHandle.js`

Nothing under `src/` changed. `git status --short` shows only these five paths.

## Cases added

Host functions in `adversary_weak_ref.rs`: `gcNow`, `cpNow`, `gcSpend`, `gcThrow`, `nothing`. Times are default mode / collect mode.

| Test | Result |
|---|---|
| `adversary_clearing_matrix` (WeakMap values, self-reference, WeakRef of WeakRef, two refs to one target) | green, 0.4 s / 0.4 s |
| `adversary_holders_and_symbols` (closure, bound function, generator, reaction, Proxy target and handler, private field, Symbol keys and values, well-known Symbols, `Symbol.for` TypeError) | green, 0.8 s / 0.8 s |
| `adversary_arguments_object_keeps_its_target` | green |
| `adversary_a_collection_inside_the_construction_keeps_the_target` | green |
| `adversary_a_checkpoint_inside_a_running_script_does_not_clear_the_kept_list` | **RED** in both modes |
| `adversary_a_checkpoint_inside_a_job_does_not_clear_the_kept_list` | green |
| `adversary_a_memory_budget_termination_leaves_the_kept_list` | green, 0.5 s |
| `adversary_memory_budget_sweep_returns_the_counter` | green, 4.0 s in collect mode (rooms 24 to 161 KiB by default, 12 KiB in collect mode) |
| `adversary_step_budget_sweep_returns_the_counter` | green, 0.6 s |
| `adversary_an_unreachable_weak_ref_is_swept_and_its_slots_are_reused` | green, 0.8 s in collect mode |
| `adversary_a_request_is_served_once_and_not_lost` | green |
| `adversary_a_request_costs_no_step` | green |
| `adversary_constructor_and_prototype` | green |
| `adversary_another_realm` | green |
| `adversary_determinism_with_requests` | green |
| runner: `adversary_a_collection_asked_for_inside_a_job_keeps_its_targets` | green |

The memory sweep in collect mode takes 4.0 s, over 2 s but under the 60 s bound. It is named here as the brief asks for any test over 5 s. No other case ran longer than 1 s.

The red case:
```
adversary_weak_ref.rs:75:5: wr.deref(); t = undefined; cpNow(); gcNow(); wr.deref() !== undefined
  left: Normal("false")   right: Normal("true")
```

## Commands and results

Every command ran through the pool with `SLOT_TIMEOUT=30m`, one at a time.

- `cargo nextest run --locked -p swell --test main --test-threads 1 -E 'test(/^adversary_weak_ref::/)'`
  - `15 tests run: 14 passed, 1 failed`
- The same with `--features collect-every-safe-point`
  - `15 tests run: 14 passed, 1 failed` (the same case)
  - After the room fix, the memory sweep alone ran `1 passed`.
- The six named suites, default mode: `76 tests run: 76 passed` (9.9 s).
- The six named suites with `collect-every-safe-point`: `76 tests run: 76 passed` (29.6 s).
  - Slowest test: `determinism::host_133...`, 3.8 s.
- `cargo nextest run -p swell-test262`, the unit's 2 runner tests plus mine: `3 tests run: 3 passed`.
- The 15 test262 cases that carry `host-gc-required` (all in `staging/sm`), run as the unit ran its part:
  - All 15 runs complete with exit 0 and no EngineFault.
  - Every case that needs no `ArrayBuffer` or `Uint8Array` Passed.
  - 8 runs failed only with `ArrayBuffer` or `Uint8Array` not defined.
- Mutants: 7 planted one at a time against `builtins_weak_ref::` plus my cases, each restored (`mm-after.status` shows no source change).

## Findings

1. **A checkpoint made by a host function inside a running script clears the kept list.** (warning, CONFIRMED, introduced)
   - Where: `crates/swell/src/host/mod.rs:1367` and `crates/swell/src/host/jobs.rs:345`.
   - `perform_microtask_checkpoint` returns early only when `checkpointing || evaluating`. `evaluating` is set only during module evaluation.
   - So during a script entry the full loop runs and `clear_kept_objects()` drops the list mid-script.
   - After `wr.deref(); t = undefined; cpNow(); gcNow();` the next `wr.deref()` answers `undefined`.
   - The comment at `jobs.rs` says a checkpoint inside a running checkpoint or evaluation returns early. That is untrue for a script entry.
   - `host-interface.md` (~1194) says the checkpoint performs ClearKeptObjects, but the spec only clears at a job's end, not during synchronous code.
   - Reach: only an embedder host function that calls this public API. Nothing in the repository calls it, the test262 runner included.
   - Case: `adversary_a_checkpoint_inside_a_running_script_does_not_clear_the_kept_list`.

2. **Mutant `nested` survives the unit's tests.** (note, introduced)
   - Clearing the list at the early-return nested checkpoint passes every `builtins_weak_ref` test.
   - Only my `adversary_a_checkpoint_inside_a_job_does_not_clear_the_kept_list` kills it.

3. **Mutant `protofirst` survives the unit's tests.** (note, introduced)
   - Reading the prototype before the target check passes the unit's tests.
   - Only my `adversary_constructor_and_prototype` kills it (`prim:TypeError`, `obj:RangeError`).

4. **Mutant `regsym` survives the unit's WeakRef tests.** (note, introduced)
   - Removing the registered-Symbol refusal passes `builtins_weak_ref`.
   - `builtins_weak_collections` covers the shared `weak_key`, but the unit has no WeakRef-specific test.
   - My `adversary_holders_and_symbols` kills it.

5. **Mutant `linger` survives both suites.** (note, introduced)
   - Not clearing `collect_requested` at the safe point makes every safe point collect until the entry ends, because `end_entry` clears the flag.
   - The effect is cost only. No collection counter is exposed to test it.

Killed by the unit's tests and mine: `afterterm`, `nocredit`, `noend`.

Not plantable or equivalent: `deref` adding to the list for an already-cleared target (nothing to add). `clear_unmarked` before the ephemeron fixpoint (it runs structurally after the whole `mark_phase`).

## What I did not attack

- A module namespace as a holder.
- `Interrupted` termination.
- The CPU cost of `deref` with a very large kept list.
- A collection request made from the collection hook.
- A host that never runs a checkpoint, where the list persists. This looks like a design choice.
- The runner makes at most one checkpoint per case, so a "release, then request" order within one case cannot be tested there.

## Paths written outside the worktree

- `<scratch>/wave4/weakref/adversary-1/`: logs, `mutants.sh`, `step_a3.sh`, `step_b.sh`, `step_gc15.sh`, `gc-cases.txt`.
- Inside the worktree and gitignored: `.out/adversary-gc/` (part copy and `runs.tsv` of the 15 gc cases).

```findings
- file: crates/swell/src/host/mod.rs
  line: 1367
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'ClearKeptObjects runs at a Cx::perform_microtask_checkpoint made by a host function inside a running script, so a dereferenced target is cleared before the script ends; the comment at jobs.rs:345 says evaluation is excluded but only module evaluation is (evaluating). Case adversary_a_checkpoint_inside_a_running_script_does_not_clear_the_kept_list: left Normal("false"), right Normal("true")'
- file: crates/swell/tests/builtins_weak_ref.rs
  line: 1
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No unit test catches a kept list cleared at the early-return nested checkpoint inside a job (mutant nested); adversary_a_checkpoint_inside_a_job_does_not_clear_the_kept_list does'
- file: crates/swell/tests/builtins_weak_ref.rs
  line: 1
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No unit test catches the prototype read before the target check (mutant protofirst); adversary_constructor_and_prototype does'
- file: crates/swell/tests/builtins_weak_ref.rs
  line: 1
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No WeakRef test for the registered-Symbol TypeError (mutant regsym); only builtins_weak_collections covers the shared weak_key; adversary_holders_and_symbols does'
- file: crates/swell/src/host/agent.rs
  line: 1
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'A collect_requested flag not cleared at the safe point (mutant linger) survives every suite; the effect is only a collection at every safe point until the entry ends, and no collection counter is exposed to test it'
```
