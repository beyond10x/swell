---
format: aep.planning-md/3
id: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
kind: story
status: active
title: The lane slow fits its bound on the slower runner with seventeen slices
summary: On the forge's slower runner model the lane slow reads over its 900 s after waves big-3 and big-4. Its CPU seconds on 4 cores are measured by part, build and run, and work is cut until the lane, scaled to that model, reads at most 800 s.
relations:
- depends_on: story:the-lane-slow-installs-every-tool-the-gate-installs
revision: 10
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

## As delivered

Partly delivered on 2026-12-01 by the unit `lanefit` (`impl/lanefit` at `b1baaa54`, on the
base `0f168d2d`), read by the coordinator (`review-result:lanefit-coordinator-read`). The
acceptance is not reached; the story stays active.

- Item 1, the table: the lane on 4 CPUs of the build node reads 674.2 to 839.9 s on the
  base and 709.1 s on the head (five parts), with 2,369 to 2,633 CPU seconds; the planted
  scripts add 46.0 s and 100.6 CPU seconds. The node is shared, so the same code reads
  286.1 to 423.6 s in the test262 part, and the factor to the forge's AMD EPYC 7763 is 1.336
  to 1.978.
- Item 2, two cuts merged: `slow-tests` does the test profile's work before it waits for
  the builds of the profile collect (172.6 to 134.7 s), and `build-stack-profiles` builds
  its two profiles at once (23.0 to 31.3 s before, 19.9 to 21.2 s after). Two more were
  tried and reverted on the branch.
- Item 3, no run taken out: the collect run at size 128 is the only one that shows one
  known defect.
- Item 4: a run of an empty case costs 1.22 ms with the harness files and 0.53 ms without,
  against 9.65 ms for the count's average run.
- What stands against the acceptance: the lane needs about 2,630 CPU seconds, 657 s at 4
  fully busy CPUs of the node, and its ceiling there is 599 s with the smaller factor. The
  cuts the text above allows do not close that; what follows is the operator's choice.

Second round, on the operator's choice, delivered on 2026-12-01 by the unit `lanesplit`
(`impl/lanesplit` at `087f29be`, on the base `08c3989c`), read by the coordinator
(`review-result:lanesplit-coordinator-read`):

- Beyond the brief: slow-collect-start builds lib and collect in one cargo call
  (`COLLECT_MAIN --lib`, named lib+collect, files written for both names). Without it the job
  of the tests read 614.9 s on 4 CPUs (821.5 s with 1.336, over 800): its foreground cargo
  calls waited on the profile's build lock behind lib (61.1 s) and collect (99.1 s). With it,
  98.2 s for both and the job 529.5 s (707.4 s).
- "Each job has its own clock file": each job's gate-time-start (in slow-open) writes
  .out/gate-time/start, steps and cpu anew; the path is the same file for both jobs, run one
  after the other here and on runners of their own on the forge.
- The job word: slow-time-sum with SLOW_JOB prints "slow-job <job>, parts ..." on the line
  right before "slow-time lane ...".
- The job of test262 was measured before the lib+collect change (that change touches no task
  the job runs).
- Both measurements ran with a digest of the planted scripts' sources written to
  .out/lanesplit.digest (GATE_SELFTEST_DIGEST), not the committed digest, so the job of the
  tests ran its planted scripts to the end.
- A part, for slow-jobs-check, is the task called right before a gate-time call with LABEL
  slow-time: slow-test262, slow-tests, slow-test-collect, test-realm-sizes,
  test-stack-profiles, slow-gate-selftest. build-test262-runner and slow-collect-start are
  not parts.
- On 4 CPUs of the build node, with the factor 1.336: the job of test262 279.4 s, the job of
  the tests 707.4 s, both under 800. The forge's lines follow with the push.
- A forge defect after the merge (`9afbff1f`, run 46600822757): the job of the tests failed
  14 s after its start, before any test, when two cargo calls installed the components of
  `rust-toolchain.toml` at once (`could not rename` on `rust-std-x86_64-unknown-none`). The
  unit `rustupwarm` (`impl/rustupwarm` at `f37c9f92`): `slow-open` calls `rustc --version`
  alone first, both jobs' toolchain steps install `llvm-tools` and the target, and
  `slow-proxy-check` in `forge-check` refuses a job whose first cargo call has no such call
  before it (`review-result:rustupwarm-coordinator-read`).
- A second forge defect (`cd55c76e`, run 46609860831): two planted scripts failed in the job of
  the tests for want of the pinned test262 checkout, which only the job of test262 fetched.
  The unit `selftestfetch` (`impl/selftestfetch` at `081fa77e`): `gate-selftest` and
  `slow-test262` start with `test262-fetch`, and `slow-fetch-check` in `forge-check` refuses a
  job that runs a task reading the checkout before it is fetched
  (`review-result:selftestfetch-coordinator-read`).

Third round, on the operator's choice of a third job, delivered on 2026-12-01 by the unit
`lane3` (`impl/lane3` at `e31589c8`, on the base `cd566f6e`), read by the coordinator
(`review-result:lane3-coordinator-read`):

- The job of the realm sizes has two parts: slow-realm-sizes-build (a wrapper task that
  runs build-realm-sizes) and test-realm-sizes, each with its own slow-time line, so the
  builds and the 21 runs each stay under the part's 600 s; on the forge the runs alone read
  332.2 s and the builds of the profile collect 375 s in the job of the tests. A wrapper, not
  build-realm-sizes itself, because test-realm-sizes calls build-realm-sizes too and
  slow-jobs-check would count the part twice.
- build-realm-sizes has run: once (so test-realm-sizes' own call does nothing in the job)
  and builds the test profile in the background beside its two builds of the profile collect.
- task slow runs the jobs in the order tests, realm-sizes, test262 (the brief lists test262
  first): the job that holds the planted scripts runs last, so a plain run before the digest
  is written runs six of the seven parts before it stops at the digest check. The workflow
  keeps its order (test262, tests, realm-sizes); the forge runs the jobs side by side.
- tests/gate/slow-collect-builds-beside-the-lane-and-ends-with-it.sh case 3a follows the
  order (the lane fails in the job of the tests) and gains 3a' (the job of test262 alone) and
  case 7 (the job of the realm sizes makes exactly the three builds test-realm-sizes reads).
- tests/gate/slow-fetch-check-...sh case 1 and 3: with the planted scripts in the job of
  test262, after slow-test262's fetch, gate-selftest without its own fetch passes with the
  committed workflow; the refusal is shown with a planted workflow whose job of the realm
  sizes runs slow-gate-selftest.
- On 4 CPUs of the build node, the node shared (load 88 to 90 at two starts): the job of
  the tests 388.6 s, the job of the realm sizes 372.7 s, the job of test262 258.0 s. The
  forge's lines of the three jobs follow with the push.

## The operator's choice

On 2026-12-01 at 07:37 CET the operator chose that the lane `slow` runs as two jobs of
`.github/workflows/slow.yml`, after the unit `lanefit` measured the lane at about 2,630 CPU
seconds on 4 CPUs of the build node, 657 s at 4 busy CPUs against a ceiling of 599 s there,
and the forge's lane on `aae2f819` read `slow-time lane 1050.7 of 900` (run 46588737286, Intel
Xeon Platinum 8573C) with every part passing. This is the operator's exception to the
organization's rule "adding shards is not a fix", for this lane: the other ways were a larger
runner (money), moving parts off the forge, or waiting for speed work.

What changes for the second round of this story:

- The lane is two jobs: one runs the test262 part with the build of its runner, the other runs
  every other part (the background builds of the profile collect, `slow-tests`,
  `slow-test-collect`, `test-realm-sizes`, the stack profiles and the planted scripts). Each
  job has its own clock and prints its own line `slow-time lane <s> of 900`; the bound of 900 s
  holds per job, the bound of 600 s per part stays.
- `task slow` runs both jobs one after the other, so the lane on the build node and the forge
  run the same tasks.
- A static check of the gate refuses a `slow.yml` whose two jobs do not run, together, every
  part of the lane once each, and a job of `slow.yml` without an install step of `check.yml`.

Acceptance of the second round:

- On 4 CPUs of the build node each job, times the factor of item 1 (1.336), reads at most
  800 s; the jobs' lines of that run in the report.
- `slot --timeout 30m task slow` exits 0 on the unit's head and prints both jobs' lines, and
  `slot --timeout 30m task check-runner` exits 0 with the gate's counts unchanged.
- The static check red on two planted `slow.yml` files: a part in neither job, a part in both.
- On the forge, both jobs' lines `slow-time lane <s> of 900` on the head of the pull request
  that holds the unit, with the runner's model, each under 900.

On 2026-12-01 at 10:10 CET the operator chose a third job, after the forge read the job of the
tests on `cd55c76e` at about 971 s from its start to its failure (run 46609860831, AMD EPYC
7763: `slow-tests` 480.0, of it 375 s waiting for the background builds, `test-realm-sizes`
332.2, `slow-test-collect` 42.5, `stack-profiles` 43.2, the planted scripts about 70): the
lane runs as three jobs, test262 with the planted scripts and the stack profiles; `slow-tests`
and `slow-test-collect` with their builds; `test-realm-sizes` with its own builds. Each job
keeps the bound of 900 s and each part 600 s. The acceptance above holds per job; the
static check holds three jobs; the estimate on 4 CPUs of the build node is no longer the
proof: the forge's lines of all three jobs are.
