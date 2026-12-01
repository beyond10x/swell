---
format: aep.planning-md/3
id: story:the-gate-holds-the-instruction-count-of-two-short-scripts
kind: story
status: active
title: The gate holds the instruction count of two short scripts
summary: The wave head runs 2 to 5 % more instructions than a commit 43 engine merges before it and no merge was held. A gate step counts the instructions of two short scripts under cachegrind and is red when a count rises more than 1 % above a committed file.
relations:
- decomposes: epic:foundation
revision: 4
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T00:05:17Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-12-01T00:05:17Z", actor: "human:operator", revision: 4, executor: "agent:coordinator"}
---
## Context

The head of wave big-4, `59831bb4`, runs more instructions than `edc4ae6c`, a commit of the
same wave 43 engine merges before it: 2.1 to 4.9 % more on five benchmark scripts
(are-we-fast-yet Towers +4.92 %, Bounce +3.35 %, Richards +3.35 %; bench-v8 Richards
+3.30 %, DeltaBlue +2.13 %; one process each under valgrind's cachegrind without the cache
model, the figure "I refs", on the build node, 2026-12-01). The timed rows of the benchmark
node read +5.8 % and +8.4 % for the two suites the night before.

No merge of the 43 was held for it. No step of the gate reads a count of instructions, and
the timed rows are read on the benchmark node, outside the gate, with a spread between
runs that hides a step of 2 %. cachegrind counts the instructions the process executes,
whatever else runs on the node, so a small step at one merge is read as a step: the merge
`3efb58d3` reads +2.96 % on are-we-fast-yet Towers, the three merges before it 0.00 to
0.02 %.

`taskfiles/perf-loop.sh` (task `perf-loop`) measures CPU time of the run loop and is no
gate step.

## Domain relations

- None new.

## Change

Failing check first: the new step, run on a tree with a planted slowdown (one more read in
`Agent::safe_point`, or a handler of the run loop marked `#[inline(never)]`), exits non-zero
and names the script and the two counts; on the unchanged tree it exits 0.

A gate step, `gate-instructions`, in POSIX sh:

- It builds the shell in the release profile (`cargo build --locked --release -p
  swell-cli`), beside the gate's build of the release runner of test262 and outside every
  timed step, runs it on two short scripts under `valgrind --tool=cachegrind
  --cache-sim=no` and reads "I refs" of each. The
  scripts are committed, composed from benchmarks the repository already vendors
  (are-we-fast-yet Towers and bench-v8 Richards are the first choice: the first moved the
  most in the reading above), with iteration counts that keep each process under 10 s under
  valgrind.
- A committed file holds the count of each script. A count more than 1 % above the file's
  is red. A count more than 1 % below prints that the file may be lowered, and stays green.
- A change that raises a count on purpose edits the file in the same change, with a line
  that says why. The file never rises without that line; a check holds it.
- Where valgrind is missing the step fails; it does not skip. The forge's runner installs
  valgrind in the workflow.
- The step is outside the timed test step and ends within 60 s.

Before the bound is set the unit reads the two counts on the build node and on the forge's
runner, twice each. Equal within 0.1 %: one file. Otherwise the unit says what differs (the
C library, valgrind's version) and the file holds a count per named environment; the local
gate and the forge must both compare, neither only prints.

`AGENTS.md` gains the rule: a unit that touches `crates/swell/src/interp/` or
`Agent::safe_point` reads the step's two counts before it reports.

Out of scope: the timed rows and their bands, the cache model of cachegrind, a count per
benchmark of the two suites, the fix of the slowdown named above (another story).

## Acceptance

`slot task gate-instructions` exits 0 on the head and prints one line per script with the
count, the file's count and the difference in percent. With the planted slowdown it exits
non-zero. With a count in the file raised and no reason line the check of the file exits
non-zero. `task check` runs the step; the forge's run of the pull request shows the same
two counts as the local gate, or the per-environment file the unit wrote holds both. The
step's wall time, printed by the gate, is under 60 s.
The file of the counts changes only in a commit whose message says why a count moved; the
check of the file reads the reason line that the same commit adds.
