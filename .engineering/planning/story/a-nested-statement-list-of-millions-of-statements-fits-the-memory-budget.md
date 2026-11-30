---
format: aep.planning-md/3
id: story:a-nested-statement-list-of-millions-of-statements-fits-the-memory-budget
kind: story
status: draft
title: A nested statement list of millions of statements fits the memory budget
summary: A list nested in a block, function body, arrow body, case clause, static block or try block holds one entry per statement on the walk stacks; six adversary cases end on the memory budget. Backlog, after the planned waves.
revision: 1
---
## Context

Measured by the adversary pass on the unit of
`story:a-script-of-millions-of-statements-fits-the-memory-budget` (wave big-4) on
2026-11-30, on that unit's head `f2f797a7` and on its base `715be40c`.

- That story made the walks of the top-level statement list of a Script or Module hold a
  bounded number of entries, so a flat script of millions of statements parses, is checked
  and compiles inside the memory budget.
- A statement list nested in a block, a function body, an arrow body, a `case` clause, a
  class static block or a `try` block still puts one entry per statement on the walk
  stacks. Six cases, one per context, each with 65,535 empty blocks in the nested list and
  the room the flat list needs, end `Terminated(MemoryBudget)` where the flat list of the
  same length ends `Normal("undefined")`.
- The sites that push one entry per statement, found by reading and not isolated one by
  one: `crates/syntax/src/early.rs` near lines 412, 982, 1086 and 1449;
  `crates/syntax/src/scope.rs` near lines 366 and 434, through `push_body` near line 305
  (two entries per statement).
- The fault is older than the story: the base pushes the same entries, and the story's
  text claims the flat list only.
- It is reached by any source with a very long list in one of those contexts: a Script, a
  Module, an `eval` source and a `Function` constructor body. The run ends on the memory
  budget, which the host sets; no limit is passed.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the walks of the early errors and
of the scope analysis go through a nested list in place, as they go through the top list
since the story named above (an index into the list on the walk stack, not one entry per
statement), in each of the six contexts and in a module body.

## Acceptance

To be written when the story is planned. At least: the six cases of the adversary pass
(a list of 65,535 empty blocks in a block, a function body, an arrow body, a `case`
clause, a static block and a `try` block) end `Normal("undefined")` in the room the flat
list of the same length needs; the bytes each walk holds at its peak are bounded by a
constant for a nested list of any length, with a test per walk; the early errors of a
nested list come in the order they come in now; each new test under 1.5 CPU seconds.
