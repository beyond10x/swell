---
format: aep.planning-md/3
id: review-result:selftestfetch-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit selftestfetch: the test262 checkout fetched before the planted scripts, ready to merge'
relations:
- reviews: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
revision: 1
---
Coordinator's read of the unit `selftestfetch`
(`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, a forge
defect of its second round, wave big-4), 2026-12-01. Verdict: ready to merge.

The defect. On `cd55c76e` the forge's job `slow-job-tests` ended `gate-selftest: 165 passed,
2 failed` (run 46609860831): `test262-moves-check-refuses-a-line-without-evidence: FAIL no
pinned checkout at .cache/test262/2a1ade303f72d3de80565c921d685222405c32ce` and
`test262-paths-agree-when-exported-and-passed`. Before the split `slow-test262` fetched the
checkout in the same job; the job of the tests never fetched it. The build node's tree has
it, so the lane passed there.

What the unit is. One commit on `impl/selftestfetch`, `081fa77e`, on the base `9d50bef3`:
5 files, 241 lines added, 8 removed. `gate-selftest` starts with
`task: test262-fetch`, so every run of the planted scripts has the checkout; `slow-test262`
starts with it too (it had it through a dependency; the call makes it visible to the check).
`slow-fetch-check` in `forge-check` (`taskfiles/slow-jobs.awk`, mode `fetch`) walks each job
of `slow.yml` in order, following task calls from shell lines, and refuses a task of
`SLOW_NEEDS_TEST262` (`slow-test262 gate-selftest`) run before `test262-fetch` in its job.
The committed tree before the fix is red for both jobs; the planted script
`tests/gate/slow-fetch-check-refuses-a-job-that-runs-a-task-reading-the-checkout-before-it-is-fetched.sh`
is green on the tree and red in three planted cases. `task gate-selftest` in the unit's
tree: 168 passed, 0 failed. No other part of the lane reads the checkout.

A slip of the brief's procedure: the unit ran its pool jobs with `slot --here`, from a
scratch note of 2026-11-30 that had ended; the note is retired. The jobs were checks and
planted scripts, no build.

No adversary pass: one call in two tasks and a static check with planted cases.
