---
format: aep.planning-md/3
id: review-result:optchain-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit optchain after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:optional-chain-evaluation-defect
revision: 1
---
Coordinator's read of the unit `optchain` (`story:optional-chain-evaluation-defect`, wave
big-4, slice 19) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. A call whose callee is itself a call of the same optional chain
(`null?.()()`, `null?.a()()`, `o.a.b?.()()()`) left the outer call's this value on the
stack when the inner `?.` short-circuited: the outer call ran on `undefined`, or the run
ended as an engine fault. One new arm in `callee()` of `crates/compiler/src/expression.rs`:
when the callee is a call or an optional call and a chain is open, the callee is
evaluated first and the this value `undefined` is put under it (`Undefined`, `Bury(1)`).
Two commits on the base `db0886e9`: `b05e7c03` (the arm and one language script of 17
comparisons) and `2f068cc2` (the correction). The part run of 241 cases reads `passed 241
bound 241 B 240 F 1 R 0`.

Pass 1 (on `b05e7c03`): no defect in the change; one test was missing.

- Every form of the brief gave the right value or the expected error, with no engine
  fault: member, index and private callees after a short-circuited call, `super`
  members, `new` and spread arguments, `delete` and `typeof` of such chains, a chain
  inside the arguments of an open chain, arrows and functions in arguments, `eval` as
  callee, `import()` and `super()` in a chain, `with` bindings, a generator with `yield`
  in an argument; the stack is balanced in operand position on both paths, in both
  modes.
- Four mutants of the arm fail the unit's script. The fifth, the guard on an open chain
  removed, passed all 49 language tests and 57 compiler tests: outside a chain a call
  of a call would then take two more instructions, with the same values. The claim that
  the code outside a chain is unchanged had no test.
- Correction 1 (`2f068cc2`): the adversary's golden source is taken as
  `crates/compiler/tests/sources/call-of-a-call-outside-a-chain.js` with its
  disassembly; with the guard removed `disassembly_matches_for_each_source` fails. The
  five language scripts of the pass are not taken: the unit's script fails the other
  four mutants, and the five cost 2.3 to 2.7 s with a collection at every safe point.

Read by the coordinator on `2f068cc2`: the diff of the arm and the golden. Not attacked
by the pass: a chain across `await`, the resolution of a real `import()`, and the hunk of
the tail-call unit in the same file's callers (`return` of such a call in strict code):
that pair is checked on the join of the two units. Not run by the coordinator: the gate
and the full run.
