---
format: aep.planning-md/3
id: review-result:awaitusing-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit awaitusing after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:await-using-declarations-run
revision: 1
---
Coordinator's read of the unit `awaitusing` (`story:await-using-declarations-run`, wave
big-4, slice 15) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. `await using` declarations run: the hold of the parser is lifted, the
compiler lowers the exit of a scope to a loop of bytecode over `Await`, and the
interpreter runs the rounds of the async DisposeResources of the core. Commits on the
base `1844b324`: `6413e654` (the unit), `0affb626` (the wave branch taken at `edaccb74`),
`2d2951ae` (the correction) and `fa94d4e4` (the wave branch taken again).

Pass 1 (on `6413e654`): 15 cases, one red; verdict needs-change.

- About 100 scenarios agree with another engine in the order of the log and in the ticks;
  585 runs cut by the step budget and 90 by the memory budget end without a fault.
- Red: the disposal loop kept `3n + 1` values a call through the local form of the core,
  so n resources that all await cost steps in n and CPU in n squared (n = 1,000 to 4,000:
  steps 4.0 times, CPU 12.6 times).
- No test ran `await using` directly in a catch body or a finally body (two mutants
  passed), and the heads of `for await` and `for` were held by the bytecode golden only.
- The runner's path of a refused run had no test since no construct is held: six mutants
  passed the 99 tests of the runner's crate.
- Notes: `Parser::hold` dead behind its mark; the progress out of its box during
  `dispose_async_resume`.

Correction (`2d2951ae`, 9 files, 667 lines added, 29 removed).

- The frame is the owner of the progress: `Place::Frame` and
  `Agent::dispose_async_next_in_frame` reach it in its box by the index of the frame and
  of the entry each time a round needs it, through the path of the owner form that the
  async disposable stack uses. A call keeps a number of values that does not grow with
  the list. A library test counts the keeps of a scope of 8 and of 512 resources (8 and
  64 with a collection at every safe point) against 32 a resource; the readings are 23
  and 22. The pass's readings again: n = 1,000 to 4,000, steps 4.0 times, CPU about
  4 times.
- The pass's cases of the catch and finally bodies and of the heads of `for await` are
  tests of the unit, with a sampled sweep of the step budget over one disposal.
- The runner has tests of the refused run: the two terms of `Ran::refused`, the record,
  the count line `test262-refused`, and a part file written and read back. The parser has
  a library test of `Parser::hold`.
- The invariant of `dispose_async_resume` is written at both ends: no script and no safe
  point between taking the progress out of its box and putting it back.
- 34 mutants: 32 each fail a named test; one of them (the handler's region from `head`)
  changes no behaviour and fails the bytecode golden only, with a sentence at its line.
  Two are equivalent and named in the module's doc comment of the unit's tests: the drop
  of the progress at `Done`, and the raise and lower of the tail blocker.
- Where swell and the other engine differ (assignment to an `await using` binding throws,
  `for (await using x = …;;)` parses, `await using` directly in a case clause is a
  SyntaxError), the unit names the test that holds swell's answer.

Results the unit reports on `2d2951ae`: the unit's 16 tests pass in both modes; the three
other crates 369 passed; 117 tests of the touched code passed; clippy, `cargo fmt` and the
check of `forbid(unsafe_code)` exit 0; the gate's collect step 668 passed. CPU seconds of
each test alone: at most 0.76 in the default mode, at most 0.34 with a collection at
every safe point. The part run reads `test262-refused 0`,
`test262-slice 15 74 140 0 0 74 74 0 0` and `passed 5058 bound 5058 B 4987 F 71 R 0`.

Not done by the unit: the pass's mutant m20 has no result in the pass's table and was not
run. The pass's probes over the CPU bound (the sweep of the memory budget, the leak
controls) stay outside the tree. `task test-realm-sizes` was not run (no place added).

Read by the coordinator: the reports, the pass, and the diff of the correction in
`interp/using.rs` and `ops/disposal.rs`. The frame form adds no path of its own: it is a
third place of the same rounds, and a place that holds no progress ends in a fault. No
second pass was run on the correction. Not run by the coordinator: the gate and the full
run. The texts of the unit for the engine design and the changelog are placed by the
coordinator after the merge.
