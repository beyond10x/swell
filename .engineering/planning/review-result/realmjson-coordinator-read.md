---
format: aep.planning-md/3
id: review-result:realmjson-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit realmjson after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:bigint-json-number-and-joined-cases
revision: 1
---
Coordinator's read of the unit `realmjson` (a correction of the tests of
`story:bigint-json-number-and-joined-cases`, wave big-4) after one adversary pass and one
correction, 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. The story is delivered and merged. Its test
`json_stringify_at_the_memory_budget` was red in the lane `slow`, part `test-realm-sizes`, at
realm size 200 with a collection at every safe point: the test read its base before a run that
grows the table of atoms once (42,864 bytes), and no charge grows with the realm. The unit
moves the base behind that run and, in an extension the coordinator ordered, does the same for
ten tests of eight other files. No engine code. Commits on the base `a8247f02`: `116e3b95`
(the JSON test), `f0c5f0c2` (the ten), `aff1ea4b` (the wave branch taken), `d9f19925` and
`b111325e` (the correction).

Pass 1 (on `f0c5f0c2`): the eleven tests alone at every realm size from 0 to 400, at 1,000
and 2,000, in three modes, and on a newer wave commit with more constructors: none red. The
lane on the unit's head: 0 runs red. Mutants in the accounting of the engine, one build:

- A charge of 4,096 bytes made once for each agent at the first `JSON.stringify` passed the
  JSON test on the head and failed it on the base: the warm run hid it. The one finding
  that asked for a change.
- A leak of 256 bytes a run, a charge left out and a frame never credited each fail a test
  of the eleven.
- Two notes on the unit: a slot count fitted to 451 bytes a turn (`room / 400`), and the
  8-byte test at 1.39 of 1.5 CPU seconds.
- Five findings older than the unit, filed as
  `story:five-budget-tests-fail-when-a-leak-or-a-double-credit-is-planted`.

Correction (`d9f19925`, `b111325e`).

- `the_first_entry_of_a_fresh_agent_keeps_what_the_second_keeps`: a fresh agent runs the
  entry three times, each after a collection; the first keeps no more than the second, the
  second and third keep 0 bytes of `live_bytes()`. The once-per-agent charge fails it at
  realm sizes 0 and 100 in both modes.
- The unit planted the same charge at the site of each of the other ten tests, on the base
  and on the head. One more test had lost it: the refused-BigInt test of
  `bigint_arithmetic.rs`, which gains a first-entry block of its own.
- The pass's two cases on the helpers are `tests/free_slot_helpers.rs`.
- `support::host::bytes_kept_by_a_turn` replaces the divisor 400: a turn of 251 bytes is
  green at all 261 realm sizes from 0 to 260 with collections.
- The 8-byte test: 100 repetitions in the gate, 1,000 at full counts; 0.91 CPU seconds in
  the default mode and 1.75 at full counts. At 100 repetitions its closing loop catches a
  leak that starts within about 100 failures past the sweep's own; the lane reaches about
  1,590.

Results the unit reports on `b111325e`: `cargo fmt` and clippy exit 0. Each test alone: at
most 0.91 CPU seconds in the default mode, 0.31 with collections and 1.75 at full counts.
The whole of `swell --test main` in the default mode: 2,708 of 2,713 passed. The five red are
four budget tests fitted to the realm's size and one step pin of `list_steps.rs`, which the
wave branch has corrected since. The unit turns one of the wave's red tests green:
`private_methods::memory_budget_at_every_8_bytes_across_two_levels`.

The lane `test-realm-sizes` on `b111325e`: 14 runs red at opt-level 1 and with collections,
0 at opt-level 0, each red test in a file of another unit (`array_buffer_limits`,
`builtins_disposable_stack`, `builtins_weak_ref_checkpoints`, `list_steps`, `tail_calls`,
`regexp_objects`, `host_objects`, `builtins_function`, `builtins_string_transform`,
`date_zone`, `builtins_iterator_statics`). The pass read 0 red runs on `f0c5f0c2`; the
units merged between the two commits brought those tests and a larger realm. They are the
work of `story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`.

The unit's sub-agent made one call of a Python interpreter's version flag, against the
repository's rule; no file came of it.

Read by the coordinator on `b111325e`: the reports, the pass, the diff stat against the wave
branch (12 files, 555 lines added, tests only). Not run by the coordinator: the gate, the
lane and the full run.
