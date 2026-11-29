---
format: aep.planning-md/3
id: story:the-module-scenarios-hold-the-settle-and-the-finish
kind: story
status: draft
title: The module scenarios of the ESS suite hold the settle and the finish
summary: The authored module scenario states no checkpoint before its settle and does not see whether the module settled; no scenario runs FinishLoadingImportedModule; seven module outcomes are in no passed scenario. Backlog, found by the adversary of the ESS target unit of wave big-3.
revision: 1
---
## Context

Found by the adversary of `story:ess-target-module-commands` (wave big-3, slice 11) on
2026-11-29, on the unit's branch cut from `wave/big-3` at `11b6b0bc`; the suite is the one
`task suite` synthesizes there (`60 scenario(s) (10 authored), 41 refusal(s)`, ess 0.97.4).
Each point is a file under `spec/`, which that story did not write.

- The target makes a checkpoint the scenario does not state.
  `spec/scenarios/module-with-top-level-await.yaml` awaits `AsyncModuleExecutionSettled`
  right after `EvaluateModule` answered `waiting`, with no `PerformMicrotaskCheckpoint`
  between them. So the target (`conformance/ess/src/target.rs`, the await of the settle)
  runs a checkpoint of its own before it reads the status, as that story ordered. That
  checkpoint runs every queued promise job of the agent with no command of the scenario; in
  the model a job runs only at `PerformMicrotaskCheckpoint`.
- The scenario does not see whether the module settled. A target whose await answers
  `settled` with no checkpoint and no read of the status passes it: its last step, a second
  `EvaluateModule`, expects `already-evaluated`, which the model answers for
  `EvaluatingAsync` and for `Evaluated` alike.
- The last step's `events: []` (line 113) compiles to no check: a target that emits
  `ModuleStatusChanged` at `already-evaluated` passes.
- Of the outcomes of the module commands, `evaluated`, `already-linked`, `already-loaded`,
  `loading`, `not-linked`, `threw` and `memory-budget` are in no passed scenario; a target
  that reports `evaluated` as `waiting` passes the suite. Unit tests of the target hold them.
- `FinishLoadingImportedModule` is in no scenario, and it can be: an authored scenario that
  finishes a load id nobody holds (outcome `no-load`, error `swell.host.NotHeld`) validates
  with ess 0.97.4 and passes on the target. `HostLoadImportedModule`, `ModuleLoadRequested`
  and `ModuleLoadEnded` cannot be stated: an authored awaited `HostLoadImportedModule` is
  refused with ESS-AUTHOR-045 and ESS-AUTHOR-019, and synthesis writes no load step.
- A module command on a faulted agent: the interface answers `Err(Faulted)` first (HOST-48)
  and the target reports `faulted`; the model states `faulted` for `LoadRequestedModules`,
  `LinkModule` and `EvaluateModule` only as a forced outcome and otherwise answers by the
  module's state. No scenario arranges a faulted agent with a module.
- 27 synthesized module scenarios are `unsupported` at their first step: `ParseModule`
  `parsed` creates its realm on one agent and parses on another, which the interface
  answers `Err(ForeignHandle)` (HOST-31). `spec/domains/host.yaml` says why in the comment
  above `swell.host.ParseModule` (lines 707 to 711): the guard `foreign-realm` that
  `ParseScript` has (lines 590 to 592) would state the case, but synthesis then arranges
  no `parsed` at all (ESS-SYNTH-003).

The story's acceptance asked for one passed scenario per command and per event of the
module lifecycle; it closed with the load hook, its two events and the finish covered by
unit tests of the target only. This draft is filed in the backlog. No wave takes it before
the planned waves are delivered.

## Change

To be written when the story is planned. The direction:

- `module-with-top-level-await.yaml` states a `PerformMicrotaskCheckpoint` between the
  `waiting` evaluation and the await of the settle, and the target's await of
  `AsyncModuleExecutionSettled` then only reads the status and makes no checkpoint.
- A step after the settle that an unsettled module answers differently (a module that
  imports the first one and evaluates to `evaluated`, or what the model offers then), so
  that a settle that settles nothing fails the scenario.
- One authored scenario for `FinishLoadingImportedModule` with the outcome `no-load`.
- Authored scenarios for the outcomes no synthesized scenario reaches on one agent:
  `evaluated`, `already-linked`, `already-loaded`, `not-linked`, `threw`.
- The 27 scenarios and the three names no scenario can state are limits of the toolchain:
  the story records the ess version it reads them on, and takes them up when a version of
  ess arranges a realm of the calling agent under a `foreign-realm` guard or admits an
  awaited step that creates its record.
- Each new or edited scenario file needs the admission the repository's rules name for
  scenario files, asked for by the coordinator with the paths and checksums.
- The floor of passed scenarios and the maximum of unsupported ones in
  `taskfiles/conform-engine.yml` follow the new counts, and each new scenario is shown to
  fail on a planted defect of the arm it holds.

## Acceptance

To be written when the story is planned. At least: `task conform-engine` passes with the
new counts; the target makes no checkpoint outside `PerformMicrotaskCheckpoint`; a target
whose settle reads no status fails a scenario.
