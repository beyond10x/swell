---
format: aep.planning-md/3
id: story:three-budget-tests-miss-a-balanced-charge-a-double-charge-and-a-small-overshoot
kind: story
status: draft
title: Three budget tests miss a balanced charge, a double charge and a small overshoot
summary: 'Three older tests stay green under a planted fault of the accounting: a BigInt result charged before its check and credited after, a template site charged twice, a budget overshot by 4,096 bytes in the sweep of Iterator.from.'
revision: 1
---
## Context

Found by the second adversary pass on
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` (wave big-4) on
2026-11-30. Each of the three tests below is older than that unit's second round and was not
made weaker by it; the pass planted a fault in the accounting of the engine and the test
stayed green.

- `crates/swell/tests/bigint_arithmetic.rs:1235`,
  `a_long_result_over_the_limit_is_refused_before_any_charge`. A refused result that is charged
  before the check of its bits and credited after it (in `bigint_check_bits`) is green in the
  default mode and with a collection at every safe point. The test reads the heap before and
  after the entry, and a charge credited inside the entry shows in neither reading. The text
  before the round was red under the fault only where an arena doubled by 59,498 bytes, which
  was the size of the realm and no detection. A leak of 20,000 bytes and 150 steps before the
  refusal are both red.
- `crates/swell/tests/tagged_templates.rs:460`, `many_sites_end_at_the_memory_budget`. A site
  charged twice (4,096 bytes leaked a site) is green: the room is half of what the sites add
  to the live reading, so a uniform change of the charge moves the probe and the budget
  together. A site whose charge is credited back under a small budget is red at line 489. The
  double charge was not run on the text before the round.
- `crates/swell/tests/builtins_iterator_ground.rs`, `iterator_from_memory_budget_sweep`. An
  overshoot of the budget by 65,536 bytes is red; one by 4,096 bytes is green, and a refused
  wrapper turned into a `RangeError` is green, since no point of the sweep reaches that path.

This draft is filed in the backlog. No wave takes it before the planned waves are delivered.

## Change

To be written when the story is planned. The direction: the test of the long BigInt result
runs its entry under a memory budget just above the agent's base, where the refusal must
still be the `RangeError` (a charge made before the check then ends the run in the memory
budget); the test of the template sites reads the charge of one site against a size it
computes from the site, not from a probe of the same sites; the sweep of `Iterator.from` gets
points at the step of its charges, so that a small overshoot and the refused wrapper are both
reached. Each keeps the rule of `AGENTS.md` for a test that reads the realm's room.

## Acceptance

To be written when the story is planned. At least: for each of the three, the planted fault of
the context (a charge before the check that is credited after; 4,096 bytes charged twice a
site; a budget overshot by 4,096 bytes and a refused wrapper answered with a `RangeError`)
fails the test in the default mode and in the collect mode; no test of the three is red at
any size of the lane `test-realm-sizes`; each stays under the CPU bounds of the repository.
