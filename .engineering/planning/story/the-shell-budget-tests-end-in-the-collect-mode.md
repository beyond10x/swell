---
format: aep.planning-md/3
id: story:the-shell-budget-tests-end-in-the-collect-mode
kind: story
status: draft
title: The budget tests of the command-line host end in the collect mode
summary: Two tests of the command-line host that reach a budget do not end within the test bound when the engine collects at every safe point; the gate does not run the crate in that mode. Backlog, found by the command-line loader unit of wave big-3.
revision: 1
---
## Context

Found by the unit and confirmed by the adversary of `story:cli-module-loader` (wave big-3,
slice 11) on 2026-11-29, on the unit's branch cut from `wave/big-3` at `5f09f906`.

- `cargo nextest run --locked -p swell-cli --test main --features
  swell/collect-every-safe-point` runs the tests of the command-line host with a full
  collection at every safe point of the engine.
- In that mode `a_memory_budget_exits_4` (`crates/cli/tests/shell.rs`, line 145 on that
  base) is ended by the runner at 60 s: the test waits for the binary to exit 4 once
  `memory.js` has filled a heap of 8,000,000 bytes, and the binary does not get there.
  The adversary read the same on the base's four files: `TIMEOUT [ 60.002s]`.
- In the same run `a_step_budget_ends_a_loop_with_status_3` took 36.2 s.
- The gate does not run this crate in that mode: its collect step names `-p swell` alone
  (`COLLECT_MAIN` of `Taskfile.yml`). So no gate line is red today, and a unit that runs
  the crate in that mode meets a red test that is not its own.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: either the two tests reach their
budget with a count that ends within the bound in both modes (a smaller `--memory`, a
smaller `--steps`, as the engine's own tests read a full count from `SWELL_FULL_COUNTS`),
or the crate's tests state that the binary is built in the default mode only and a build
with the feature is refused where the tests start.

## Acceptance

To be written when the story is planned. At least: `cargo nextest run --locked -p
swell-cli --test main` passes in both modes or the mode is refused with one line; no test
of the crate is over 5 s in either mode; the two tests still fail on a binary whose budget
flag is ignored.
