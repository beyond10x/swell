---
format: aep.planning-md/3
id: review-result:close16-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close16 after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:slice-16-conformance-close
revision: 1
---
Coordinator's read of the unit `close16` (`story:slice-16-conformance-close`, wave big-4,
the close of slice 16) after one adversary pass and one correction, 2026-12-01. Verdict:
ready to merge into the wave branch.

What the unit is. Three commits on `impl/close16`, with the wave branch taken at `32234d50`
between the first and the second:

- `30a913fe`, part 1: `crates/swell/tests/determinism.rs` alone. The corpus of
  `host_133_same_calls_same_hooks_same_outcomes` gains two entries about `WeakRef` and
  `FinalizationRegistry`; the hook keeps each cleanup job and the driver runs it.
- `47dd95f9`, part 2: section 12 of `docs/design/engine.md`,
  `conformance/test262/expected.txt` and `expected.digest`, the new
  `docs/plan/slice-16/close-into-16.tsv` and 15 more paths in
  `docs/plan/slice-16/story-close.cases.txt`.
- `054075e8`, the correction: `determinism.rs` alone.

No source of the engine is changed.

Pass 1 (on `30a913fe`): verdict red, five findings, all in `determinism.rs` and all made by
the unit's commit.

- The test is red at a realm of 400 functions in both modes (and at 385 to 450 in the
  default mode): the entries end in `MemoryBudget`, since the probe of `corpus_setup` stops
  before them and their room is not read. No size of the lane reaches it.
- The microtask checkpoint the unit added runs for every item: its own safe point collects
  first, and the driver's collection line of 1 older item of 27 in the default mode and of
  26 with a collection at every safe point no longer shows what the item left.
- Two orders are held by no assertion: two cells of one registry swapped, and the jobs of
  one collection handed over in reverse.
- Two mutants pass: a live Symbol always cleared as a target or as a cell, and `unregister`
  answering `true` on a registry with no cell.
- A comment names steps the transcript does not read.

The correction (`054075e8`).

- The room is read: the pins are dropped by an item of their own (`RELEASE_PINS`), and a
  third probe, `entries_fit`, runs the whole corpus under the found budget; when the last
  three items do not end normally the probes run again with 64, 128, ... 2,048 slots more.
  The unit reports the test green in both modes at 20 sizes from 1 to 1,024 functions, the
  red sizes of the pass among them.
- The checkpoint runs for the two entries only. The transcript of items 0 to 26 is
  byte-equal to the one of the tree before part 1, in both modes.
- The callbacks between two `run_job` lines are one job, and each job's callbacks are
  asserted whole and in order. The order of the jobs of one collection is stated by no
  design text and is not asserted; the two runs of the test compare it.
- The second entry holds a live Symbol as a target and as a cell and calls `unregister` on
  a registry with no cell.
- Seven mutants each fail the test in both modes: the four of the pass that passed, and
  the three of part 1.
- The comment names the steps the transcript reads: 2,235 and 1,314 of 40,000 in the
  default mode, 219 and 210 of 300 with a collection at every safe point.

The close (`47dd95f9`), on the wave branch at `32234d50`.

- Every case of the slice passes in every run: the line reads `test262-slice 16 97 192 0 0
  97 97 0 0`, from `82 164 0 0 82 82 0 0`.
- 15 cases (28 runs) of `test/staging/sm/` come in from slice 19; each calls `$262.gc`.
  No case moves out: `moves.tsv`, `later-parts.tsv` and `close-later.tsv` are unchanged.
- `docs/plan/slice-16/lists.sh` prints `slice 97 lists 97 incoming 0` with no edit of the
  script: the close's cases are on `story-close.cases.txt`.
- No host requirement is pending for slice 16.

Two deviations from the story, both taken as the unit wrote them.

- The size of the first entry with a collection at every safe point is 2 objects, not 5:
  an entry has 300 steps there.
- The story's acceptance names 360 places of the realm; the file holds 519 on the unit's
  base. The unit changes no place.

The unit's checks, as it reports them: `task test262` exits 0 and prints `22 slice lines
equal the design`; `test262-check` and `test262-moves-check` exit 0; the host-requirements
check exits 0; `determinism::` 8 of 8 in both modes; clippy, `cargo fmt` and
`test-main.sh check` exit 0. CPU of the test alone, 5 runs: 0.526 to 0.530 s in the
default mode (the bound is 1.5), 0.385 to 0.388 with a collection at every safe point (2).

At the merge. The wave branch gained the close of slice 15 after `32234d50`, which took 211
cases out of slice 19; the line of slice 19 after both closes is the coordinator's to write:
`test262-slice 19 634 1143 0 0 634 612 22 0`.

Read by the coordinator: the two reports, the pass, the diff of the correction, the diff
of part 2 by its file list. No second pass was run on the correction: it changes a test
file alone, and each of the pass's surviving mutants is named red by the unit in both
modes. Not run by the coordinator before the merge: the gate; the next join runs it with
the full run and the lane of the realm's sizes.
