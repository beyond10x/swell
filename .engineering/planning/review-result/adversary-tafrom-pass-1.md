---
format: aep.planning-md/3
id: review-result:adversary-tafrom-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tafrom: no wrong answer in 25 cases; seven mutants passed the unit''s four tests, the charge of the list was held in one mode, a margin of 2 passed every test; corrected'
relations:
- reviews: story:typed-array-from-and-of
revision: 1
---
Adversary pass 1 on the unit tafrom of wave big-4, on impl/tafrom at b643650b (before the correction 52cf8854), 2026-11-30.
The adversary's own report follows as it was given.

unit: tafrom (story typed-array-from-and-of) at head b643650b, base faebee43
verdict: nothing broken; four notes, all test gaps, no blocker
cases: executed 4→29, red 0
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: yes, the work directory `adversary-1` beside the unit's brief (scripts, logs, copies, `pause-state.md`); nothing in /tmp
needs-coordinator: no. The pool's CPU pressure delayed two jobs but ended nothing.

**1. Diff stat** (`git diff --stat faebee43 HEAD`, the unit's):
```
 crates/swell/src/builtins/typed_array/create.rs  |   5 -
 crates/swell/src/builtins/typed_array/from_of.rs | 280 +++++++++++++++++++++--
 crates/swell/tests/builtins_symbol_values.rs     |   2 +-
 crates/swell/tests/fixtures/realm_places.txt     |   2 +
 crates/swell/tests/main.rs                       |   2 +
 crates/swell/tests/typed_array_from_of.rs        | 177 ++++++++++++++
 taskfiles/collect-mode.yml                       |   2 +-
 7 files changed, 450 insertions(+), 20 deletions(-)
```
In the tree, tracked: only `crates/swell/tests/main.rs` (+2, from `sh taskfiles/test-main.sh write`). Untracked: `crates/swell/tests/adversary_from_of.rs`. `from_of.rs` is `cmp`-equal to HEAD.

**2. Cases added** (25, `crates/swell/tests/adversary_from_of.rs`, uncommitted, fmt-clean, no thread spawn, no unsafe):
- Spec and edges: first steps and sources; iterable order and failures; array-like path; constructors and `of`; TypedArraySetElement edges; other iterables and truthy `done`; shape (`length`, `name`, `prototype`, own keys).
- Nesting:
  - 100 deep through the mapper, `next`, `valueOf`, `of` and an array-like getter (40 deep in collect mode).
  - Inner levels that end early leave the outer stack whole.
  - A `next` that keeps more than 64 slots, two cases (a nested one and a margin case).
  - Past `reentry_depth` the answer is a RangeError, run on a child process with seven eighths of `min_stack_bytes()` (`on_bounded_stack`).
- Memory:
  - Four memory sweeps (array of 10,000; reused-result iterator of 10,000; array-like of 10,000 mapped; `of` with 1,000 items).
  - Four "ways out give the room back" cases: throws, more throws, step budgets, memory budget. They compare `heap_bytes()` after a collection, 20 rounds against 20 more.
  - A default-mode list-charge case: 20,000 values from a reused-result iterator, budget realm + 128 KiB, expects `Terminated(MemoryBudget)`.
- Other:
  - Handles across allocating scripts.
  - An endless generator ends and the agent runs on.
  - Steps linear in n with the pinned slopes.
  - Long inputs end in the step budget.

Case times, nextest wall seconds. CPU seconds were not measured separately, because the brief forbids CPU timing on this host. Wall time is an upper bound on one thread's CPU.
- Default mode: the slowest case is under 0.5 s.
- Collect mode: the slowest case is 0.71 s (`adversary_nested_beyond_the_reentry_limit_is_an_error_not_a_fault`); the rest are under 0.5 s.
- No case is over 5 s.
- The four unit tests alone: default 0.186, 0.035, 0.403 and 0.084 s; collect 0.152, 0.110, 0.039 and 1.405 s (`the_list_from_collects_is_charged_to_the_memory_budget`).

**3. Suite run** (via `cargo nextest run --locked -p swell --test main --test-threads 1 -E 'test(adversary_) | test(typed_array_from_of)' --no-fail-fast`; collect mode adds `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect`):
```
default: Summary [   4.940s] 29 tests run: 29 passed, 2755 skipped
collect: Summary [  10.381s] 29 tests run: 29 passed, 2727 skipped
unit's 4 alone, default: Summary [   0.713s] 4 tests run: 4 passed, 2780 skipped
unit's 4 alone, collect: Summary [   1.712s] 4 tests run: 4 passed, 2752 skipped
cargo fmt --all -- --check: exit 0
part run on the head (3,123 cases, 6,186 runs; `swell-test262 count --runs`, one pool job):
  sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/adv-part/runs.tsv
  passed 3123 bound 3123 B 3012 F 111 R 0   (exit 0; runs.tsv is byte-equal to the unit's .out/test262-part/runs.tsv)
```
The part run needed a copy of the 14 MB checkout part at the tree root, because the pinned checkout is a symlink that leaves the tree. I removed that copy and the `.out/adv-part` directory afterwards.

**4. Judgement findings**
- **No defect in the unit's code.** Every case of the brief's attack list passes in both modes. The memory sweeps ended only in the result, a RangeError or `MemoryBudget`. `heap_bytes()` was equal after 20 and 20 more rounds, for every way out. The agent stayed Alive and the next entry ran.
- **The margin of 64 is a heuristic with no test behind it.**
  - `keep` pushes without reserving, so a `next` that keeps more than 64 values (nested `[1].forEach` 100 deep) can double the kept stack uncharged. The list could then grow into that room.
  - I could not reproduce a bypass. The case `adversary_list_charge_holds_when_next_keeps_more_than_the_margin` ends in `MemoryBudget` for deep 0 and deep 100, in both modes.
  - Margin 2 (mutant h20) survives every test, mine and the unit's, so nothing tests the 64.
  - Uncharged capacity does not show in `heap_bytes()`, so I cannot rule out a bounded bypass by that reading. It is bounded by `reentry_depth` 256 and by `end_kept_room` shrinking back.
- **The unit's four tests leave seven mutants alive.**
  - Mutants: thisArg dropped (m03), mapper at `collect` (m04), null `@@iterator` treated as not callable (m05), `return` called when `next` throws (m07), array-like length read after the target is created (m10), `from.length` 0 (m13) and `of.length` 1 (m14).
  - My cases kill all seven.
- **The unit's list-charge test runs only in collect mode.** Its iterator makes a result object per value, so in default mode garbage ends the run before the charge matters. My default-mode case uses an iterator that reuses one result object. Mutants m17, m18, m19 and h21 (list room not reserved, margin 0, margin 1, first keep's room unreserved) are red only in that case in default mode. In collect mode they are red in the unit's charge test.
- **Two keeps are dead.**
  - `from_of.rs:114` (`keep(method)`, mutant k01) and `from_of.rs:230` (`keep(mapped)`, mutant k03) survive in both modes.
  - Reading: safe points occur only in a callee, where the object is already rooted as `this` or receiver, and no safe point lies between the two conversion calls. This supports the unit's own claim that no test can fail on them. They are harmless.
- **One failure of my own, fixed.** The "beyond `reentry_depth`" case overflowed the test thread's 2 MiB stack at 256 re-entries. That is the contract of `Limits::min_stack_bytes()`, not an engine fault. The case now runs on the promised stack in a child process.
- **A one-off growth of 1,792 bytes** appears between rounds 32 and 62. It shows for any script that runs a generator, with or without `from` (for-of and spread too), and is flat afterwards. It is not from this unit. I raised the warm-up of the ways-out case to absorb it.

**Mutants** (planted in `from_of.rs`, put back each time, `cmp`-equal to HEAD after each batch; names of the unit's tests that fail are given, all else is my cases):

| Mutants | Mode | Result |
|---|---|---|
| m01 mapper gets value only, m02 index off by one, m09 constructor length +1, m11 values reversed, m12 `of` skips last item, m15 `of` constructor without argument, m16 write index off by one | default | red in my cases; m09, m12, m15 and m16 are also red in the unit's `from_keeps_…` test |
| m06 iterable path without iterator, m08 constructor without argument | default | red in my cases and in the unit's other tests |
| m03, m04, m05, m07, m10, m13, m14 | default | red only in my cases |
| m17, m18, m19, h18, h19, h21 (list charge and margin) | default | red only in my default-mode charge case |
| h20 margin 2 | default | survives |
| k01 method not kept, k03 mapped not kept | default and collect | survive (dead keeps) |
| k02 list value not kept | collect | red in 5 tests: three mine, two of the unit's |
| k04 array-like target not kept, k07 iterable target not kept, k08 array-like object not kept | collect | red in my handles case and in the unit's `from_keeps_…` test |
| k05, k06 `next` not kept, k09 `of` target not kept | collect | red only in the unit's `from_keeps_…` test |
| m17, m19 | collect | red only in the unit's charge test |

No mutant needs a part run to be caught. The mutant runs predate my last trims of three cases (the sweep points, the ways-out rounds and the nesting depth in collect mode). Those trims touch no case that a mutant above depends on for its red.

**5. What I attacked and could not break**
- Spec clauses of `from`/`of` (23.2.2.1 and 23.2.2.2):
  - Order of the `this` check, the mapper check and `@@iterator` lookup, and iterator close on every abrupt exit.
  - The array-like and iterable paths, the mapper's `this` and arguments, and the constructor called with the length.
  - TypedArraySetElement edges: detached and resized buffers, BigInt against Number, conversion throws, and Proxy and getter sources.
  - Other realms, species, and a subclass constructor that returns a non-typed-array.
- Faults reachable from scripts:
  - Nesting through every callback route, up to and past `reentry_depth`.
  - Endless generators and long inputs (65,536 items for `of`).
  - Memory budgets at 9 points in default mode and 1 or 2 in collect mode.
- Handles under collection at every safe point, and heap drift over repeated failures.
- Step formulas: array-like 2 per element, iterable 5 per element, `of` 1 per element, plus the constant 1 from buffer allocation at n≥1.
- Shape: `from.length` 1, `of.length` 0, property attributes, no `prototype`, not a constructor, `Int8Array.from === %TypedArray%.from`.
- Not tested:
  - `.fill` and `%TypedArray%.prototype.toString` are not implemented in the engine, so my cases write values by index and join manually.
  - No second-realm helper was found, so the cross-realm constructor case is not covered.

**6. Paths written outside the worktree:** only the work directory `adversary-1` beside the unit's brief, in the session scratch directory. It holds scripts, logs, copies of the unit's and my files, and `pause-state.md`. Nothing in /tmp and nothing under `.engineering/`.

```findings
- file: crates/swell/tests/typed_array_from_of.rs
  line: 22
  category: tests
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The four unit tests leave seven mutants alive (thisArg dropped, mapper at collect, null @@iterator, return called when next throws, array-like length read after the target, from.length 0, of.length 1); the adversary_ cases kill all seven.'
- file: crates/swell/tests/typed_array_from_of.rs
  line: 96
  category: tests
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The list-charge test needs collect mode because its iterator makes garbage per value; a reused-result iterator holds the charge in default mode (adversary_default_mode_list_charge_with_an_iterator_that_makes_no_garbage kills margin 0, margin 1 and an unreserved room there).'
- file: crates/swell/src/builtins/typed_array/from_of.rs
  line: 41
  category: tests
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'LIST_MARGIN 64 is a heuristic: mutant margin 2 survives every test, and a next that keeps more than 64 slots could double the kept stack uncharged in principle; I could not show a bypass.'
- file: crates/swell/src/builtins/typed_array/from_of.rs
  line: 114
  category: tests
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The keeps of the iterator method (line 114) and of the mapped value (line 230) are dead: removing either survives both modes because the object is rooted as the receiver at every safe point; harmless.'
```
