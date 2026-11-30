---
format: aep.planning-md/3
id: story:the-benchmark-harness-bounds-its-read-of-the-node-state
kind: story
status: draft
title: The benchmark harness bounds its read of the node's state
summary: The read of the benchmark node's job list has no time bound, and two moves of a job log within one second overwrite each other. Found by an adversary pass; older than the unit it read. Backlog, after the planned waves.
revision: 1
---
## Context

Found by the adversary pass on the unit of `story:swell-in-the-benchmarks` (wave big-4) on
2026-11-30. Both points are older than that unit: they are in the harness as it was before
the engine entered it.

- `node_state` in `bench/run.sh` runs the command of `BENCH_NODE_STATE` with `sh -c` and
  no time bound. A command that hangs (a connection to the benchmark node that stops
  answering) holds `bench/run.sh all` at the idle check before a job or at the read after
  it, with no line that says so.
- A second run of `all` on the same day that moves a job log aside names the moved file by
  the second. Two moves within one second overwrite each other.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: a bound on the read (a variable
with the `BENCH_` prefix, listed with the gate variables), after which the read counts as
"no read of the node's list" and the job's rows are marked as the harness marks them
today for that case; a name of the moved log that two moves cannot share.

## Acceptance

To be written when the story is planned. At least: a planted script with a state command
that never ends shows `all` going on after the bound, with the rows of that job marked
and the reason named; a planted script with two moves in the same second keeps both logs.
Each script stays under 1.5 CPU seconds.
