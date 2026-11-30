---
format: aep.planning-md/3
id: review-result:fnparam-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit fnparam after one adversary pass: ready to merge'
relations:
- reviews: story:function-declaration-named-like-a-destructured-parameter
revision: 1
---
Coordinator's read of the unit `fnparam`
(`story:function-declaration-named-like-a-destructured-parameter`, wave big-4, slice 19)
after one adversary pass, 2026-11-29. Verdict: ready to merge into the wave branch.

What the unit is. A function whose parameter list is not simple binds each parameter as
a lexical binding. A function declaration of the body named like one of them, or like a
name inside a pattern, resolved to that binding, and the store of the declarations in
`compile_function` answered a malformed tree, which ended the parse as an engine fault.
The store now takes a lexical binding at a local or an environment slot. One commit,
`0859ef8d`, on the base `db0886e9`: 2 files, 20 lines added and 1 removed
(`crates/compiler/src/function.rs` and one language script). `resolve.rs` is untouched.
The part run of 669 files reads `passed 669 bound 669 B 668 F 1 R 0`:
`staging/sm/extensions/regress-591450.js` passes in both modes.

Pass 1 (on `0859ef8d`): nothing found.

- The question of the coordinator before the pass: with an expression in the parameter
  list the declarations of the body live in a second environment, and a closure made in
  a parameter initializer must see the parameter, not the function. The adversary's
  scripts hold it: such a list never reaches the new arms, because the resolver gives the
  names of the body their own scope there; a list with patterns and no expression has one
  environment and owes the function in both places, which the head answers.
- The store is unchecked and runs after every parameter is initialized: a read of a
  parameter inside its own initializer still throws, and a closure leaked from a computed
  key, a nested default or a rest default sees the parameter.
- Generators, async functions, async generators, methods, setters, constructors, `new
  Function`, mapped and unmapped `arguments`, `eval` and `with` in the body: right values
  in both modes and both collection modes. No other store of the compiler answers a
  malformed tree for a name of a pattern parameter.
- Two mutants (the local slot off by one, the hops off by one) are caught by the unit's
  own script.
- 15 of the adversary's 43 scripts are red on the base with the engine fault and green on
  the head. None of the 43 is taken into the tree: the unit's script holds both mutants,
  and each language script adds to the gate's test step.

Read by the coordinator on `0859ef8d`: the diff. Not attacked by the pass: the step and
memory charge of the new arms beyond reading that they emit the instructions of the old
arms. Not run by the coordinator: the gate and the full run.
