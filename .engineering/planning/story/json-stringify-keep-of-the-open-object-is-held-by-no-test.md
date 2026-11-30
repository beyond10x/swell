---
format: aep.planning-md/3
id: story:json-stringify-keep-of-the-open-object-is-held-by-no-test
kind: story
status: draft
title: JSON.stringify's keep of the open object is held by no test
summary: JSON.stringify without its keep of the object it has open fails none of the 2,784 tests of the mode with a collection at every safe point; one test that only the kept stack carries is missing.
revision: 1
---
## Context

Found by the adversary of
`story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node` (wave big-4) on
2026-11-30. The defect is older than that unit: it is a gap of the tests, not of the code.

- The pass planted ten faults in what the collector reaches, each built once in the mode with a
  collection at every safe point, and ran all 2,784 tests of that mode.
- One fault failed no test, in the gate or in the lane `slow`: `JSON.stringify` drops its keep
  of the object it has open (`crates/swell/src/builtins/json/mod.rs:617`).
- The nine others failed between 3 and 1,391 tests each.

This draft is filed in the backlog. No wave takes it before the planned waves are delivered.

## Change

To be written when the story is planned. The direction: one test of `JSON.stringify` in which
only the kept stack holds the open object while code of the script runs (a `toJSON`, a getter or
a replacer that allocates), named so that the gate's collect step keeps it. The other keeps of
`builtins/json/` are read for the same gap, each with a planted fault.

## Acceptance

To be written when the story is planned. At least: the fault of the context fails a named test
in the mode with a collection at every safe point, and that test is among the tests the gate's
collect step runs; the test stays under 2 CPU seconds in that mode.
