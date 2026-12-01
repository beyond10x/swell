---
format: aep.planning-md/3
id: story:the-rehash-in-place-lib-test-of-the-weak-collections-is-flaky-and-slow
kind: story
status: draft
title: The rehash-in-place lib test of the weak collections is flaky and slow
summary: One lib test of weak_collection.rs fails in 1 or 2 of 5 runs on a base of wave big-4 and takes 14 to 16 s in a run of the whole lib. Backlog, after the planned waves.
revision: 1
---
## Context

Measured by the adversary pass on the unit of
`story:resources-symbols-suppressed-error-and-disposal-core` (wave big-4) on 2026-11-30,
on that unit's base `45981326` and on its head.

- The lib test
  `object::weak_collection::tests::a_rehash_in_place_counts_no_byte_toward_the_next_collection`
  (`crates/swell/src/object/weak_collection.rs`, near line 693, `churn(1 << 26)`) fails in
  some runs and passes in others on the same code.
- Failures out of 5 runs: with the filter `weak_collection`, 2 on the base and 1 on the
  head; in a run of the whole lib, 1 on the base and 1 on the head. No other test failed
  in those runs.
- In a run of the whole lib the test takes 14 to 16 s. The rule of the repository is 1.5
  CPU seconds for a test alone in the default mode.
- The state it shares with another test, or the reading that differs between runs, was
  not found.
- The fault is older than wave big-4: it is on the base of the unit, which holds none of
  the wave's units of slice 15.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered. A red run of this test in a gate is named with this draft and run again; it
is not a reason to change a unit.

## Change

To be written when the story is planned. The direction: find what the test reads that
another test or the process changes (a counter of the heap shared through a static, the
order of allocations, the size the churn reaches), make the assertion read only its own
agent, and cut the churn to the least count that still makes a rehash in place.

## Acceptance

To be written when the story is planned. At least: 200 runs of the test alone and 20
runs of the whole lib with no failure, in the default mode and with a collection at
every safe point; the test under 1.5 CPU seconds alone; a mutant that counts the bytes
of a rehash in place toward the next collection fails it.
