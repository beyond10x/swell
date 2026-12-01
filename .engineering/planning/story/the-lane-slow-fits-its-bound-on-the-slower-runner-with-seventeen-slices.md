---
format: aep.planning-md/3
id: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
kind: story
status: active
title: The lane slow fits its bound on the slower runner with seventeen slices
summary: On the forge's slower runner model the lane slow reads over its 900 s after waves big-3 and big-4. Its CPU seconds on 4 cores are measured by part, build and run, and work is cut until the lane, scaled to that model, reads at most 800 s.
relations:
- depends_on: story:the-lane-slow-installs-every-tool-the-gate-installs
revision: 3
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T04:00:09Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-12-01T04:00:09Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The lane `slow` has a bound of 900 s on the forge and 600 s for each part (`AGENTS.md`,
"The lane `slow` runs here before a hand-over"). The forge draws its runner of 4 cores from
several CPU models. Two readings of the pull request of waves big-3 and big-4 on 2026-12-01:

| head | runner | part | seconds |
|---|---|---|---|
| `e4def195` | Intel Xeon 6975P-C | `slow-test262` | 373.7 |
| | | `slow-tests` | 214.7 |
| | | `slow-test-collect` | 24.5 |
| | | `test-realm-sizes` | 190.4 |
| | | `stack-profiles` | 26.6 |
| `a9ccf58a` | AMD EPYC 7763 | `slow-test262` | 565.8 |

On `e4def195` (run 46569426457) the five parts sum to 829.9 s and the lane's clock stood at
866 s when its last part, the planted scripts, failed for a tool the workflow does not install
(`story:the-lane-slow-installs-every-tool-the-gate-installs`). On `a9ccf58a` (run
46558548797) the lane stopped in its second part. Not measured, inferred from the two runs:
with `slow-test262` at 565.8 s and the other four parts at the faster runner's seconds the
lane reads 1,022 s on the slower model before the planted scripts, over its bound. The same
run of the lane on the build node, 32 cores, reads `slow-time lane 448.8 of 900, longest part
slow-test262 173.9 of 600` on `820f862f`.

On `a748cd54`, the last commit of the branch that `main` holds, the lane read 881.9 s of 900
on an AMD EPYC 7763 (run 46123152025), and `AGENTS.md` says since then that a change which
adds seconds to the lane is read against that margin before it merges. Waves big-3 and big-4
added seven delivery slices (37,097 to 44,310 passing cases of test262) and two parts of the
lane (`slow-test-collect` and the planted scripts) without such a reading on the slower
model.

A release waits for a green lane `slow` on its commit. The session that decides for the
operator ruled on 2026-12-01: the release waits until the lane fits 900 s on the slower
runner model; running the lane as several jobs is excluded (the organization's rule names
"adding shards" as no fix), and a bound is not raised.

Lines of the run on `e4def195` that say where the seconds go on 4 cores:

- `slow-yardstick slow-test262 1208.4 of 1839.5: test262 787.9 cpu s over 0.6520 cpu s per
  run` (the full count of test262, 4 workers);
- beside it, in the background: `slow-build opt1 245.4 s`, `slow-build lib 96.7 s`,
  `slow-build collect 108.6 s`;
- `test-realm-sizes`: 21 runs of nextest (7 sizes, each the default mode at opt-level 1 and
  at opt-level 0 and the collect mode); the collect mode takes 14.4 to 17.9 s at each size,
  109 s of the part's 190.4.

## Change

Measure first, then cut, largest first. The unit does not start a cut before it has the
table of the first item.

1. A table of the lane's CPU seconds and wall seconds on 4 cores, by part and inside each
   part by build and by run (`slot --timeout 30m` with the lane held to 4 cores of the build
   node, one job; the lane's own `slow-time`, `slow-build` and yardstick lines, and the CPU
   seconds of the lane's children where a line has none). The factor between that reading
   and the forge's slower model comes from `slow-test262`: 565.8 s on the AMD EPYC 7763
   against the part's seconds on 4 cores of the node on the same commit (`a9ccf58a`).
2. Cuts that take work out of the lane without taking a check out of it, for example: a
   crate or a profile the lane builds twice, or builds and does not run; two cargo calls
   that can be one; a run of nextest that lists every test to run a few; work a part
   repeats at each of its 21 runs that one setup step can do once (the organization's rule
   "an expensive product is made once, never per test"); a test at its full count over the
   2.5 CPU seconds of the rule.
3. Where the table shows that item 2 cannot reach the acceptance, cuts that take runs out of
   the lane, each named in the report with the defect it could miss and the run that still
   catches it: for example the collect mode of `test-realm-sizes` at the smallest and the
   largest size in the lane (`REALM_COLLECT=ends`, which the task has) while `slot task
   test-realm-sizes`, which a unit that adds to the realm runs, keeps all seven. A planted
   defect that only a removed run showed is shown red in a kept run, or the run stays.
4. The engine's own cost per run of test262 (what a run of an empty script costs, against
   the 0.0092 CPU seconds a run takes on average: 787.9 CPU seconds over 85,556 runs) is
   measured and written in the report. A change of how the realm is built is a change of
   architecture and is not made here; the report says what it would be worth.

Not in scope: several jobs for the lane, a cache of build output on the forge, a higher
bound, a smaller count of test262, and any change of an answer, a step count or a heap
reading of the engine.

## Acceptance

- The table of item 1 on the unit's base and on its head, in the report.
- On 4 cores of the build node the lane on the unit's head, times the factor of item 1, reads
  at most 800 s, and `slow-test262` times the factor at most 540 s; the lane's lines of that
  run in the report.
- `slot --timeout 30m task slow` exits 0 on the unit's head, and `slot --timeout 30m task
  check-runner` exits 0 with the gate's counts unchanged, or each moved count is named.
- For each run taken out of the lane: the defect it caught, planted, red in a kept run.
- On the forge, the lane's line `slow-time lane <s> of 900` on the head of the pull request
  that holds the unit, with the runner's model; on an AMD EPYC 7763 it is under 900.
