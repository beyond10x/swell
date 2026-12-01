---
format: aep.planning-md/3
id: story:a-requested-collection-costs-the-safe-point-no-second-flag-read
kind: story
status: active
title: A requested collection costs the safe point no second flag read
summary: The safe point of the interpreter loop gained a second flag read with the WeakRef story; at that merge the function left the inlined form of the run loop (4.8 % on a short list of are-we-fast-yet there, 0.3 % of the instructions at the wave head). The request of the host reaches the safe point through the flag it read before.
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T23:22:32Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-30T23:22:33Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The benchmark rows of the wave head `59831bb4` of wave big-4, measured on the benchmark node
in the night of 2026-11-30 (`bench/RUNBOOK.md`, the configuration `swell-head`), are slower
than the rows of `edc4ae6c`, the commit of the same wave measured that morning: the
geometric mean of bench-v8 reads 283.1 ms against 267.5 (+5.8 %), that of are-we-fast-yet
437.4 ms against 403.5 (+8.4 %). A second run of the binary of `edc4ae6c` on the same node,
the same night, read 267.75 ms for bench-v8, so the node is not the cause.

A scan over the 43 merges of the range that change a source of the engine, with a short
list (are-we-fast-yet Bounce, CD, Richards, Sieve, Towers; bench-v8 Richards, DeltaBlue,
RayTrace, NavierStokes; three processes each, no other job on the node), reads one step:

- the merge `3efb58d3` (`story:weak-ref-and-kept-objects`): are-we-fast-yet 248.8 ms
  against 237.3 and 237.4 (two runs) at the merge before it, `802c1b50` (+4.8 %); bench-v8
  168.3 ms against 163.3 and 163.1 (+3.1 %);
- the same merge with one line taken back, the read of `collect_requested` in
  `Agent::safe_point` (`crates/swell/src/host/agent.rs`): 237.2 ms and 164.2 ms, the
  figures before the merge;
- the same merge with the list of kept objects moved into a box (the agent's own size as
  before, but for a pointer): 250.4 ms, no gain.

`Agent::safe_point` runs in the interpreter loop (`crates/swell/src/interp/dispatch.rs`).
Before the merge its condition read `collect_pending` and `Heap::collection_due`; the merge
added `|| self.collect_requested` for `Cx::request_collection` (`$262.gc` of the test262
host). `collect_pending` is written in one place, where a run ends in
`Terminated(MemoryBudget)`, and read in `safe_point` alone.

What the step is, read after the story was filed (2026-12-01). In the binaries of `3efb58d3`
and of the 12 merges after it `Agent::safe_point` is a function of its own (260 bytes of
code); before that merge, and from the merge `67d0e132` on, the binary holds no such
function: the run loop has it inlined. At `3efb58d3` a single process ran 2.7 to 3.6 % more
instructions than at `802c1b50` (are-we-fast-yet Bounce, Richards, Towers and bench-v8
Richards, DeltaBlue), and with the read taken back the counts of `802c1b50` to within
0.03 %. So the 4.8 % is the cost of the call the read caused at that merge, and holds
there alone. At the head `59831bb4`, where the function is inlined again, the same change
takes 0.27 to 0.34 % of the instructions away on those five scripts, and a full timed run
with it read 434.8 ms for are-we-fast-yet and 281.9 ms for bench-v8, against 437.4 and
283.1.

The head runs 2.1 to 4.9 % more instructions than `edc4ae6c` on those five scripts, with
this change 1.8 to 4.6 %. The merges that add them are the subject of another story.

## Domain relations

- None new.

## Change

Failing check first: there is none for the time; the unit writes the tests below first and
shows them green on the base and on its head (they hold the behaviour the change must
keep), and names in its report that no test of the tree reads the time.

`Agent::safe_point` reads the flags it read at `802c1b50` and no other: `collect_pending`
and the heap's due test. A request of the host reaches it through `collect_pending`:

- `Cx::request_collection` sets `collect_requested` and `collect_pending`;
- `safe_point` reads `collect_pending` (and the due test), and when it collects it clears
  both flags, as it does today;
- the end of the outermost entry (`Agent::end_entry`, the block that reads
  `collect_requested`) clears both flags when it runs the requested collection, so that the
  next safe point does not collect a second time for the same request.

Another form with the same reads in `safe_point` is the unit's to choose; it says why.
The doc comment of `safe_point` gains the rule and its measurement: a new trigger of a
collection sets `collect_pending` where it arises and adds no read to the safe point. A
second flag read made the function leave the inlined form of the run loop at the merge
`3efb58d3` (4.8 % on the short list of are-we-fast-yet there on 2026-11-30); at the head
of the wave the read costs 0.3 % of the instructions.

Tests, in `crates/swell/src/object/weak_ref.rs` beside the test that reads "the request
was served", or where the unit finds the better home, each in the default mode and with a
collection at every safe point where the count of collections is not what it asserts:

- `a_requested_collection_runs_at_the_next_safe_point_once`: after
  `Cx::request_collection` inside a host function, the count of collections rises by one at
  the next safe point of the running entry and does not rise at the safe point after it
  (default mode);
- `a_request_no_safe_point_took_is_served_at_the_end_of_the_entry_once`: a request made
  where no safe point follows in the entry is served when the entry ends, and the first
  safe point of the next entry makes no collection for it;
- `a_run_that_ended_on_the_memory_budget_still_collects_at_the_next_safe_point`: the
  trigger `collect_pending` had before stays.

Out of scope: any other trigger, the collector, `docs/design/`, `AGENTS.md`,
`CHANGELOG.md`, the benchmark files.

## Acceptance

`git show HEAD:crates/swell/src/host/agent.rs` holds no `collect_requested` between the
line `pub(crate) fn safe_point` and the first `collect_now` after it, but for an
assignment. The three tests pass on the base and on the head. `cargo nextest run -p swell
--locked -E 'test(weak_ref) | test(finalization) | test(determinism::) | test(host_133)'`
passes in the default mode and with the feature `collect-every-safe-point`; `cargo clippy
-p swell --all-targets --locked -- -D warnings` and `cargo fmt --all -- --check` exit 0;
`sh taskfiles/test-main.sh check` exits 0. The benchmark figures of the head are read by
the coordinator on the benchmark node and are no part of the unit's acceptance.

## As delivered

Delivered on 2026-12-01 by the unit `safepoint` (`impl/safepoint`: `e1afd213`, `0b3104b7`
and `ebf1bac7`, on the base `3c6d587e`), read by the coordinator.

- `Agent::safe_point` reads `collect_pending` and the heap's due test and no other flag.
  `Cx::request_collection` sets `collect_requested` and `collect_pending`;
  `Agent::end_entry` clears both when it serves the request.
- Three tests in the library test module of `crates/swell/src/object/weak_ref.rs` hold the
  behaviour, with the names the story gives; they pass on the base and on the head in both
  modes. Three mutants each fail one of them.
- `one_request_for_a_collection_makes_one_collection` sets both flags, the state a request
  makes now.
- The measurement, corrected: the read cost 4.8 % of the time and 2.7 to 3.6 % of the
  instructions at the merge that added it, where the function left the inlined form of
  the run loop. At the head of the wave the unit takes 0.27 to 0.34 % of the instructions
  away on five scripts.
- The slowdown of the wave head against `edc4ae6c` stays: 1.8 to 4.6 % more instructions
  on those scripts with the unit.
- No adversary pass was run.
