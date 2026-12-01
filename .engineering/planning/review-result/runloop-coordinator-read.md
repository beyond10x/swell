---
format: aep.planning-md/3
id: review-result:runloop-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit runloop: the operand stack drops a value without a call, five counts within the bound, ready to merge'
relations:
- reviews: story:the-run-loop-runs-no-more-instructions-than-before-the-waves-merges
revision: 1
---
Coordinator's read of the unit `runloop`
(`story:the-run-loop-runs-no-more-instructions-than-before-the-waves-merges`, wave big-4),
2026-12-01. Verdict: ready to merge into the wave branch.

What the unit is. Three commits on `impl/runloop`, cut at `552cbd70`, in
`crates/swell/src/interp/` (`mod.rs`, `dispatch.rs`, `plain.rs`; 93 lines added, 35
removed):

- `8b79f0d8`: `Agent::truncate_stack` pops from the top in one pass; an entry that is a
  value leaves with no drop of an entry and no look at the bytes it holds. A helper,
  `entry_held_bytes`, is shared with `held_bytes`.
- `ec366596`: `Agent::replace_entries` pops values the same way and overwrites the lowest
  entry in place when it is a value.
- `fea250a7`: the plain loop takes a value off the stack and writes over one through two
  helpers, `discard_top` and `overwrite_value`.

The cause the unit found. Since the merge `65833d94` three variants of the operand stack's
entry hold a box, and the drop of an entry is a function of its own in the binary (about
120 bytes). Every pop and every overwrite of an entry called it, for a plain value too.
The story named this step first and named two more (the dispatch that left the inlined
form, the typed array test of indexed access); the unit did not touch those, since the
bound was met.

The counts (`I refs`, one process per script, build node, the coordinator's script):

| script | `edc4ae6c` | base `552cbd70` | head `fea250a7` | head against `edc4ae6c` |
|---|---|---|---|---|
| are-we-fast-yet Towers | 8,462,896,439 | 8,848,441,454 | 8,487,539,348 | +0.29 % |
| bench-v8 Richards | 9,947,565,585 | 10,241,116,754 | 9,834,671,335 | -1.13 % |
| are-we-fast-yet Bounce | 10,285,662,347 | 10,602,203,440 | 10,139,767,347 | -1.42 % |
| bench-v8 DeltaBlue | 15,065,007,828 | 15,339,310,021 | 14,812,729,268 | -1.67 % |
| are-we-fast-yet Richards | 26,220,338,911 | 27,007,473,378 | 26,005,406,230 | -0.82 % |

Per edit on Towers and bench-v8 Richards: `8b79f0d8` -0.21 % and 0.00 %, `ec366596`
-3.2 % and -3.7 %, `fea250a7` -0.68 % and -0.29 %. The rows are in the coordinator's log
of the counts; no edit was taken back.

The unit's checks, as it reports them on the head: `cargo nextest run -p swell --locked`
3,479 passed in the default mode; with a collection at every safe point 330 passed (the
tests of the interpreter, of `determinism`, of the stack and of `ops`); `task
test-stack-profiles` 7 passed in the release profile and 7 in stack-debug; clippy, `cargo
fmt`, `test-main.sh check` and `task libm-check` exit 0; `task test262` prints `22 slice
lines equal the design` and every one of the 85,556 runs has the outcome of the base run.

Read by the coordinator: the report, the rows of the counts, and the diff line by line.

- `replace_entries` is reached with a count of one or more (`Agent::replace` pushes for a
  count of 0), so the new `None` for a missing lowest entry is the old fault.
- The entries now leave from the top down, where the old code overwrote the lowest first
  and `Vec::truncate` dropped from the bottom up. The drop of an entry frees memory and
  runs nothing a script sees.
- The bytes an entry holds leave the frame's charge and are credited as before; the two
  writes are skipped when the sum is 0.
- In the plain loop the two pops stand where the stack was truncated to the object's
  place: the three entries above it were read as values just before.

No adversary pass: the change moves no answer and no charge, the full run of test262 reads
the same outcome for every run, and the determinism corpus, which compares steps and heap
bytes, passes in both modes. Not run by the coordinator before the merge: the gate; the
release join runs it with the lane of the realm's sizes and the lane `slow`.

Left for the story of the count in the gate and later work: `Agent::run` is about 13,000
bytes and the handlers named in the story are functions of their own, as on the base; a
timed row of the release head needs the benchmark node.
