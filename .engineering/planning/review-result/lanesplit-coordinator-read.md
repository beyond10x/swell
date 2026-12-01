---
format: aep.planning-md/3
id: review-result:lanesplit-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit lanesplit: the lane as two jobs, ready to merge'
relations:
- reviews: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
revision: 1
---
Coordinator's read of the unit `lanesplit`
(`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, second
round, wave big-4), 2026-12-01. Verdict: ready to merge. The acceptance holds on the build
node; its last item, both jobs' lines on the forge, waits for the push of the pull request.

What the unit is. One commit on `impl/lanesplit`, `087f29be`, on the base `08c3989c` (the
wave branch with the operator's choice in this story): 11 files, 862 lines added, 167
removed, in `.github/workflows/slow.yml`, `Taskfile.yml`, `taskfiles/forge.yml`,
`taskfiles/gate-time.yml`, a new `taskfiles/slow-jobs.awk`, three new and three changed
planted scripts. No file under `crates/` changes.

- Two tasks, `slow-job-test262` (the release runner's build and `slow-test262`) and
  `slow-job-tests` (the background builds at opt-level 1, `slow-tests`, `slow-test-collect`,
  `test-realm-sizes`, the stack profiles, the planted scripts), each opening with
  `slow-open` (the refusals of caller values, `gate-time-start`, `slow-runner`) and ending
  with its own `slow-time-sum`, which prints `slow-job <job>, parts ...` and then
  `slow-time lane <s> of 900, longest part <part> <s> of 600`. `task slow` runs both, one
  after the other.
- `slow.yml` has two jobs, `test262` and `tests`, each with the checkout, toolchain and
  install steps; the event variables go to the job of the planted scripts.
- `slow-jobs-check` in `forge-check` refuses a `slow.yml` whose jobs do not run each part
  of `task slow` once; `workflow-tools-check` holds every install step of `check.yml` in each
  job of `slow.yml`.
- Beyond the brief: the background builds `lib` and `collect` run as one cargo call. With
  the two calls the job of the tests read 614.9 s on 4 CPUs (821.5 s with the factor 1.336,
  over 800): its foreground cargo calls waited on the profile's build lock.

The unit's measurements, as it reports them (4 CPUs of the build node, `slot --tokens 4`,
`taskset -c 0-3`, `nproc` 4 inside the job): the job of test262 `slow-time lane 209.1 of
900` (688.3 CPU seconds; 279.4 s with the factor); the job of the tests `slow-time lane
529.5 of 900, longest part slow-tests 289.0 of 600` (1,729.6 CPU seconds; 707.4 s with the
factor), its planted scripts 166 passed, 0 failed. Both under 800. Every count of the lane
is unchanged. A plain `task slow` on the head passed every part before the digest check,
which the coordinator rewrites after the merge.

Planted defects red on the unchanged tasks: 5 of 5 (two of `slow-jobs-check`, the second
job without `Install ess`, a job sum on another job's clock, the test262 job starting the
background builds). The base's `workflow-tools-check` passes a second job without `Install
ess`; the head's refuses it.

Read by the coordinator: the diff of `slow.yml` (two jobs, the same steps, the event
variables on the job that runs the planted scripts). No adversary pass: the change moves
existing tasks into two callers and adds static checks with planted cases.
