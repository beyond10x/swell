---
format: aep.planning-md/3
id: story:then-at-the-re-entry-limit-answers-the-limits-range-error
kind: story
status: draft
title: then at the re-entry limit answers the limit's RangeError
summary: 'Promise.prototype.then called at the re-entry limit of the builtins answers a TypeError about the executor of the promise capability where every other re-entry answers a RangeError: the Promise constructor turns the limit''s error into a rejection.'
revision: 1
---
## Context

Found by the adversary of `story:async-disposable-stack` (wave big-4, slice 15) on
2026-11-30, on the unit's branch. No code of that unit is in its path: the case needs
only `[0].map` and `Promise.resolve().then`, so the defect is older than the unit.

- `Promise.prototype.then` called at the re-entry limit of the builtins answers
  `TypeError: the promise capability's executor was not given two functions`. Every other
  re-entry at the limit answers a `RangeError`.
- The case: a function `f` re-enters itself through `[0].map(f)` until the limit; the
  deepest `f` calls `Promise.resolve().then(null, null)` in a `try` and keeps what it
  throws. The answer in the default mode: `1001 TypeError: the promise capability's
  executor was not given two functions`.
- One reading of the code. `then` makes its result with NewPromiseCapability(%Promise%)
  (`crates/swell/src/ops/promise.rs`, `new_promise_capability`, the Construct of step 6).
  The Promise constructor (`crates/swell/src/builtins/promise.rs`, steps 10 and 11) calls
  the executor; at the limit that call throws the `RangeError`, step 11 catches the throw
  completion and rejects the new promise with it, and the constructor returns normally.
  The executor never ran, so [[Resolve]] and [[Reject]] are still undefined, and steps 7
  and 8 of NewPromiseCapability throw the TypeError.
- The code follows the clauses literally. The limit is the engine's and not the draft's:
  the draft has no step at which a call of the executor fails before it runs.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The question the plan answers first: what a
limit of the engine answers inside NewPromiseCapability. The direction: the `RangeError`
of the limit leaves `then` (and the other callers of NewPromiseCapability: the Promise
statics, the async builtins) as a throw completion and is not turned into a rejection of
a promise nobody holds and a TypeError about the executor. Every caller is read for the
same loss.

## Acceptance

To be written when the story is planned. At least: the case above answers `1001
RangeError` with the limit's message, on the promised stack of the stack helpers and in
both modes of the gate; the same holds for one static of Promise and one built-in async
function at the limit; the test stays under 1.5 CPU seconds.
