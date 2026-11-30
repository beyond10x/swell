---
format: aep.planning-md/3
id: story:the-gate-builds-the-release-runner-only-for-a-step-that-reads-it
kind: story
status: draft
title: The gate builds the release runner only for a step that reads it
summary: The gate still builds the release runner of test262 for planted scripts that no longer run in it. Left open by the gate-room unit. Backlog, after the planned waves.
revision: 1
---
## Context

Left open by the unit of
`story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge` (wave big-4) on
2026-11-30.

- Since that unit the planted scripts under `tests/gate/` run in the lane `slow` and by
  hand (`task gate-selftest`); the gate compares a digest of their sources
  (`gate-selftest-check`) and runs none of them.
- The task `build-tests` of the gate still builds the release runner of test262
  (`build-test262-runner`) before `gate-time-start`. Six planted scripts run that runner on
  planted tests. With the scripts out of the gate, the build serves a later
  `task gate-selftest` by hand and the gate's own test262 step, if that step reads the
  release runner.
- The build is not a timed test step. It costs a release build in the gate whenever the
  sources of the runner changed.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: read which steps of the gate use
the release runner; if none does, the build moves to the tasks that run the planted
scripts (`gate-selftest`, the lane `slow`), which then build what they read.

## Acceptance

To be written when the story is planned. At least: the gate's log of a change to the
runner's sources shows no release build that no step of the gate reads; `task
gate-selftest` on a tree with no release runner builds it and passes; the lane `slow`
passes on the forge.
