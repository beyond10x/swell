---
format: aep.planning-md/3
id: story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge
kind: story
status: draft
title: The gate's test steps keep room under their budget on the forge
summary: The forge read the test steps of check at 97.6 s of 120 on the faster of its two runner models; the slower model has no reading since the last cut. Backlog, read from the first pull request of wave big-3.
revision: 1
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

To be written when the story is planned. First the reading: `check` on the slower runner
model on the head of the day, by a run that lands there. Then a cut of the largest step
by measurement (`gate-selftest` is a third of the sum and grows with no test of the
engine), with the budget of 120 s unchanged and no test moved out of the gate.

## Acceptance

To be written when the story is planned. At least: the forge reads `gate-time test-steps`
at or under 96 s of 120 on an AMD EPYC 7763 with 4 cores; the count of tests the gate runs
does not fall; the budget and the table of CPU seconds are unchanged or lower.
