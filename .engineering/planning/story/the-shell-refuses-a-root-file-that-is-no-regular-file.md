---
format: aep.planning-md/3
id: story:the-shell-refuses-a-root-file-that-is-no-regular-file
kind: story
status: draft
title: The command-line host refuses a root file that is no regular file
summary: 'The file named on the command line is read whole before the agent exists: a FIFO waits without end and a device is read without a bound. Backlog, found by the adversary of the command-line loader unit of wave big-3.'
revision: 1
---
## Context

Found by the adversary of `story:cli-module-loader` (wave big-3, slice 11) on 2026-11-29,
on the unit's branch cut from `wave/big-3` at `5f09f906`.

- The command-line host reads the file named on the command line whole, before the agent
  exists and before the thread that `--timeout` interrupts starts (`crates/cli/src/main.rs`,
  `std::fs::read`).
- The adversary reports that `swell <fifo>` waits without end on the base, with and
  without `--timeout`: the read of a FIFO with no writer blocks. A device that never ends
  (`/dev/zero`) is read until the process has no memory left; `--memory` bounds the
  engine's heap, not this read.
- The unit's correction makes the loader of imported files refuse a path that is not a
  regular file and charge a regular file's length to the memory budget before the read.
  The file named on the command line was left as it is: it is older than the unit.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the file named on the command
line gets the loader's two rules. A path that is not a regular file is a usage error
(exit 64) with one line and nothing of it is opened; a regular file longer than
`--memory` ends with the status of the memory budget before it is read. The page of the
command-line host and its usage text say so.

## Acceptance

To be written when the story is planned. At least: a test with a FIFO made in the test's
own temporary directory ends with exit 64 within 1 s and without `--timeout`; a test with
a file longer than `--memory` exits 4 and reads nothing; both for a script file and for
`--module`; each test has a second bound of its own, so that a defect cannot hold a build
slot.
