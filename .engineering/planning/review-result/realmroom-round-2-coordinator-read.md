---
format: aep.planning-md/3
id: review-result:realmroom-round-2-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of round 2 of the unit realmroom after its adversary pass and its correction: ready to merge'
relations:
- reviews: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
revision: 1
---
Coordinator's read of round 2 of the unit `realmroom`
(`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`, wave big-4),
2026-11-30. Verdict: ready to merge into the wave branch.

What round 2 is. The wave head with every unit of slice 13 holds 519 places of the realm,
and five tests were red at one of the sizes of the lane `test-realm-sizes`. Round 2 (head
`72dc23c0`) changed 21 tests in 17 files under `crates/swell/tests/` and no engine source;
the lane read `realm-sizes: 0 run(s) red` at its own sizes, at k = 1, 2, 3, 5 to 10 and
at k = 400. It was merged into the wave branch ahead of its adversary pass (`5b2d8a69`),
since the gate of the wave head was red on one of the five.

Adversary pass 2 (`review-result:adversary-realmroom-pass-2`): all 21 tests green at k = 11
to 40, 100, 200, 300, 512 and 1,024 in the default mode and at 17, 100 and 512 with a
collection at every safe point. Four tests were weaker than before the round: two read
`live_bytes()` and no longer failed for a heap that reuses no freed slot, and two warm-ups
ran the measured work first, which hid a charge made once at the first call. Three more
findings are older than the round.

Correction 2 (`6640cbbb`, head `5f115b5d` with the wave branch taken at `c344e704`), as
the unit reports it and as the diff reads:

- the two live-bytes tests keep their live checks and run six runs of a new agent inside
  `support::host::assert_the_runs_reuse_their_slots`; the mutant of the pass (an arena
  that hands out no freed slot) is red at `support/host.rs:600` in both modes for both;
- the band test of base64 runs no call before the measured one: the host leaves 64 free
  object slots and 64 free String slots, and a probe agent reads the free room the call
  grows; the mutant of 20,000 bytes at the first decoder list is red in both modes;
- the two `filter` tests make the records of their control as garbage with `slice` and no
  `filter`; the mutant of 4,096 bytes at the first `reserve_kept` is red in both modes for
  the first and with a collection at every safe point for the BigInt test, as before the
  round;
- the four sweeps of `typed_array_from_of.rs` assert that they reach a refusal and a
  completion; the `array` sweep has seven points and reads `MMMMNNN` in the default mode;
- four tests whose claim is "nothing stays charged" say so in their doc comment.

On the head: the tests of the 8 changed files, 166 green in each mode; the lane, `0 run(s)
red` at its sizes; the ten corrected tests at k = 1 to 10, 400 and 1,024, green; clippy,
`cargo fmt` and the check of the test binary exit 0; no test name added or removed. Each
test alone stays under 0.73 CPU seconds in the default mode and 1.14 with a collection
at every safe point.

Read by the coordinator: the report, the diff of `6640cbbb` against `72dc23c0` (8 test
files, 153 lines added, no file under `crates/*/src`). Not run by the coordinator before
the merge: the gate and the lane on the wave head; the next join runs them.

Open, said by the unit: the two reuse checks were proven red under the mutant at the
realm's own size only, not at the other sizes of the lane. The three older findings of
the pass are a backlog draft
(`story:three-budget-tests-miss-a-balanced-charge-a-double-charge-and-a-small-overshoot`).
