---
format: aep.planning-md/3
id: story:ess-target-job-commands
kind: story
status: active
title: The ESS target answers HostEnqueueGenericJob and HostEnqueueTimeoutJob
summary: conformance/ess target.rs, lib.rs and the floors of conform-engine.yml; two tests; no engine source; order 4.
relations:
- decomposes: epic:slice-14-shared-memory
- depends_on: story:atomics-wait-notify-and-wait-async
scope:
- confidence: cited
  path: conformance/ess/src/lib.rs
- confidence: cited
  path: conformance/ess/src/target.rs
- confidence: cited
  path: taskfiles/conform-engine.yml
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:19:05Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:19:05Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

The ESS conformance target of swell (`conformance/ess`, package `swell-conformance`) answers the commands of the model `spec/domains/host.yaml` against the host interface. Two of them, `swell.host.HostEnqueueGenericJob` and `swell.host.HostEnqueueTimeoutJob`, are answered `unsupported` today: the engine had no entry point that issues them, and the target's own text says "slice 14 brings it" (`conformance/ess/src/target.rs`, the module comment at lines 67 and 68, and `later_slice` at line 545; `conformance/ess/src/lib.rs` line 13). `story:atomics-wait-notify-and-wait-async` makes the engine issue both hooks (`Atomics.waitAsync` with a notify or a finite timeout), so the target can answer them. The epic does not name this work; the only source is those code comments, and slice 11 made its ESS target change a story of its own (`ess-target-module-commands`) for the same reason. Waits for `story:atomics-wait-notify-and-wait-async` (it depends on it); order 4, after the three stories of order 3 that carry the engine; `story:slice-14-conformance-close` depends on this story.

The model has no `run_job` command (`spec/domains/host.yaml`: "UNMAPPED: running a generic or timeout job"), so nothing in the target runs a job: the target drops the tokens at the end of the scenario. The story has no case list and no test262 guard: it writes no engine, compiler, parser or runner source.

Line numbers in this body are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: the target maps commands of the existing model onto the existing hooks.

## Change

Failing tests first: the two tests below are written before the code and fail on the base (the two commands answer `unsupported`).

- `conformance/ess/src/target.rs`: the two commands become hooks the target records and a scenario awaits, in the form of `HostEnqueuePromiseJob`. `enum Hook` (line 233) gets two variants; `recorded_hook` (line 610) two arms; `later_slice` (line 545) loses its arm and, with the arm gone, is removed together with its use in the `other =>` arm of `invoke` (line 700 on `ce8b09cb`); the target's host records the `Job` that the two hooks receive with the agent, the realm, the kind and, for the timeout job, `milliseconds`; a scenario that awaits the hook runs a script of the target's own (`Atomics.waitAsync` on a shared `Int32Array` made by the target, then `Atomics.notify` for the generic job, or a finite timeout for the timeout job) so that the engine issues it. The module comment at the head of the file drops the item "the two commands without an entry point yet" (lines 67 and 68).
- `conformance/ess/src/lib.rs`: the sentence at line 13 ("the two job hooks without an entry point until slice 14") drops that item.
- `taskfiles/conform-engine.yml`: after the change, `slot --timeout 30m task conform-engine` is run once; the floor of passed scenarios and `ESS_UNSUPPORTED_MAX` are set to the measured passed count and the measured unsupported count, and neither may move the wrong way (passed not below 24, unsupported not above 36). The lines that hold the two numbers are: the floor 24 in the description (line 9), the summary (line 30) and the awk literal (`if (passed < 24)`, line 92); `ESS_UNSUPPORTED_MAX` in the default of line 5 and in the summary (line 31, "default 36"). The unit changes each of those lines and no other.
- Tests, two in `conformance/ess/src/target.rs` in the form of the tests of the tracker and the promise job (from line 2461 on), each under 1.5 CPU seconds: one for the generic hook (the scenario's script notifies a waiter; the target records one `Job` of kind `Generic` and the scenario passes) and one for the timeout hook (a finite timeout; one `Job` of kind `Timeout` with the `milliseconds` the script gave; the scenario passes). The unit reports the three numbers (passed, failed or errored, unsupported) of `task conform-engine` before and after.
- Rules this story carries ("Tests stay fast" of the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, the gate's test steps end within 120 s; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); builds and tests go through the pool (`cargo` is the shim, anything else that compiles or tests gets `slot`), a script that only measures, probes or waits runs without the prefix; the unit times each test before it adds it and names each one over 1 CPU second; no network request and no model call; no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in the target's two arms; no Python in any command; intermediate files in the scratch directory. The unit runs the tests of its own change, never the whole gate and never a whole-workspace test run.
- For the coordinator, in `for-coordinator.md` of the unit's scratch directory: the outcome line for the epic, "The ESS target answers `HostEnqueueGenericJob` and `HostEnqueueTimeoutJob` and `task conform-engine` holds the measured floors."; no `CHANGELOG.md` entry, no new host requirement number.

Writes: `conformance/ess/src/target.rs` (the two arms, the hook variants, `later_slice` removed, the module comment, two tests), `conformance/ess/src/lib.rs` (the sentence at line 13), `taskfiles/conform-engine.yml` (the lines of Change). Order 4, built at the same time as no other story of the slice. Depends on `story:atomics-wait-notify-and-wait-async`. Not written: every engine, compiler, parser and runner source file, `conformance/test262/`, `docs/design/`, `CHANGELOG.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Requirements

No host requirement. No public name of the host interface changes.

## Acceptance

`cargo nextest run --locked -p swell-conformance` exits 0 and counts the 2 new tests (none on the base); `slot --timeout 30m task conform-engine` exits 0 with passed at least 24 and unsupported at most 36; the floor and the ceiling are the measured ones: `grep -n 'fewer than' taskfiles/conform-engine.yml` prints the lines 9, 30 and 92 with the measured passed count where 24 stood, `grep -n 'ESS_UNSUPPORTED_MAX' taskfiles/conform-engine.yml` prints the lines whose default is the measured unsupported count, and the report quotes both outputs; `git grep -n 'slice 14' -- conformance/ess/src` prints nothing. `slot task clippy` exits 0. The report gives each new test's CPU seconds and the three numbers of `task conform-engine` before and after.

## Out of scope

Any engine, compiler, parser or runner source file; a `run_job` command in the model; the waiter list and `Atomics.waitAsync` (`story:atomics-wait-notify-and-wait-async`); the test262 lines and section 12 (`story:slice-14-conformance-close`).
