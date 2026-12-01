---
format: aep.planning-md/3
id: review-result:safepoint-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit safepoint: three lines of the safe point, the story''s figure corrected, ready to merge'
relations:
- reviews: story:a-requested-collection-costs-the-safe-point-no-second-flag-read
revision: 1
---
Coordinator's read of the unit `safepoint`
(`story:a-requested-collection-costs-the-safe-point-no-second-flag-read`, wave big-4),
2026-12-01. Verdict: ready to merge into the wave branch.

What the unit is. Three commits on `impl/safepoint`, cut at `3c6d587e`:

- `e1afd213`: three tests in the library test module of
  `crates/swell/src/object/weak_ref.rs`, and the existing test
  `one_request_for_a_collection_makes_one_collection` sets both flags.
- `0b3104b7`: three lines of the engine. `Agent::safe_point` loses the read of
  `collect_requested`; `Cx::request_collection` sets `collect_pending` too;
  `Agent::end_entry` clears `collect_pending` when it serves the request. Doc comments.
- `ebf1bac7`: one sentence of the doc comment of `safe_point`, on the coordinator's
  correction (below).

The three lines are the probe the coordinator measured before the story was filed.

The unit's checks, as it reports them on `0b3104b7`: the story's filter 98 passed in the
default mode and 97 with a collection at every safe point; the three tests pass on the base
and on the head in both modes; clippy, `cargo fmt` and `test-main.sh check` exit 0. Three
mutants each fail a named test: the request that does not set `collect_pending`,
`end_entry` that does not clear it, the safe point that does not read it. On `ebf1bac7`:
`cargo fmt` and `cargo check -p swell` exit 0.

A correction of the story's own figure. The story said that the read costs 4.8 % on a short
list of are-we-fast-yet. That holds at the merge that added the read, where the function
left the inlined form of the run loop (2.7 to 3.6 % more instructions in single processes,
back with the read removed). At the head of the wave the function is inlined again, and
the unit takes 0.27 to 0.34 % of the instructions away on five scripts (counted under
valgrind's cachegrind on the build node: `59831bb4` against `0b3104b7`); a full timed run
of the probe on the benchmark node read 434.8 ms and 281.9 ms against 437.4 and 283.1.
The story's context and its change name both readings now, and the doc comment does.

So the unit does not give back the slowdown of the wave head: the head runs 2.1 to 4.9 %
more instructions than `edc4ae6c`, and 1.8 to 4.6 % with the unit. It is merged for what
it is: the safe point reads one flag less, and a new trigger of a collection has a rule.

No adversary pass: three lines of the engine, each held by a mutant the unit names red,
and the diff was read line by line by the coordinator. Not run by the coordinator before
the merge: the gate; the next join runs it. The new tests have `collect` in their names:
the count of the collect rule may move at the join.
