---
format: aep.planning-md/3
id: story:a-close-check-compares-the-incoming-lines-with-the-block
kind: story
status: draft
title: A check compares the incoming lines of a close with the block
summary: 'No check reads the files that list the cases a close takes into its slice: a line of the block without its line in the file passes every check. Backlog, found by the adversary of the close of slice 11.'
revision: 1
---
## Context

Found by the adversary of `story:slice-11-conformance-close` (wave big-3, slice 11) on
2026-11-29, on the unit's branch cut from `wave/big-3` at `5f09f906`.

- A close of a slice lists the cases that come into the slice from one delivered later in
  `docs/plan/slice-<n>/close-into-<n>.tsv` (six such files after slice 11), and the block
  of slice lines takes each of them by a `dir <path> <n>` line.
- Section 12 of `docs/design/engine.md` says what keeps such a line right (its point 4):
  the acceptance of the close, on the run lines of the full run. No check of the gate
  reads the file.
- The adversary planted defects on copies. A line of the block kept while its line of
  `close-into-11.tsv` was dropped left the five checks of the acceptance,
  `test262-check` and `test262-moves-check` green. Nothing checks the rule's condition on
  an incoming case either (no token of a later slice in the case or in a file it loads):
  the close of slice 9 once left out 32 cases by a mistake of that kind.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: one check, without a build and
without a run, that reads every `close-into-<n>.tsv` and the block: each line of a file
names a case of the pinned checkout and a line of the block that takes that case into
slice `<n>`; each `dir <path> <n>` line of the block that a close added has its cases in
the file; a case has one line. It joins the gate beside `test262-moves-check`.

## Acceptance

To be written when the story is planned. At least: the check is green on the six files;
it goes red on a copy with a line dropped from a file, with a line pointed at a case of
another slice, and with a case named twice; it reads no run lines and ends within the
bound of a check that builds nothing.
