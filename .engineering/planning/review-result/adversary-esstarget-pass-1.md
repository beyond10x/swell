---
format: aep.planning-md/3
id: review-result:adversary-esstarget-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit esstarget: red, 9 cases, 6 failing, 13 findings, 3 mutants the suite misses'
relations:
- reviews: story:ess-target-module-commands
revision: 1
---
Adversary pass 1 on the unit esstarget of wave big-3, on impl/esstarget at 62064344 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: esstarget
verdict: red
cases: executed 21→30, red 6
origin: introduced 7, pre-existing 5, undecided 0
wrote-outside-worktree: <scratch>/wave3/esstarget/adversary-1 (job scripts, logs, the two probe scenarios, copies of the files)
needs-coordinator: yes
```

The unit's acceptance numbers hold. Six of my nine cases fail, though, and four of the unit's own claims hold only in part. Three findings need a decision on the story or the model (F2, F3, F6), and two need a scenario added under `spec/`, which needs an admission (F7, F10).

**F1. A failed finish on a faulted agent gives an error, not `faulted`.** `target.rs:1432`. With no `module_id`, the target makes the thrown TypeError through `with_cx` before the call. A faulted agent refuses that, so the target reports an adapter failure (`unavailable`), which the runner counts as `error`. The model answers `faulted` first. Case `adversary_a_failed_finish_on_a_faulted_agent_is_faulted` is red with `left: Err((false, "making the thrown value ... Err(Faulted)"))`. Nothing in today's suite reaches it, because synthesis writes no load step. Introduced.

**F2. A held module named with another agent, or an unknown one, answers `no-module`.** `target.rs:1192-1195`. `no-module` is the model's branch for a module id it does not hold. `swell.host.Module` has no agent, and the three commands have no `no-agent` branch, so for a held module the model answers by the module's state. The interface would answer `ForeignHandle` (HOST-153), which the model has no outcome for: that is `unsupported`, as the target already does for a script of another agent (HOST-45). The story asked for this behaviour. Case `adversary_a_held_module_named_with_another_agent_is_not_no_module` is red with `Ok("no-module swell.host.NotHeld")`. Introduced.

**F3. A held load finished on another agent answers `no-load`.** `target.rs:1405`. `swell.host.ModuleLoad` has no agent either, so the model says `finished` or `failed`, and the interface says `ForeignHandle` (HOST-153). The unit named this itself and followed its brief. Case `adversary_a_held_load_finished_on_another_agent_is_not_no_load` is red with `Ok("no-load ...")`. Introduced.

**F4. No request with an import attribute can ever load.** `target.rs:232`. `ConformanceHost` keeps the default empty list of supported import attributes, so `with { type: 'json' }` rejects the whole graph (HOST-58) and the target answers `unsupported`. The attribute mapping in `awaited_load` (lines 1337-1349) and the `NotJsonModule` arm can never run, and the JSON-modules dependency the story names is moot. Case `adversary_a_json_request_is_requested_with_its_attribute` is red with `Err("... graph's promise is rejected ... HOST-58")`. Introduced.

**F5. A load requested before a fault and awaited after it is an adapter error, and the request is lost.** `target.rs:1321`. `take_load` removes the request before `module_id_of` reads the referrer through `with_cx`, which a faulted agent refuses. The model's only outcome here is `requested`. Case `adversary_a_load_recorded_before_a_fault_is_not_an_adapter_failure` is red with `Err(Unavailable { ... Err(Faulted) })`. Introduced.

**F6. The settle await runs promise jobs that no command asked for.** `target.rs:872`. To read `AsyncModuleExecutionSettled`, the target makes its own checkpoint, which runs every queued job of the agent. In the model a job runs only at `PerformMicrotaskCheckpoint`. Case `adversary_a_settle_runs_no_job_the_scenario_did_not_ask_for` is red: the check script answers `Ok("threw")` instead of `completed`. Under mutant M2 (no checkpoint) that case passes. The story ordered this design, so a fix needs `module-with-top-level-await` to state a checkpoint before the await. Introduced.

**F7. `module-with-top-level-await` passes over a settle that settles nothing.** `spec/scenarios/module-with-top-level-await.yaml:94`. Mutant S3 removes both the checkpoint and the status read from `awaited_settle`: still 24 passed. The second `EvaluateModule` answers `already-evaluated` for `EvaluatingAsync` and `Evaluated` alike, so no step sees whether the module settled. The report's claim that this scenario covers `AsyncModuleExecutionSettled` is nominal. Pre-existing.

**F8. The scenario's `events: []` checks nothing.** `module-with-top-level-await.yaml:113`. Mutant S2 makes `already-evaluated` emit `ModuleStatusChanged`: still passed. The step compiles to `expect_no_error` only. Pre-existing.

**F9. Most module outcomes have no passed scenario.** `target.rs:1575`. Mutant S4 reports `evaluated` as `waiting`: still 24 passed. `evaluated`, `already-linked`, `already-loaded`, `loading`, `not-linked`, `threw` and `memory-budget` are held only by unit tests. The cause is F11. Pre-existing.

**F10. `FinishLoadingImportedModule` can be covered by a passed scenario.**
- An authored probe (`adversary-finish-of-no-load.yaml`, `no-load` on a literal load id) validates with ess 0.97.4. On the unit's target it gives `passed swell.host/authored/adversary-finish-of-no-load`.
- The report's "synthesis refuses them" holds only for `HostLoadImportedModule`, `ModuleLoadRequested` and `ModuleLoadEnded`. The probe with an awaited `HostLoadImportedModule` is refused with `refusal[ESS-AUTHOR-045]` and twice `ESS-AUTHOR-019` (`load` is named before anything binds it).
- That scenario under `spec/scenarios/` needs an admission. Introduced (the unit's claim).

**F11. The 27 synthesized module scenarios arrange a realm of another agent.** `spec/domains/host.yaml:712`.
- `ParseModule/outcome/parsed` creates its realm on one agent and parses on another (`agent-138601` in a realm of `agent-1635481`).
- The target's `unsupported` (HOST-31) is right.
- The cause is the model: `ParseModule` lacks the `foreign-realm` guard that `ParseScript` has at lines 590-592. Its comment at lines 707-711 says the guard would make synthesis drop these scenarios (ESS-SYNTH-003), as it drops `ParseScript`'s `parsed`.
- So neither way gives a passing scenario; this is a toolchain limit. Pre-existing.

**F12. A rejected load promise answers `unsupported`, though the model has an outcome that holds.** `target.rs:1250`. The model's `loading` (module stays `New`) holds by its effect. The marker the target cites names HOST-39, -60 and -61, not HOST-58. A judgement call. Introduced.

**F13. Each planted-defect test runs the shipped suite again.** `planted_defect.rs:114`.
- The suite text is parsed once per run, twice per test, so the identical shipped run happens three times.
- CPU of the link test: 1.251, 1.147 and 0.956 s, under the 1.5 s bound. One runner pass costs 0.45 to 0.73 s.
- Pre-existing helper; the unit added a third caller.

**Cases added** (uncommitted, `conformance/ess/src/target.rs` lines 2828 to 3184, run through `cargo fmt`):
- Red: `adversary_a_failed_finish_on_a_faulted_agent_is_faulted`, `adversary_a_held_module_named_with_another_agent_is_not_no_module`, `adversary_a_held_load_finished_on_another_agent_is_not_no_load`, `adversary_a_json_request_is_requested_with_its_attribute`, `adversary_a_load_recorded_before_a_fault_is_not_an_adapter_failure`, `adversary_a_settle_runs_no_job_the_scenario_did_not_ask_for`.
- Green:
  - `adversary_a_finish_with_a_module_on_a_faulted_agent_keeps_its_load`
  - `adversary_two_requests_of_one_module_are_awaited_and_finished_in_order`: load ids rise; the mismatched finish is put back under the same id.
  - `adversary_a_settle_waits_throws_or_is_cut_without_an_adapter_failure`: a promise nothing resolves gives `NotIssued` twice with no loop; a late throw gives `settled`; a cut job and a cut evaluation give no adapter error.
- All are under 0.21 s.

`git status --short` now shows only ` M conformance/ess/src/target.rs`. My in-tree helper directory and `.out/adv` were copied to the work directory and removed.

**Commands, two pool jobs:**
- Job A (unit's head; `slot --timeout 30m --fetch .out/adv sh adversary_work/job-a.sh`):
  - `task suite` exit 0: `60 scenario(s) (10 authored), 41 refusal(s)`.
  - `conform-engine` twice, exit 0, wall 2549 and 2482 ms. Each printed the three `planted defect refused` lines, `3 test binaries: 21 passed`, and `60 scenarios: 24 passed, 0 failed, 0 error, 36 unsupported`.
  - Floor grep 1, maximum grep 1. `task clippy` exit 0. `cargo fmt --check` exit 0 for both workspaces.
  - Over the planted link, the one failed scenario is `module-with-top-level-await`: `LinkModule` leaves the module unlinked, so the next `EvaluateModule` answers `not-linked` where `waiting` is expected.
- Job B (mutants planted in the job's copy, put back, `cmp` equal at the end):
  - The unit's M2, M5 and M9 are each killed by their own unit test.
  - S1 (wrong status in the `linked` event), S5 (`loaded` without its event), S6 (`no-realm` answered `no-agent`) and S7 (wrong error on `no-module`) each fail their scenario.
  - S2, S3 and S4 pass (F8, F7, F9).
  - P1 (the planted linker links) makes the planted test fail with `no scenario failed over a target whose link does nothing`.
- Read-only checks:
  - `#[test]` in `planted_defect.rs`: 3. `slice 11 (modules)` grep: nothing. `git log` over `crates spec`: nothing. `git diff --name-only`: the 3 files.
  - The 36 unsupported group as 27 HOST-31, 1 `ParseModule` `memory-budget`, and 8 older. None says "later slice".
  - Library lines added in `target.rs`: 935. No `unsafe`, `unwrap`, `expect`, panic or unchecked index; no new dependency.
  - The four load commands and events appear in no step of the suite, though their names appear 50 times in its declarations.

**Not attacked:** a load whose referrer is `import()`; a module that is `Linking` or `Evaluating` seen from a hook (`ConformanceHost` has no host function to get there); timings in the collect-every-safe-point mode; the stale `lib.rs` documentation.

```findings
- file: conformance/ess/src/target.rs
  line: 1432
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A FinishLoadingImportedModule with no module_id on a faulted agent makes the thrown TypeError through with_cx first and reports an adapter failure, where the model answers faulted.
- file: conformance/ess/src/target.rs
  line: 1194
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A module the scenario holds, named with another or an unknown agent, answers the model's unknown_instance outcome no-module, where the model answers by the module's state and the interface by ForeignHandle (HOST-153), which is unsupported as for a script of another agent.
- file: conformance/ess/src/target.rs
  line: 1405
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A held load finished on another agent answers no-load, though swell.host.ModuleLoad has no agent and the model answers finished or failed while the interface answers ForeignHandle (HOST-153).
- file: conformance/ess/src/target.rs
  line: 232
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: ConformanceHost lists no supported import attribute, so every request with an attribute (a JSON request) rejects the graph and is unsupported, and the attributes mapping of awaited_load and the NotJsonModule arm are unreachable.
- file: conformance/ess/src/target.rs
  line: 1321
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A load request recorded before the agent faulted and awaited after it is taken off the host record and then reported as an adapter failure from with_cx, where the model has only requested.
- file: conformance/ess/src/target.rs
  line: 872
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The await of AsyncModuleExecutionSettled makes a checkpoint of its own that runs every queued promise job of the agent, a job the model runs only at PerformMicrotaskCheckpoint, so a script's job runs with no command.
- file: spec/scenarios/module-with-top-level-await.yaml
  line: 94
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: pre-existing
  message: The scenario passes over a target whose settle answers settled with no checkpoint and no status read (mutant S3, 24 passed), so it does not hold the AsyncModuleExecutionSettled arm the report says it covers.
- file: spec/scenarios/module-with-top-level-await.yaml
  line: 113
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The step's empty events list compiles to no absent-event check, so an already-evaluated that emits ModuleStatusChanged still passes (mutant S2).
- file: conformance/ess/src/target.rs
  line: 1575
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: A target that reports evaluated as waiting passes the suite (mutant S4); evaluated, already-linked, already-loaded, loading, not-linked, threw and memory-budget of the module commands are held by unit tests only.
- file: .engineering/planning/story/ess-target-module-commands.md
  line: 68
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: An authored FinishLoadingImportedModule no-load scenario validates with ess 0.97.4 and passes on the unit's target, so the command can have a passed scenario, and only HostLoadImportedModule, ModuleLoadRequested and ModuleLoadEnded are refused (ESS-AUTHOR-045, ESS-AUTHOR-019).
- file: spec/domains/host.yaml
  line: 712
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: pre-existing
  message: ParseModule lacks the foreign-realm guard ParseScript has (lines 590-592), so synthesis arranges a realm of another agent in all 27 module scenarios and the target rightly answers unsupported (HOST-31), while adding the guard drops them (ESS-SYNTH-003).
- file: conformance/ess/src/target.rs
  line: 1250
  category: judgement
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A rejected load promise (HOST-58) answers unsupported citing a marker that names HOST-39, HOST-60 and HOST-61 only, though the model's loading, which keeps the module New, holds by its effect.
- file: conformance/ess/tests/planted_defect.rs
  line: 114
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: Each planted-defect test parses and runs the suite twice and repeats the identical shipped run, three times in all, at 0.96 to 1.25 CPU seconds per test against 0.45 to 0.73 for one runner pass.
```
