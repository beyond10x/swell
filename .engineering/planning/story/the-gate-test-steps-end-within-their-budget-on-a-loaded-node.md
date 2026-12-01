---
format: aep.planning-md/3
id: story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node
kind: story
status: active
title: The gate's test steps end within their budget on a loaded build node
summary: The build node read the test steps of check at 145.4 s of 120 under load after the gate-room unit; the lists leave the clock and the gate's collect step runs the tests a collection can change, the full collect run moves to the lane slow.
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T05:04:55Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-30T05:04:55Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The gate's test steps read 145.4 s of their 120 on the build node on 2026-11-30, on the
wave branch of wave big-4 after the unit of
`story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge` (commit `11d19f6e`,
`task check-runner`):

- `gate-time test-steps 145.4 of 120, cpu 296.9, load 39.38 on 32 cores`; every test
  passed, the time line was the only red line.
- `test` 71.9 s of wall time and 149.1 CPU seconds: `19 test binaries: 3619 passed`, in two
  nextest runs (3,048 tests at opt-level 1, 571 at opt-level 0). Inside the clock the task
  `test-split` calls `cargo nextest list` three times (each run's list and the workspace's
  list without a filter) before the two runs.
- `test-collect` 53.6 s and 128.3 CPU seconds: `2 test binaries: 2760 passed`. The step
  runs the tests of swell's library and of `swell::main` a second time, built with the
  feature `collect-every-safe-point` (a garbage collection at every safe point). Its
  slowest tests read 4.90 s
  (`builtins_object::a_lookup_through_fresh_proxies_survives_collections`), 3.57 s
  (`object::builtin_function::tests::holders_give_the_kept_stack_back_its_room_across_a_call`)
  and 2.20 s
  (`object::string::tests::the_step_totals_of_the_sites_held_across_a_call_are_unchanged`),
  over the repository's bound of 2 s for a test in that mode.
- `test-doc` 12.6 s and 10.0 CPU seconds: 8 suites and, in the collect mode, 2 suites, 23
  doc tests each.
- `conform-engine` 3.2 s, `test262-moves-check` 3.2 s, `test-faults` 0.4 s,
  `gate-selftest-check` 0.3 s, `test262-check` 0.2 s. The yardstick read 6.4 s.
- The builds are before the clock: no file under `target/*/deps` changed while the test
  steps ran.

Before that unit the build node read 113.2 s on an earlier head of the same wave. The node
was loaded in this reading (39 runnable on 32 cores). The session that decides for the
operator ruled on 2026-11-30 that the reading counts as it is: a loaded node is what the
gate and the forge see, the step is over its budget, and the story is taken before the next
feature unit. It gave two directions, which the Change below takes.

The wave still adds tests: the stories of slices 13 to 19 that are not merged yet each add
tests to `test` and to `test-collect`.

## Domain relations

- None new.

## Change

Failing check first: `task check-runner` on the base, on the build node, with its
`gate-time` and `gate-cpu` lines, as the reading the unit starts from; and the attribution
below before any cut.

The unit attributes the wall time and the CPU seconds of `test`, `test-collect` and
`test-doc` on the build node: per step the seconds of each command it runs (each `cargo
nextest list`, each nextest run from its first line to its summary, the report tasks after
it), and per run the ten test binaries and the fifty tests with the most CPU seconds. Then
it cuts, the largest measured share first. Two cuts are ordered:

1. The lists leave the clock. The gate lists the tests once, before `gate-time-start` (in
   the build phase, where the binaries are built), and `test-split` reads that list from a
   file under `.out/` in place of its three `cargo nextest list` calls. `test-split` still
   fails, naming the test, when a test is in not exactly one run, and the file is refused
   when it is older than a test binary it lists.
2. `test-collect` in the gate runs the tests whose answer a collection at a safe point can
   change, or a fixed sample of them, and the full run of every test in that mode moves to
   the lane `slow`, as the planted scripts of the gate did. The unit proposes the rule
   that picks the tests (a list in the tree that a check holds complete, a rule on the
   test's module, or a rule on what the test does), shows for it the count of tests kept
   and the CPU seconds, and plants three collector defects of the kinds the mode has found
   in this wave (a value held only in a local across a call that allocates, a trace
   function that skips a field, a weak entry not cleared) to show that the kept tests
   still fail for each. A test over 2 s in the mode is cut to its bound or leaves the
   gate's run with its reason.

Further cuts, where the attribution shows them: a product made once per run and read by
every test (a file keyed by the digest of its sources, or a setup step before the tests);
doc tests that run once where the collect mode cannot change their answer; fewer processes
where one process per test is the cost.

Not changed: the budget of 120 s (`GATE_TIME_BUDGET`) and the entries of
`GATE_CPU_BOUNDS`; no shard, no further forge job, no cache between forge runs; no test
removed from the repository and no assertion dropped; every test still runs in the default
mode in the gate; every test that leaves the gate's `test-collect` runs in the lane `slow`
in that mode, and the lane's path list in the workflow covers the sources those tests
read.

Files, to be confirmed by the unit's first read: `Taskfile.yml` (the tasks `check`,
`build-tests`, `test`, `test-split`, `test-collect`, `test-doc`, `slow`), `taskfiles/`,
`.config/nextest.toml`, `.github/workflows/slow.yml`, `tests/gate/`, and the tests the
attribution names.

## Acceptance

On the build node, `task check-runner` on the head reads `gate-time test-steps` at or
under 90 s of 120 in three runs in a row, each with its load line, at least one of them at
a load over the core count; the head holds every test of the base. Base and head
alternating in one pool job, the CPU seconds of the test steps (`gate-cpu test-steps`) of
the head are at or under 0.65 of the base's. The log of the timed steps holds no `cargo
nextest list`. `19 test binaries: <p> passed` of `test` does not fall. The lane `slow` on
the head runs every test of `test-collect` of the base in the collect mode and passes. The
three planted collector defects each fail a test of the gate's `test-collect`. No test of
the gate's `test-collect` reads over 2 s in its `gate-slowest` lines. `GATE_TIME_BUDGET`
and `GATE_CPU_BOUNDS` are unchanged or lower. `task check-runner` exits 0 on the head.

## As delivered

Delivered on 2026-11-30 by the unit `gatetime` (`impl/gatetime`: `f954f64b`, the correction
`79b10750`, the wave branch taken in `9efa3a1b` and `52363f38`, on the base `1a5c7be2`), read by
one adversary pass and by the coordinator.

- The rule `COLLECT_GATE_FILTER` and the count `COLLECT_GATE_COUNT` are in
  `taskfiles/collect-mode.yml`, not at the top of `Taskfile.yml`: a planted script includes only
  that file, and go-task 3.54 gives the value of an included file over one from the command
  line. The step refuses a value that differs from its line.
- The rule keeps the library tests under `heap::`, the modules `tracing` and `tagged_templates`,
  and every test of `swell` whose full name holds `collect`, `surviv`, `weak`, `finaliz`,
  `sweep`, `garbage`, `safe_point`, `trace`, `root`, `kept`, `keeps`, `held`, `holds`, `freed`,
  `alive` or `await`, or `eval` as a word of its own: 651 of the tests of the merged wave.
  Two library tests of the kept stack's room are left out by name (1.4 to 2.2 s each in the
  mode); the lane runs them.
- Nine planted collector faults each fail a gate test under the rule; with the first rule of
  289 tests three failed tests of the lane only.
- The step fails when fewer than `COLLECT_GATE_COUNT` tests pass. A change that adds such tests
  runs `task collect-gate-count` and commits the line.
- `builtins_object::a_lookup_through_fresh_proxies_survives_collections` walks 10 Proxy levels
  in the gate and 50 under `SWELL_FULL_COUNTS=1`; the module `builtins_object` runs in the
  lane's part `slow-tests` at full counts for that reason.
- The lane `slow` has a new part, `slow-test-collect`: every test of `swell::main` in the
  collect mode that `slow-tests` does not run, each bounded at 20 s of wall time, and the doc
  tests of `swell` in that mode. Together the lane's parts run every test of the mode.
- `build-tests` takes the three lists of the step `test` before the clock starts and writes each
  binary's size and time of change beside its path; the step refuses a list whose binary
  differs.
- Inside the clock the steps call cargo only in three named forms;
  `tests/gate/fixtures/clock.awk` refuses any other.
- Readings of the test steps: 145.4 s of 120 on the base at a load of 39; 27.6, 40.4 and 31.0 s
  on the first delivery at loads of 22 to 35; 17.5, 16.2 and 16.0 s after the correction at
  loads of 13 to 15.
- The lane on the forge read 955.5 s of its 900 before the unit of
  `story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner` and 833.1 s after it, on
  the pushed head of the wave branch; the new part adds 10.6 to 14.3 s on 4 test threads on the
  build node. No bound was raised. The lane with this unit has no forge reading yet.
- `task check-runner` exits 201 on the head as on the base: the expected file of test262 is
  written at the next join.
