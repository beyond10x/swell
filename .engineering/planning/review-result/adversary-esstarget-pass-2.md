---
format: aep.planning-md/3
id: review-result:adversary-esstarget-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit esstarget: red, 6 cases, 1 failing, 3 findings, 1 mutant the tests miss'
relations:
- reviews: story:ess-target-module-commands
revision: 1
---
Adversary pass 2 on the unit esstarget of wave big-3, on impl/esstarget at 9dc3f026 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: esstarget
verdict: red
cases: executed 29→35, red 1
origin: introduced 3, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/esstarget/adversary-2 (job script, logs, copies of target.rs)
needs-coordinator: yes
```

Pass 2 is red on one case. On `9dc3f026`, a load that was already finished, finished again on a faulted agent, answers `no-load`; the model answers `faulted`. Separately, the unit's own tests miss one mutant of the new check order, which one of my cases kills. The acceptance holds, and the 60 scenarios did not move.

**N1. A finished load, finished again on a faulted agent, answers `no-load`.** `target.rs:1460`.
- The model keeps a finished load as a row in state `Finished`, so its `no-load` branch (for an id it holds nothing for) does not apply. On a faulted agent the model's `faulted` answers.
- Case `adversary2_a_finished_load_finished_again_on_a_faulted_agent_is_faulted` is red: `left: Ok("no-load swell.host.NotHeld")`, `right: Ok("faulted swell.host.Faulted")`.
- On an alive agent the model has no branch for a finished load at all; ruling 3 keeps `no-load` there.
- Nothing in today's suite reaches it. Introduced.

**N2. Moving the faulted check before `no-load` breaks no test of the unit.** Same line, mutant X1. The ruling's order is no-load, no-agent, faulted. With X1, all 26 of the unit's tests stay green. Only my case `adversary2_an_unknown_load_on_a_faulted_agent_is_no_load` fails (it is green on the head). Introduced.

**N3. A module command on a faulted agent, not forced, answers differently from the model.** `target.rs:1253`.
- With the agent's own module, the target answers `faulted`, and the unit's test at lines 2891-2895 asserts that. The model gives `faulted` only when forced (its `external`, `before_row` branch); otherwise it answers by the module's state.
- With a module of another agent, the target answers `unsupported` and its reason names `ForeignHandle`. The interface would answer `Err(Faulted)` first (HOST-48).
- No scenario can arrange a faulted agent with a module. Note, introduced.

**Pass 1 findings:**
- F1, F2, F3, F4, F5: closed. My cases are green under the unit's names.
- F6: stands by ruling. The two lines on `awaited_settle` say what the checkpoint does ("runs every queued promise job of the agent, a script's too, with no command of the scenario").
- F7, F8, F9, F10, F11: stand by ruling. They need files under `spec/`.
- F12: closed. The reason names HOST-58 (no marker) and HOST-61 (the marker on `LoadRequestedModules`).
- F13: stands. The lowest of my readings is 1.110 s, just under 1.125, on a node loaded enough to double the step's wall time; the unit read 0.883 to 0.923.

**1. Cases as the unit took them over.** Nothing was weakened. Each one was strengthened: the HOST-153 reason is checked, requests are checked to stay held, the module is checked to stay `New`, the load's own agent finishes it, the `NotJsonModule` arm (HOST-64) and the `kind` key (HOST-58) are asserted, and the referrer and specifier are compared. The settle case was removed by ruling. The unit's two changed tests still hold `no-load` for an id nobody holds, `no-load` for a second finish of a finished load, and `no-module` for an id nobody holds, now on both agents.

**3. Pairs of conditions, model against target:**

| Pair | Model | Target |
|---|---|---|
| Finish: unknown load on a faulted agent | `no-load` | `no-load` (my case) |
| Finish: held load of another agent on a faulted agent | `faulted` | `faulted` |
| Finish: unknown agent | `no-agent` | `no-agent` |
| Finish: finished load on a faulted agent | `faulted` | `no-load` (N1) |
| Load, link, evaluate: unknown module on a faulted agent, not forced | `no-module` | `no-module` |
| Load, link, evaluate: the same, forced | `faulted` | `faulted` |
| Load, link, evaluate: unknown agent with a held module | by state | `unsupported` |
| Load, link, evaluate: faulted agent with a module of another agent | by state | see N3 |
| `ParseModule`: no realm on a faulted agent | `no-realm` | `no-realm` |
| `ParseModule`: realm of another agent on a faulted agent | `faulted` | `faulted` (HOST-48) |

**4. The `unsupported` arm for another agent.**
- It is reached by another held agent, and, for the three module commands, by an id nobody holds; those commands have no `no-agent` branch. The finish answers `no-agent` before that arm.
- Nothing moves. The load stays held and its own agent finishes it. A module refused for another agent is then loaded, linked and evaluated by its own agent (`adversary2_a_module_refused_for_another_agent_is_run_by_its_own`, green).
- The 24 passed and 36 unsupported scenarios are the same names as in pass 1 (`diff` of both lists empty). The reasons group as 27 HOST-31, 2 budget on an empty queue, 2 checkpoint `engine-fault`, and one each of the other five.

**5. The attribute `type`.**
- A key and a value written with escapes (`"t\u0079pe"`, `'js\u006fn'`) arrive as `{key: type, value: json}`, which matches `swell.host.ImportAttribute` (two Strings), both in the input and in the `ModuleLoadRequested` payload. Two attributes cannot reach the hook: `type` is the only supported key, and writing it twice is an early error.
- A JSON request and a plain request in one graph are awaited in source order under rising load ids.
- After `NotJsonModule` the request is still held. A finish with no module then answers `failed ModuleLoadEnded(Failed)`, and the next finish `no-load`.
- The key `kind` rejects the graph, and the reason names HOST-58.
- The two arms the unit calls unreachable are unreachable. `FinishErrorKind::Faulted` comes after the target's own `state()` check. `ForeignHandle` comes after the checks on the load's agent and the module's agent. The only call into the agent in between is the `with_cx` that makes the thrown value; if its safe point faulted the agent, that call would end in an adapter error before the finish is called.

**6. The record.**
- `import()` is still refused by the parser (`crates/syntax/src/lib.rs:31`), so no script or realm referrer reaches the hook in this tree.
- The hooks of `ConformanceHost` only push records and parse nothing, and no command calls `parse_json_module`. So every referrer carries the target's `ModuleName`.
- One source parsed twice gives two ids, and each request names its own referrer (`adversary2_a_source_parsed_twice_names_each_referrer`, green).
- The await arm has no `with_cx` and no call into the agent. It takes the request off only after every check. A refused await (a specifier with a lone surrogate, HOST-35) keeps the request first, and the next await answers the same request (`adversary2_a_refused_await_keeps_its_request_first`, green).
- No other arm reads the [[HostDefined]] value, and the `import.meta` hooks are the defaults.

**7. Mutants.** Each was planted in the job's copy, run, and put back; `cmp` was equal at the end.
- X1 (faulted check before `no-load`): only my case fails (N2).
- X2 (the held load dropped on the HOST-153 refusal): `a_held_load_finished_on_another_agent_is_unsupported` and `a_load_the_hook_asked_for_is_awaited_then_finished_once` fail.
- X3 (no [[HostDefined]] given, and the referrer taken from the agent's first module): `a_load_the_hook_asked_for_is_awaited_then_finished_once` and `adversary2_a_source_parsed_twice_names_each_referrer` fail.

**8. The acceptance on the head.** One job: `slot --timeout 30m --fetch .out/adv2 sh adversary_work/job.sh`.
- `task suite` exit 0: `60 scenario(s) (10 authored), 41 refusal(s)`.
- `conform-engine` twice, exit 0, wall 4871 and 4505 ms. The job waited in the queue and the node was loaded; the unit read 2119 and 2162 ms. Both runs printed the three `planted defect refused` lines, `3 test binaries: 29 passed, 0 failed, 0 ignored`, and `60 scenarios: 24 passed, 0 failed, 0 error, 36 unsupported`.
- Floor grep 1, maximum grep 1. `task clippy` exit 0. `cargo fmt --check` exit 0 for both workspaces.
- CPU of the link test alone: 1.293, 1.110 and 1.161 s.
- `git diff --name-only 11b6b0bc..HEAD` gives the four files. `grep -c adversary_` gave 0 before my cases.
- I read the 135 library lines of `git diff 62064344..HEAD -- conformance/ess/src`: no `unsafe`, `unwrap`, `expect`, panic, unchecked index or new dependency.
- The `lib.rs` sentences and the "What the target answers `unsupported`" list match the code (HOST-153 for a held module and a held load, HOST-58, the attribute `type`).

**Cases added.** Six, uncommitted, in `conformance/ess/src/target.rs` lines 3297 to 3509, run through `cargo fmt`. `git status --short` shows only ` M conformance/ess/src/target.rs`.
- Red: `adversary2_a_finished_load_finished_again_on_a_faulted_agent_is_faulted`.
- Green: `adversary2_an_unknown_load_on_a_faulted_agent_is_no_load`, `adversary2_a_module_refused_for_another_agent_is_run_by_its_own`, `adversary2_json_requests_are_awaited_in_order_and_failed_after_a_hand_back`, `adversary2_a_source_parsed_twice_names_each_referrer`, `adversary2_a_refused_await_keeps_its_request_first`.
- Each runs in 0.013 to 0.015 s.

**Not attacked:** a finish with a real JSON module (the target has no command that parses one); a script or realm referrer (refused by the parser); the unit's R1 to R5 mutants again.

```findings
- file: conformance/ess/src/target.rs
  line: 1460
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A load already finished, finished again on a faulted agent, answers no-load, though the model keeps the load as a row in state Finished and answers faulted.
- file: conformance/ess/src/target.rs
  line: 1460
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Moving the faulted check of FinishLoadingImportedModule before no-load (mutant X1) leaves every test of the unit green; only adversary2_an_unknown_load_on_a_faulted_agent_is_no_load fails over it.
- file: conformance/ess/src/target.rs
  line: 1253
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: On a faulted agent with no forced outcome, a module command answers faulted for the agent's own module, where the model answers by the module's state, and unsupported citing ForeignHandle for a module of another agent, where the interface answers Faulted first (HOST-48).
```
