---
format: aep.planning-md/3
id: story:five-budget-tests-fail-when-a-leak-or-a-double-credit-is-planted
kind: story
status: draft
title: Five budget tests fail when a leak or a double credit is planted
summary: Five memory-budget tests older than wave big-4 stay green when a generator frame is credited twice, 256 bytes leak a run or 256 bytes are credited too many a hit; two of them are covered by the collect mode only in part.
revision: 1
---
## Context

Found by the adversary of a correction to `story:bigint-json-number-and-joined-cases`
(wave big-4) on 2026-11-30. Each of the five tests below is older than that unit and was left
unchanged by it; the unit's own tests are not in this list. The adversary planted a fault in the
accounting of the engine and ran the tests on the unit's head and on the unit's base: each test
stayed green.

- `crates/swell/tests/generators.rs:355`, `a_completed_generator_holds_no_frame`. Its text says
  the frame is credited once. It asserts `suspended - completed >= FRAME_FLOOR` and
  `completed - freed < FRAME_FLOOR`: a bound of the fall from below only. A frame credited
  twice is green on the whole module `generators`, in the default mode and in the collect mode,
  at realm sizes 0, 100 and 200. A frame never credited is red (lines 355 and 571).
- `crates/swell/tests/bigint_arithmetic.rs:634` and `:1267`. A tolerance of 16,000 bytes hides a
  leak of 256 bytes a run at the path the test names.
- `crates/swell/tests/termination.rs:433`. `AFTER_FILL_ROOM` of 16 KiB hides a leak of 256 bytes
  a run at the memory termination.
- `crates/swell/tests/proxy.rs:674` and `:1345`, and the test of `builtins_map_upsert.rs` of the
  same form. `after <= before` stays green when each hit credits 256 bytes too many.
- `crates/swell/tests/private_methods.rs:314` and `:2219`. The direct-eval test returns early in
  the collect mode and the test of a budget at every 8 bytes is not built in it
  (`cfg(not(collect))`), so the collect rows of the lane `test-realm-sizes` cover both only up
  to that point.

This draft is filed in the backlog. No wave takes it before the planned waves are delivered.

## Change

To be written when the story is planned. The direction: each test reads an equality or a bound
on both sides, relative to its own realm (the helpers of `tests/support/host.rs` that leave
slots free and read `live_bytes`), so that a leak of one charge a run and a credit made twice
both fail it; a tolerance that stays is one named constant with a sentence on what it holds.
The two tests of `private_methods.rs` get a form that runs in the collect mode, or a sentence
in the lane's list on why they do not.

## Acceptance

To be written when the story is planned. At least: for each of the five, the planted fault of
the context (a frame credited twice; 256 bytes leaked a run; 256 bytes credited too many a hit)
fails the test in the default mode and in the collect mode at realm sizes 0, 100 and 200; no
test of the five is red at any size of the lane `test-realm-sizes`; each stays under the CPU
bounds of the repository.
