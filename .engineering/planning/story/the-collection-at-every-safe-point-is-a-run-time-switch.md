---
format: aep.planning-md/3
id: story:the-collection-at-every-safe-point-is-a-run-time-switch
kind: story
status: draft
title: The collection at every safe point is a run-time switch
summary: 'The lane slow compiles the library of swell 10 times because a collection at every safe point is a cargo feature; a switch of the agent needs one build. A change of architecture: the operator decides. Backlog.'
revision: 1
---
## Context

Found by the second round of `story:the-slow-lane-has-room-under-its-bound` (wave big-4)
on 2026-11-29, on the forge run 46310840370 and on the build node.

- A collection at every safe point is a build mode today: the cargo feature of the crate
  `swell` that the lane `slow` and the gate's collect step turn on. The feature is named
  at 264 sites in 132 files, among them the plain loop of the interpreter and the paths of
  the collector that run for every allocation.
- Because it is a build mode, the lane `slow` compiles the library of `swell` 10 times.
  The builds `lib` and `collect` take 251.5 of 471.7 s of the lane's background build
  time (53 %), and the collect units at optimisation level 0 are part of the 49 s step
  `slow-tests`.
- A switch read at run time (a field of the agent's limits, off by default) needs one
  build for both modes. It removes 5 compile units from the lane.

This is a change of architecture: a build mode becomes a mode of the agent, and the plain
loop reads one more field at every safe point. The operator decides whether it is done.
This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the feature goes; the agent
carries the switch; the gate's collect step and the lane's collect steps set it through
the test support and the test262 runner; the cost of the read in the plain loop is
measured before and after on the benchmark set, and a loss over the bound the story
names holds the change.

## Acceptance

To be written when the story is planned. At least: the lane `slow` and the gate build the
library of `swell` once per optimisation level; every test that ran under the feature
runs under the switch with the same outcome; the benchmark set reads no loss over the
named bound with the switch off; the count of compile units of the lane is printed by
the lane and read by a gate self-test.
