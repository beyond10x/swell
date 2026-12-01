---
format: aep.planning-md/3
id: review-result:lanefit-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit lanefit: two cuts ready to merge, the acceptance not reached by the cuts the story allows'
relations:
- reviews: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
revision: 1
---
Coordinator's read of the unit `lanefit`
(`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, wave
big-4), 2026-12-01. Verdict: the two cuts the unit kept are ready to merge; the story's
acceptance is not reached and cannot be reached by the cuts the story allows. The story
stays active and the choice of what follows goes to the operator.

What the unit is. Six commits on `impl/lanefit`, on the base `0f168d2d` (the wave branch
with the unit `slowess` merged); two of them are reverts, so the diff of the head `b1baaa54`
is two cuts (101 lines added, 70 removed, in `Taskfile.yml`, `taskfiles/stack-profiles.yml`,
`tests/gate/fixtures/cargo-stub.sh` and four planted scripts):

- `d56d067b`: `slow-tests` does the work of the test profile first (the build at opt-level
  0, then the collect mode's tests of the stack rule) and then the runs of the profile
  collect, each after the build it reads. Before, the lists of the default mode waited for
  the lock of the background build of the profile collect: 45.9 s at 2.13 cores, 3.3 s
  after. The part read 172.6 s before and 134.7 s after on 4 cores of the build node.
- `86da5660`: `build-stack-profiles` builds the profiles release and stack-debug at once,
  each exit status in a file; the part read 23.0 and 31.3 s before, 19.9 to 21.2 s after.
- `35d16f6c` (the background builds at niceness 19) is reverted by `1893908f`: the test262
  part fell to 259.1 s, the build at opt-level 1 took 442.4 s and `slow-tests` 424.3 s; the
  sum rose from 839.9 to 918.0 s.
- `01ebbade` (`--test main` on the collect mode's stack run) is reverted by `b1baaa54`: a
  probe shows the same seven units built with and without it.

Read by the coordinator: the diff of the head against the base in the two task files. The
order of `slow-tests` moves whole blocks and changes no command of a run; every run keeps
its filter, its profile and its report line. No file under `crates/` changes.

The unit's measurements, as it reports them (the lane held to 4 CPUs of the build node in
one pool job, `taskset -c 0-3`, CPU seconds the task-clock of the lane's process tree):

| run | code | load | slow-test262 | slow-tests | slow-test-collect | test-realm-sizes | stack-profiles | sum | CPU s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| base | `0f168d2d` | 30.0 | 423.6 | 191.9 | 25.2 | 167.9 | 31.3 | 839.9 | 2632.7 |
| base2 | `0f168d2d` | 8.5 | 286.1 | 172.6 | 25.1 | 167.4 | 23.0 | 674.2 | 2369.4 |
| head3 | `1893908f` | 16.8 | 331.4 | 134.7 | 21.5 | 200.3 | 21.2 | 709.1 | 2530.0 |

The planted scripts on 4 CPUs take 46.0 s and 100.6 CPU seconds (163 passed). The counts of
every run of the lane are the base's.

Why the acceptance is not reached. The factor between the node's 4 CPUs and the forge's AMD
EPYC 7763, read as the story says from the test262 part (565.8 s on the forge), is 1.336
against the run at load 30 and 1.978 against the run at load 8.5: the node is shared, and the
same code reads 286.1 to 423.6 s there. With the smaller factor the lane's ceiling on the
node is 599 s and the head reads 755.1 s (1,009 s scaled). The lane needs about 2,630 CPU
seconds; at 4 fully busy CPUs that is 657 s, over the ceiling before any wait. The CPU
seconds by part on the head: the test262 part 1,247 (the count 768, the three background
builds about 460), `test-realm-sizes` 680, `slow-tests` 493, the planted scripts 101,
`slow-test-collect` 74.

No run was taken out (item 3 of the story): `REALM_COLLECT=ends` drops the collect run at
size 128, and the task's own text names a test that is red at 128 alone, so no kept run shows
that defect.

Item 4: a run of an empty case with the two harness files costs 1.22 ms, without them 0.53
ms; the count's average run 9.65 ms. The creation of the realm is at most about 45 CPU
seconds of the count (5.5 %), the harness files about 59 (7.2 %).

One slip of the unit against its rules, named in its report: one `python3 --version` inside
a shell command; no Python file and no other call.

No adversary pass was run: the diff reorders the steps of one task and starts two builds at
once; the lane's own counts and its planted scripts hold both.
