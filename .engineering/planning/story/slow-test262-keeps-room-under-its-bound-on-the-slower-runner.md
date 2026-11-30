---
format: aep.planning-md/3
id: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
kind: story
status: active
title: The part slow-test262 keeps a fifth of its bound free on the forge's slower runner
summary: The forge read slow-test262 at 581.6 s of 600 on an AMD EPYC 7763; two runs of one code there differed by about 10 s. Slice 5 is 72.8 % of the run's time, most of it the property-escape cases. Backlog, from the forge's reading on the fourth pull request of wave big-2.
revision: 6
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

## As delivered

Delivered on `impl/slowroom` at `6d7f4d03` (two parts and three corrections), after two
adversary passes (`review-result:adversary-slowroom-pass-1`,
`review-result:adversary-slowroom-pass-2`) and the coordinator's read
(`review-result:slowroom-coordinator-read`). Where the code differs from the text above,
the code holds:

- Six cuts, none of which changes a step count, a heap reading or an answer: the plain
  loop of the interpreter (`interp/plain.rs`), entered only at a plain instruction that
  another follows; the store of an element into the room of an Array's dense storage in
  that loop; one copy for a string concatenation; a fused greedy loop of `swell-regexp`
  over one class, its two backtrack entries of a character held in the room of one and
  charged as two.
- Measured on the build node: the whole count with 4 workers, base and head at the same
  time, 1,479.2 CPU seconds against 963.8 (0.652); the lane `slow` 381.3 s of 900 with
  `slow-test262` 209.4 of 600. The run lines of test262 are the base's byte for byte.
- The text above puts the lane's builds out of scope; none was cut. The part no longer
  builds anything it did not build before.
- Added beyond the text: the local catch of the forge's failure. `slow-test262` reads its
  count against `swell-test262 yardstick`, fixed work that runs beside it and calls
  nothing of the engine, and `slow-yardstick-check` fails over 1,839.5 runs of it (the
  code the forge read at 624.0 s reads 1,913.1 to 2,310.4, the head 1,217.4 to 1,454.3).
  The ratio moves about 20 % with the load of a shared machine and errs to red.
- The lib tests that compare the plain loop on and off are compiled only without
  `collect-every-safe-point`: the loop runs nothing there.
- After the read the coordinator found that the bound of `slow-yardstick-check` would have
  decided on the forge's CPU models, where nobody has read the ratio. A third correction
  (`6d7f4d03`) lets it decide only on the CPU model it was read on (`SLOW_YARDSTICK_MODEL`);
  on another model the check prints the ratio and passes, and the part's seconds decide.
- The acceptance's reading on the forge follows the push of the wave branch.
- Round 2, on 2026-11-30 (`impl/slowroom` at `09f55386`: the commits `7003d8f7`, `58f7a5af`
  and `09f55386`), after a third adversary pass
  (`review-result:adversary-slowroom-pass-3`). The forge's 4 cores read the part over its
  bound with the engine unchanged: the release build of the runner and the yardstick's
  runs shared the cores with the background builds of the lane. The lane now builds the
  release runner first (`build-test262-runner`, inside the clock of `slow-test262`, before
  `slow-collect-start`), and the yardstick sleeps 12 s after a run, not 4. The pass broke
  nothing and named three gaps, all closed in `09f55386`: the planted script of
  `slow-collect` counts exactly one runner build in a lane run; the `desc` of
  `build-test262-runner` says where it runs in the gate and in the lane;
  `slow-yardstick-check` refuses a reading of fewer than 8 runs on every CPU model.
  `gate-selftest: 120 passed, 0 failed`. The bound 1,839.5 was read at 4 s of sleep and is
  not read again at 12 s; the next run of the lane on the build node prints the ratio.
