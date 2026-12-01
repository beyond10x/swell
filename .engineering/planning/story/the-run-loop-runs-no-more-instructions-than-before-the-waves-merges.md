---
format: aep.planning-md/3
id: story:the-run-loop-runs-no-more-instructions-than-before-the-waves-merges
kind: story
status: active
title: The run loop runs no more instructions than before the merges of the wave
summary: The wave head runs 1.8 to 4.6 % more instructions than a commit 43 engine merges before it; three merges add them in the run loop (the operand stack entries of using, the dispatch that left the inlined form, the typed array test of indexed access). The loop is brought back to within 1 %.
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T00:25:18Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-12-01T00:25:19Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The head of wave big-4 runs more instructions than `edc4ae6c`, a commit of the same wave 43
engine merges before it. One process per script under `valgrind --tool=cachegrind
--cache-sim=no` on the build node, the figure "I refs", 2026-12-01, release build of the
shell (`cargo build --release --locked -p swell-cli`):

| script | `edc4ae6c` | `0b3104b7` (the engine of the wave head) | more |
|---|---|---|---|
| are-we-fast-yet Towers | 8,462,896,439 | 8,848,441,425 | 4.56 % |
| are-we-fast-yet Bounce | 10,285,662,347 | 10,602,203,782 | 3.08 % |
| are-we-fast-yet Richards | 26,220,338,911 | 27,007,473,723 | 3.00 % |
| bench-v8 Richards | 9,947,565,585 | 10,241,116,725 | 2.95 % |
| bench-v8 DeltaBlue | 15,065,007,828 | 15,339,309,992 | 1.82 % |

The timed rows of the benchmark node read +5.8 % (bench-v8) and +8.4 % (are-we-fast-yet)
for `59831bb4` against `edc4ae6c` the night before.

A scan of are-we-fast-yet Towers over the 43 merges reads these steps (each against the
merge before it; a merge not named here moves the count by less than 0.3 %):

- `3efb58d3` (`WeakRef`) +2.96 %, and `67d0e132` (`FinalizationRegistry`) -3.02 %:
  `Agent::safe_point` is a function of its own in the 13 binaries between and inlined
  before and after. At `67d0e132` the count is 0.43 % under that of `edc4ae6c`.
- `65833d94` (the run of `using`) +2.57 %. The merge adds the variant
  `Entry::Resources(Box<DisposalScope>)` to the entries of the operand stack
  (`interp/frame.rs`), one arm to `held_bytes` (`interp/dispatch.rs`, `interp/mod.rs`) and
  three instructions; in its binary `Agent::truncate_stack` (419 bytes) is a function of
  its own and was inlined before.
- `7345fcf3` (the hoisting of block functions) +1.71 %. `Agent::run` shrinks from 68,283
  to 12,915 bytes: the dispatch left the inlined form of the loop, and `get_index`,
  `put_index`, `get_global`, `put_name_value`, `negate`, `bit_not`, `case_jump`,
  `instance_of`, `typeof_global`, `for_in_next` and others are functions of their own
  from there to the head. The merge changes 7 lines of `interp/dispatch.rs`, 104 of
  `interp/mod.rs` and adds 187 to `interp/frame.rs`.
- `5048c8ca` (the typed array ground) +1.59 %. `typed_array_get_element`,
  `typed_array_set_element`, `is_valid_integer_index` and
  `canonical_numeric_index_string` are new functions of the shell's instance: the reads
  and writes by index gained the test for a typed array.
- Merges that take and give back about 1 %: `1eefdf1a` -1.05 %, `59fbc60e` +1.25 %,
  `58202b3c` -1.36 %, `978b97bd` +1.42 %, `1820d214` -1.13 %; and under 1 %: `85dd6f71`
  +0.65 %, `c9f6ae73` -0.76 %, `144269bd` +0.73 %, `bcff0e8e` -0.89 %, `9c4d7922` -0.49 %,
  `485fa92c` +0.45 %, `9c7d4c75` -0.39 %. A reading, not measured: the compiler's choice
  of what it inlines moves with the size of the crate.

The unit `safepoint` of the wave is merged: it removed one flag read of the safe point
(0.3 % of the instructions at the head).

## Domain relations

- None new.

## Change

Failing check first: the tree holds no check of a count of instructions (the story
`the-gate-holds-the-instruction-count-of-two-short-scripts` brings it). The unit reads the
five counts on its base with the coordinator's script before any edit and names them in its
report; they are the red reading.

The run loop of the shell's instance runs, on each of the five scripts, at most 1 % more
instructions than at `edc4ae6c`. The unit finds, for each step above, the lines that add
the instructions, with a count before and after each edit, and takes them back without
changing an answer of the engine:

- the dispatch and the handlers of the instructions the five scripts run most are part of
  the loop again, by a form that does not move with the size of the crate (an `#[inline]`
  or `#[inline(always)]` on the path, or a split of the cold arms into functions marked
  `#[inline(never)]` or `#[cold]`, as the file already does for some);
- a pop or a truncation of the operand stack that holds values alone runs no drop of a
  variant it cannot hold, and `held_bytes` is not run where the truncated entries are
  values;
- a read or a write by index of an ordinary object or an Array pays one test for the typed
  array, not a call.

These are readings of the symbols, not of the counts: where a count does not confirm one,
the unit says so and follows the count. An edit that does not lower a count is taken back.

Bounds the change keeps: `#![forbid(unsafe_code)]`; the frame of the run loop on the native
stack does not grow past what the stack tests allow (`AGENTS.md` names the lanes that read
it; the comments of `interp/dispatch.rs` say which functions are kept out of line for the
frame); the step and memory charges are unchanged, so the determinism corpus and the tests
that read steps read the same figures.

Out of scope: the collector, the compiler's output (no new instruction, no change of the
bytecode), the benchmark files, `AGENTS.md`, `CHANGELOG.md`, `docs/`, a count in the gate.

## Acceptance

The coordinator's count script, run by the unit on the build node on its head, reads for
each of the five scripts at most 1.01 times the count of `edc4ae6c` in the table above;
the report holds the five counts of the base and of the head, and per edit the script it
was read on and the count before and after. Where a script stays above the bound the
report names the remaining difference and the lines that cause it, and the coordinator
decides. `cargo nextest run -p swell --locked` passes in the default mode and with the
feature `collect-every-safe-point` for the tests of the interpreter, of the stack depth
and of `determinism::`; `cargo clippy -p swell --all-targets --locked -- -D warnings` and
`cargo fmt --all -- --check` exit 0; `sh taskfiles/test-main.sh check` exits 0; `task
libm-check` exits 0. `task test262` on the head prints the 22 slice lines of the design
with no run that passed on the base failing.

## As delivered

Delivered on 2026-12-01 by the unit `runloop` (`impl/runloop`: `8b79f0d8`, `ec366596` and
`fea250a7`, on the base `552cbd70`), read by the coordinator.

- The five scripts run at most 0.29 % more instructions than at `edc4ae6c`, four of them
  fewer: are-we-fast-yet Towers +0.29 %, Richards -0.82 %, Bounce -1.42 %; bench-v8
  Richards -1.13 %, DeltaBlue -1.67 %. On the base they ran 1.82 to 4.56 % more.
- One cause carried the bound: the drop of an entry of the operand stack is a function of
  its own since three variants hold a box, and it was called for every value that left
  the stack. `Agent::truncate_stack`, `Agent::replace_entries` and the plain loop now take
  a value off, or write over one, with no such call.
- The two other steps of the story's scan are not touched: the dispatch is a function of
  its own (`Agent::run` is about 13,000 bytes), and the reads and writes by index call the
  typed array test.
- No answer, no charge of steps or bytes and no frame of the native stack moves: 3,479
  tests pass in the default mode, the full run of test262 reads the base's outcome for
  every one of its 85,556 runs, the stack tests pass in both profiles.
- The story names no test and the unit adds none: the count is held by the gate step of
  `story:the-gate-holds-the-instruction-count-of-two-short-scripts` once it is built.
- One adversary pass, asked for by the session that decides for the operator, looked for a
  box of an entry left unfreed, freed twice, or credited twice or not at all: green, three
  notes, each infeasible. The drop is skipped only for an entry that is a value, which
  holds no box (`interp/mod.rs` `truncate_stack`, `interp/dispatch.rs` `replace_entries`,
  `interp/plain.rs` `discard_top` and `overwrite_value`). Five planted mutants fail tests
  that existed before the unit: a missing or a double credit fails six, among them
  `using_scope_exits::the_heap_returns_after_every_way_out_of_a_scope`. The recursion
  that holds every scope open ends in `MemoryBudget` at the same depth on the base and on
  the head. The 60 cases of the pass are not committed: several run 5 to 9 s, over the
  bound of a test, and the existing tests fail every mutant.
- One memory check on the build node: the release shell of `c13e7cf9` under valgrind's
  memcheck over a script that leaves a `using` scope in 15 ways, 100,000 times each
  (1,900,000 disposer calls, counted by the script). Definitely, indirectly and possibly
  lost: 0 bytes. 39,606,360 allocations, 39,606,358 frees; 548 bytes in 2 blocks are in
  use at exit, the same as after 1,000 rounds. The shell built before the unit reads the
  same 402,360 allocations and 402,358 frees at 1,000 rounds.
