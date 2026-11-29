---
format: aep.planning-md/3
id: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
kind: story
status: active
title: The part slow-test262 keeps a fifth of its bound free on the forge's slower runner
summary: The forge read slow-test262 at 581.6 s of 600 on an AMD EPYC 7763; two runs of one code there differed by about 10 s. Slice 5 is 72.8 % of the run's time, most of it the property-escape cases. Backlog, from the forge's reading on the fourth pull request of wave big-2.
revision: 3
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T10:02:37Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T10:02:37Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The lane `slow` holds its bounds on the forge's slower runner since
`story:slow-lane-holds-its-bound-on-the-slower-runner`: on `a748cd54` the forge read
`slow-time lane 881.9 of 900, longest part slow-test262 581.6 of 600` on an AMD EPYC 7763
with 4 cores (run 46123152025, attempt 1). The lane is 18.1 s under its bound and the part
`slow-test262` 18.4 s under its own.

What that room is read against:

- Two runs of one code on that runner model differed by about 10 s in `slow-test262`: 595.1 s
  on `4bb28e6f` (run 46077580621) and 604.9 s on `f962c324` (run 46091909506, attempt 1),
  two heads that differ in no source of the engine.
- The run's own time. The `test262-time` lines of run 46123152025 sum to 2,055.6 s over
  85,556 runs of cases; slice 5 is 1,495.9 s of them (72.8 %), every other slice together
  559.7 s. Inside slice 5 the cases under `test/built-ins/RegExp/property-escapes/generated/`
  were 76.8 % of the run on the build node (`story:slow-lane-holds-its-bound-on-the-slower-runner`,
  "Context"). `story:property-escape-cases-spend-less-in-the-interpreter-loop` took a first
  share of that time.
- What is added. Slices 11 and 12 have 1,833 and 760 runs, which take 1.9 s and 2.1 s in that
  run while most of their cases fail at the parser; the runs of slices 8 and 10 take 2.4 ms
  and 2.7 ms each. The three builds of the lane run beside `slow-test262` on the same 4 cores
  (167.7 s, 62.6 s and 121.1 s in that run) and grow with the engine.

Inferred, not measured: with the cases of slices 11 and 12 passing, the part gains a few
seconds on that runner, and one slower draw of the runner puts it over 600.

## Change

The time of the property-escape cases in the test262 run is cut, in the engine or in how
the run reads those cases, without a shard, a raised bound, a skipped case or a cache
between runs. The cut is measured first: one probe names where the time of those cases
goes (compiling the pattern, building the class, the match loop, the test's own script) with
the share of each, and the story's bound is set from it.

## Acceptance

- On the forge, the lane `slow` on an AMD EPYC 7763 reads `slow-test262` at or under 480 s
  of its 600 (a fifth of the bound free), with `test262 total` unchanged but for cases that
  pass anew.
- No step count, heap reading, stack bound or test262 result of a case that passed before
  changes.
- The bounds 900 and 600 of `taskfiles/gate-time.yml` are unchanged.

## Out of scope

- A larger or a paid runner, and splitting the lane into several forge jobs: the operator's.
- The lane's builds.
