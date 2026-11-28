---
format: aep.planning-md/3
id: story:the-scoped-lists-of-an-entry-are-charged
kind: story
status: draft
title: The lists of scripts and modules parsed inside an entry are charged
summary: Agent::scoped_scripts and Agent::scoped_modules grow by one uncharged handle for each parse inside an entry, a count a script sets. Backlog, from the first correction of the unit of the module records of wave big-3.
revision: 1
---
## Context

`Agent::scoped_scripts` and, since `story:module-records-loading-and-module-runs`,
`Agent::scoped_modules` (`crates/swell/src/host/agent.rs`) hold one handle for each
`cx.parse_script` or `cx.parse_module` made inside an outermost entry, until the entry ends
(`crates/swell/src/host/jobs.rs` truncates both; `crates/swell/src/host/mod.rs` pushes). Each
is a plain `Vec<Handle>` and its `push` is charged to no budget.

A script sets the count: it calls, in a loop, a host function that parses. The runner's
`$262.evalScript` (`crates/test262/src/host.rs`) is one. Each handle keeps its record alive
and that record stays charged (its box, its code, its copy of the source), so the memory
budget bounds the count; what the ledger does not see is the list's own room, one handle
for each charged record, and the list grows by an allocation that cannot answer a refusal.

Read by the unit of that story at its first correction and named in its report; the list of
scripts was there before the unit, the list of modules follows its form. Not measured: the
largest count a memory budget of the day's default admits.

## Change

Both lists are charged as they grow, in the form the repository has for a list an agent
owns (a `ChargedVec`, or a charge beside a fallible reservation before each push), and a
push that the budget refuses ends the call in `Terminated(MemoryBudget)` with no handle
lost: the record just parsed is freed or kept as the design says for a terminated call.

## Acceptance

- A test parses scripts in a loop inside one entry under a memory budget and reads the
  agent's charged bytes: they grow with the room of the list, and the difference is written
  from the sizes. The same for modules.
- A mutant that drops either charge fails a test.
- A budget that ends the growth ends the call in `Terminated(MemoryBudget)`, and the agent
  runs the next entry.
- The gate's test steps stay within their bound; no test of the change over 1.5 CPU seconds
  alone.

## Out of scope

- The charge of the records themselves.
- The other lists of the agent.
