---
format: aep.planning-md/3
id: story:the-shell-default-limits-keep-a-string-error-before-the-memory-budget
kind: story
status: draft
title: The shell's default limits keep a String error before the memory budget
summary: The command-line host defaults to a String limit of 2^30 units with 512 MiB of memory, so the premise of HOST-20 does not hold for it. Backlog.
revision: 1
---
## Context

Found by the adversary of `story:string-length-limit-before-the-memory-budget` (wave
big-4, slice 19) on 2026-11-29.

- HOST-20 states its premise: with a memory budget of at least 8 bytes per code unit of
  the String limit, a String too long for the budget is refused with a `RangeError` and
  the run does not end on the memory budget. The story set the test262 runner's limits to
  that ratio (2^26 units, 512 MiB).
- The command-line host's defaults (`crates/cli/src/args.rs`) keep a String limit of 2^30
  units with a memory budget of 512 MiB. A script run by the shell that doubles a String
  ends with the status of the memory budget where a `RangeError` the script could catch
  is owed by the premise.
- The digest of the expected file of test262 does not cover the shell's defaults, so no
  check reads them.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the shell's default String limit
follows its default memory budget in the ratio of HOST-20, and `--memory` given without a
String limit of its own moves the String limit with it; the page of the command-line host
and its usage text state the default.

## Acceptance

To be written when the story is planned. At least: a test of the shell with a script that
doubles a String in a `try` ends with exit 0 and prints the name `RangeError`, under the
defaults scaled down by `--memory`; a test that compares the two defaults in the ratio.
