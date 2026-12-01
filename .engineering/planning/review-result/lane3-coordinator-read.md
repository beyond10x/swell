---
format: aep.planning-md/3
id: review-result:lane3-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit lane3: the lane as three jobs, ready to merge'
relations:
- reviews: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
revision: 1
---
Coordinator's read of the unit `lane3`
(`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, third
round, wave big-4), 2026-12-01. Verdict: ready to merge. The forge's lines of the three jobs,
the acceptance of this round, wait for the push of the pull request.

What the unit is. One commit on `impl/lane3`, `e31589c8`, on the base `cd566f6e`: 11 files,
499 lines added, 214 removed. Three job tasks: `slow-job-test262` (the release runner's
build, `slow-test262`, the stack profiles, the planted scripts, with the event variables),
`slow-job-tests` (the background builds at opt-level 1, `slow-tests`, `slow-test-collect`),
`slow-job-realm-sizes` (a new part `slow-realm-sizes-build`, then `test-realm-sizes`). Each
job makes only the builds it reads; `test-realm-sizes` needs no library build.
`build-realm-sizes` builds the test profile beside its two builds of the profile collect and
runs once in a task process. `slow.yml` has three jobs; `slow-jobs-check`,
`slow-proxy-check`, `slow-fetch-check` and `workflow-tools-check` hold three jobs. `task
slow` runs the jobs as tests, realm sizes, test262.

The unit's measurements on 4 CPUs of the build node, shared (load 88 to 90 at two starts):
the tests 388.6 s, the realm sizes 372.7 s, test262 258.0 s (`gate-selftest: 168 passed, 0
failed` with its own digests). Its ratio of forge to node seconds per part of run 46609860831
reads 1.25 to 2.08; with the forge's own seconds it estimates about 477, 523 and 593 to 750 s
on the forge's AMD model, under 900 each. The forge decides.

Planted cases: six changed scripts red on the base and green on the head, among them a part
in two of three jobs and a job of the realm sizes that makes exactly its three builds.
`slot task nextest-check kill-check python-check forge-check` exits 0.

Found by the unit's plain run: `taskfiles/test262.yml`, a source of
`conformance/test262/expected.digest`, changed with the unit `selftestfetch`; the
coordinator writes that digest by the full run after the merge.

One slip the unit names: it deleted an untracked measuring script while a finished job's
files came back; `git status` after showed only its changes.

No adversary pass: existing tasks moved between three callers, static checks with planted
cases.
