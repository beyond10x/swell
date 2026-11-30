---
format: aep.planning-md/3
id: story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge
kind: story
status: active
title: The gate's test steps keep room under their budget on the forge
summary: The forge read the test steps of check at 128.9 s of 120 on an AMD EPYC 7763 with 4 cores; the unit cuts their CPU seconds with the budget unchanged and no test removed.
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T21:38:34Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T21:38:35Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The forge read the test steps of `check` at 97.6 s of their 120 on the head of the first
pull request of wave big-3 (`286cc708`, run 46247667719, `gate-runner: 4 cores, AMD EPYC
9V74`, 323.2 CPU seconds, yardstick 3.3 s). On `a748cd54`, before the wave, the same runner
model read 89.4 s (294.3 CPU seconds, yardstick 2.9 s; run 46123152125). The wave's first
part added 523 tests to the step `test` and 276 to `test-collect`.

The steps of the two runs, in seconds of wall time:

- `test` 24.7 before, 28.9 now; `test-collect` 25.7, 28.1; `gate-selftest` 31.8, 32.4;
- `test-doc` 4.0, 4.6; `conform-engine` 1.4, 1.8; `test262-moves-check` 1.5, 1.5;
  `test-faults` 0.2, 0.2; `test262-check` 0.1, 0.1.

What the room of 22.4 s is read against:

- The forge has a slower runner model. The lane `slow` of one head read 1,123.4 s on an AMD
  EPYC 7763 and 843.8 s on an AMD EPYC 9V74 (run 46091909506, attempts 1 and 2), a ratio of
  1.33. `check` has no reading on an AMD EPYC 7763 since item 5 of
  `story:gate-test-steps-hold-the-budget-on-the-slower-runner`; before it that model read
  117.6 s (run 46069632845).
- What is added. Slice 12 adds the tests of five stories to `test` and `test-collect`.

Inferred, not measured: at the ratio of the lane `slow`, the steps of this head read about
130 s on the slower model, over the budget.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

Planned on 2026-11-29, when the reading came: the forge ran `check` of the wave's pull
request on an AMD EPYC 7763 with 4 cores (run 46310840395, head `23a06a16`) and read
`gate-time test-steps 128.9 of 120, cpu 436.9, load 3.81 on 4 cores`, every test passed:
`test` 39.9 s (143.1 CPU seconds), `test-collect` 37.2 s (144.7), `gate-selftest` 41.2 s
(134.9), `test-doc` 6.5 CPU seconds, `conform-engine` 5.4, `test262-moves-check` 2.0. With
4 cores the wall time cannot fall under a quarter of the CPU seconds (109.2 s), so the cut
is a cut of CPU seconds. The story leaves the backlog, since a step over its budget is fixed
before the next feature.

The unit first attributes the CPU seconds of the three large steps: per self-test of the
gate what it starts (a copy of the tree, a `task` run, a cargo call), and per test binary
and test of `test` and `test-collect` the work that is repeated per test. Then it cuts, the
largest measured share first: a product made once per run and read by every test (a file
keyed by the digest of its sources, or a setup step before the tests), a self-test that
reads a small planted tree, faster code on a path the tests spend their time in. Each cut
is measured on the build node with base and head alternating in one pool job, and stated as
a ratio of CPU seconds.

Not changed: the budget of 120 s and the entries of `GATE_CPU_BOUNDS`; no shard, no further
forge job, no cache between forge runs; no test removed and no assertion dropped; a test
leaves a step only where the step cannot change its answer, and stays in the other step;
nothing moves into the lane `slow`.

## Acceptance

The forge reads `gate-time test-steps` at or under 96 s of 120 on an AMD EPYC 7763 with 4
cores, on a head that holds the tests of slice 12 (`19 test binaries: 3280 passed` on the
build node before the cut). On the build node, base and head alternating in one pool job,
the CPU seconds of the test steps (`gate-cpu test-steps`) of the head are at or under 0.72
of the base's. The count of tests of `test` and of `gate-selftest` does not fall; a test
that leaves `test-collect` is named with the reason that a collection at every safe point
cannot change its answer. `GATE_TIME_BUDGET` and `GATE_CPU_BOUNDS` are unchanged or lower.
`task check-runner` exits 0 on the head.
