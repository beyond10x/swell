---
format: aep.planning-md/3
id: review-result:tailcalls-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tailcalls after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:tail-calls-replace-the-frame
revision: 1
---
Coordinator's read of the unit `tailcalls` (`story:tail-calls-replace-the-frame`, wave
big-4, slice 17) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. A call in tail position of strict function code replaces the calling
frame (`#sec-tail-position-calls`). The compiler decides it in one place
(`Compiler::is_tail_return`, `crates/compiler/src/tail.rs`): it expands the returned
expression as before, turns its last call instruction into the `Tail*` form and carries
the tail position through the last operand of a comma, both branches of `?:`, the right
operand of `&&`, `||` and `??`, and the inner call of an optional chain. A `try` block
with a `catch`, a `finally` region and a function that is async, a derived constructor,
a field initializer or a static block hold no tail call; a script, eval code and module
code hold none. The interpreter (`crates/swell/src/interp/tail.rs`,
`Agent::replace_frame`) replaces the frame for a callee that is an ECMAScript function
called without `new`, and falls back to a plain call for a builtin, a host function, a
bound function, a Proxy, a constructed frame and a direct eval. Two commits on the base
`88b4acdf`: `7dfd3bdd` and `27f093f8` (the correction). 21 files, 2,085 added lines.
Three requirements of the host interface are new (HOST-226 to HOST-228); the public
surface is unchanged.

Pass 1 (on `7dfd3bdd`): no defect; two missing tests, one stale doc line, one dead guard.

- 40 shapes of a tail call answer what the plain call would; 22 tail shapes of a
  recursion end normally at a frame depth of 8 and 15 shapes that are no tail call end
  in a RangeError; closures over block bindings, mapped and unmapped `arguments`, a
  callee with more parameters, `try`/`catch`/`finally` in every combination and a for-of
  that closes its iterator behave as before; a tail call across realms keeps each
  realm; the reentry depth still bounds bound, Proxy and detached-`call` callees.
- Eight mutants. With the interrupt check after the replacement removed, the unit's
  HOST-228 test ended only at the runner's kill after 60 s. With the credit of the
  spread argument list removed, all five of the unit's tests stayed green. The guard
  `generator_slot.is_none()` of `tail_allowed` was dead: the `finally` region around a
  generator's body blocks every `return` in it.
- The module doc of `tail.rs` said the compile of `using` raises the blocker; nothing
  compiled `using`.
- Correction (`27f093f8`): the pass's nine cases and one compiler case are the unit's
  (`tail_calls::` runs 14 tests, the compiler 59); the HOST-228 test runs under a step
  budget of 5,000,000, so the mutant fails an assertion (`Terminated(StepBudget)`
  against `Terminated(Interrupted)`); the spread case fails when the credit is removed
  (`left: 1458499`, `right: 1260099`); the dead guard is gone, with the three rows of
  the compile table (`function*`, `async function*`, a generator method) holding the
  rule; the doc says that the story which compiles `using` raises and lowers the
  blocker (`Compiler::tail_blocker_raise`, `Compiler::tail_blocker_lower`).

Read by the coordinator on `27f093f8`: the diff of the correction under
`crates/compiler/src` (the guard and three doc comments, nothing else), the commit's
file list, the reports. The slowest kept case takes 0.69 s in the default mode.

The part run of the story on `7dfd3bdd`: `passed 3959 bound 3959 B 3925 F 34 R 0`. One
older test was red in the lane of realm sizes at size 200 with a collection at every
safe point, not in this unit's files:
`builtins_bigint_json_and_number::json_stringify_at_the_memory_budget`; another unit of
the wave repairs it. Not run by the coordinator: the gate, the stack profiles on the
merged head and the full run. Goldens of the disassembly that other units add are made
again at the join.
