---
format: aep.planning-md/3
id: review-result:asyncstack-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit asyncstack after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:async-disposable-stack
revision: 1
---
Coordinator's read of the unit `asyncstack` (`story:async-disposable-stack`, wave big-4,
slice 15) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. The global `AsyncDisposableStack` (constructor, `adopt`, `defer`,
`disposeAsync`, `disposed`, `move`, `use`, `[Symbol.asyncDispose]`,
`[Symbol.toStringTag]`) on the disposal core of the wave; `disposeAsync` is the second
built-in async function (`AsyncBuiltinSteps::DisposeAsync`). Commits on the base
`6b4c1cbd`: `fdbbcf6c` (the unit), `b1573888` (the correction) and three merges of the
wave branch, the last `5b389cee` (the wave at `65833d94`).

Pass 1 (on `fdbbcf6c`): 20 cases, 2 red.

- A disposal of n resources whose methods answer a promise did work quadratic in n under
  a step charge linear in n: 0.20, 0.57 and 2.14 CPU seconds at n = 1,000, 2,000 and
  4,000. Each round took the progress out of the activation's box and kept every value
  of the whole list again.
- Three mutants passed the unit's tests (a throw of the await's PromiseResolve returned,
  the same handed on as a fulfilment, `[Symbol.asyncDispose]` a second function object),
  and no test read the tick counts of a thenable, a promise of a foreign constructor, the
  fallback to the synchronous method, or two awaits.
- `Promise.prototype.then` at the re-entry limit answers a TypeError where every other
  re-entry at the limit answers a RangeError. No code of the unit is in its path.

Attacked and not broken: what keeps each value alive across a round; the credit of the
list after a termination in a method and in a job; a suspended disposal across
collections.

Correction (`b1573888`).

- The progress stays in the activation's box for the whole disposal. A round reaches it
  through `Agent::dispose_async_next_in(owner, ProgressAccess)` and keeps only the error
  a method threw and the values of the SuppressedError it builds.
- The library test `a_disposal_keeps_a_number_of_values_linear_in_its_list` counts the
  keeps: at most 24 for each resource, 19 measured at n = 100 and at n = 1,600. On the
  code of the pass it failed with 32,310 keeps for 100 resources.
- The tick counts are pinned in two tests: a thenable 2, a promise of a foreign
  constructor 3, the fallback with a pending result 1, two awaits 2; each with the step
  of the pinned draft it follows.
- The three mutants fail a test of the unit. One new mutant passes and is equivalent:
  the `keep` of the error in a round, which `create_suppressed_error` repeats.
- `AsyncDisposableStack.prototype.use` with a getter that moves the stack is green by
  the wave's `moved_to` of the DisposableStack unit, with no code of this unit.

The `then` finding is older than the unit and is filed as a story of its own.

The merges of the wave branch: the eighth group of part e of `run_builtin`
(`AsyncDisposableStack` after `FinalizationRegistry`), two intrinsics after the wave's,
the global after `FinalizationRegistry`, the HOST-282 line of
`conformance/host/requirements.txt`, the places regenerated (423) and the sizes line set
from the test's print. The wave moved after `65833d94` (one unit that adds places): the
places and the sizes line are regenerated once more at the merge into the wave branch.

Results the unit reports on `5b389cee`: the main filter 115 passed in the default mode
and 114 with a collection at every safe point; the library filter 71 and 64; `cargo fmt`
and clippy exit 0. `host-requirements-check` named HOST-282 and HOST-283, whose
paragraphs are the coordinator's. The part run of the story on `2207e063` reads
`test262-slice 15 99 198 0 0 99 99 0 0`. Each test alone: at most 0.48 CPU seconds in the
default mode and 1.19 with a collection at every safe point; the case that re-enters on
the promised stack takes 0.60 there after its depth was halved in that mode.

Not done by the unit: `task test-realm-sizes` after the correction (its first run: 7
runs red, 4 of them red on the base), `task gate-selftest-check`, `task check` and a full
run of test262 (ordered not to run them).

Read by the coordinator on `5b389cee`: the reports, the pass, the texts for the design
pages. Not run by the coordinator: the gate and the full run.
