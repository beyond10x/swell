---
format: aep.planning-md/3
id: review-result:realmroom-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit realmroom after one adversary pass and one correction: ready to merge; the ceiling of HOST-187 has a story of its own'
relations:
- reviews: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
revision: 1
---
Coordinator's read of the unit `realmroom`
(`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`, wave big-4)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. The tests whose budget, heap reading or sweep was fitted to one size of
the realm read the room of their own realm: a probe agent (`support::host::realm_room`, in
the library `test_host::room_of`) or `live_bytes()`. No engine code changes outside test
code. Commits on the start `27a57fb7`: `709fde38`, `581863ed`, `d9e53bdf`, `e0e77323`,
`272bf61d` (the unit, head `a6c1ecbe` with the wave branch taken six times), `13b00096`
and `90d7c2c5` (the correction), `4e6974e6` (the count of the collect rule and the digest
of the gate's own tests), with the wave branch taken at `fbf7f3e7` in `62009c9c`.

Pass 1 (on `a6c1ecbe`): 2 cases, none red at the head; verdict needs-change. The pass
planted its mutants through one switch read from the environment (no arena reuses a freed
slot; an arena grows to three times its size; a charge never given back at the first or
at every pass of seven points; five of the unit's own mutants) and ran 14 sizes of the
realm the lane does not run, in both modes.

- Blocker: the probe of `a_loop_of_using_scopes_credits_the_list_at_every_exit` ran the
  loop the test checks, so a charge kept at every throw exit (64, 4096, 8192 B) landed in
  the base and the test stayed green; its form before the unit was red at 4096 B.
- Blocker: `builtins_weak_ref_checkpoints::memory_budget_sweep_returns_the_counter` was
  red at k = 1 and k = 512 in both modes: the agent parsed a loop and a final script the
  probe had not parsed.
- Warnings: four tests moved to `live_bytes()` no longer failed for a heap that reuses no
  freed slot (the 500 evals of private names, two of `array_buffer_limits`, the spread
  tail recursion); their forms before the unit did.
- Note: the warm-up of `step_budget_sweep_returns_the_counter` hides a charge kept only
  at an agent's first WeakRef.
- HOST-187: the rise of `live_bytes()` read 311,670 at k = 128, 200 and 400 (305,398 at
  k = 0); what passes the ceiling is free room of the arenas, no leak.

Attacked and not broken: every other probe (none runs the work whose leak its test
catches, or it takes only the free room that work grew); the warm-ups of five more tests;
the unit's mutants M1, M8, M12, M16 and M22 planted again, each red; the library helper is
`cfg(test)`; `determinism::a_killed_child_fails_the_parent` 20 of 20 at k = 0 and k = 17.

Correction (`13b00096`, `90d7c2c5`, `4e6974e6`). The `using` test runs the parsed loop
three times in an agent without a budget and compares `live_bytes()` after runs 2 and 3;
its base is the empty realm plus the free room the runs grew. Twelve probes parse every
script their agent parses. A helper `assert_the_runs_reuse_their_slots` (six runs,
`heap_bytes()` after run 3 equals after run 6) sits in the three other tests of the
warnings; the pass's case of the evals is a test of the unit. Under the pass's switch each
blocker and warning turns its named test red at k = 0 and k = 200.

Results the unit reports on `4e6974e6`: `cargo nextest run --locked -p swell` 3168 passed
in the default mode and 3108 with a collection at every safe point; the 29 tests green at
20 sizes in both modes; `task test-realm-sizes` 2 red runs, both HOST-187 at k = 200;
clippy and `cargo fmt` exit 0; the collect rule keeps 652 tests; the digest of the gate's
own tests regenerated and equal (162 passed). CPU seconds of a changed test alone: at most
1.30 in the default mode (the spread test), at most 0.26 with a collection at every safe
point.

Not done by the unit: the spread test under an arena that grows to three times its size
(no reader of an arena's capacity is open to an integration test; none was added); the
lane's list of sizes (unchanged, the lane has no room for more runs).

Open after the unit: HOST-187 stays red at k = 200 until the unit of
`story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm`
merges. A second round of this story's rule comes after the units of slice 13 that add
places to the realm have merged.

Read by the coordinator: the reports, the pass, the diff stat against the wave branch (19
files; under `crates/swell/src` only `host/hooks.rs` and `ops/disposal.rs`). Not run by
the coordinator: the gate and the full run; the wave check after the merge runs them.
