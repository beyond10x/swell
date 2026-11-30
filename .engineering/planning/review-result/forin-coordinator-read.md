---
format: aep.planning-md/3
id: review-result:forin-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit forin after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-for-in-initializer-and-call-targets
revision: 1
---
Coordinator's read of the unit `forin`
(`story:annexb-for-in-initializer-and-call-targets`, wave big-4, slice 18) after one
adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the wave
branch.

What the unit is. Two forms of Annex B, both in non-strict code only. The head
`for (var a = init in obj)` (`#sec-initializers-in-forin-statement-heads`) parses to
`ForInTarget::VarInit(BindingTarget, ExprId)`; the compiler evaluates the initializer
once and puts it to the `var` binding before the head's expression
(`for_in_initializer` in `crates/compiler/src/statement.rs`), and an anonymous function
in it takes the name of the `var`. A call with arguments as the target of `=`, a
compound assignment that is not logical, an update, or a for-in, for-of or for-await
head (`#sec-runtime-errors-for-function-call-assignment-targets`) is no early error:
`Checker::target` takes a second argument `web_compat`, the compiler's `Target::Call`
evaluates the call, drops its value and emits the new instruction
`ThrowReferenceError(k)`. Strict code, the logical assignments, an optional call,
`new f()` and the targets inside an assignment pattern keep the early error. The
refusal "initializer in a for-in head is not supported before slice 18" and
`Parser::refuse_at` are gone. Two commits on the base `c4a79e4a`: `c0268543` and
`14eaa726` (the correction). 34 files; 123 added and 35 removed lines in 11 source
files of `swell-syntax`, `swell-compiler` and `swell`.

Pass 1 (on `c0268543`): no defect, five findings.

- One mutant passed the unit's tests: the `VarInit` arm of `Stmt::children`
  (`crates/syntax/src/ast.rs`) emptied, so that the initializer is not walked for early
  errors (`for (var a = (1 = 2) in {}) ;` parses).
- Two guards no input reaches: `web_compat` false at the two pattern callers of
  `Checker::target` (the parser refuses a call in a pattern first), and `!self.strict`
  in the compiler's arm for a call target (the early check refuses strict code first).
- A claim without a test: `for await (f() of x)` in non-strict code, `**=`, and the
  `&&=` and `||=` exceptions.
- A note: the code the compiler emits after the `ThrowReferenceError` of a call target
  is unreachable and would pop an empty stack (`f() += 1`: `Number 1`, `Add`). Nothing
  checks stack depth per instruction today.
- What held: 27 added cases over the call forms, the order of evaluation, the loop
  handlers, the function name of the initializer, and the ledger of the parse.

Correction (`14eaa726`): the pass's four files are the unit's
(`crates/syntax/tests/annexb_targets.rs` with the modules `parses`, 11 tests, and
`ledger`, 2; the modules `calls`, 6, and `initializers`, 4, in
`crates/swell/tests/annexb_targets.rs`); the mutant fails
`annexb_targets::parses::for_in_initializer_is_checked_for_early_errors` with 11 forms;
the fixtures gain `for await (f() of x)`, `f() **= 1`, `<<=`, `>>>=` and the early
errors of `f() &&= 1` and `f() ||= 1`; the two dead guards carry a comment each that
says why no input reaches them. `swell-syntax` and `swell-compiler`: 219 tests passed;
the filter `annexb_targets:: | lexical_declarations:: | language::` of `swell`: 72
passed; with a collection at every safe point `annexb_targets::`: 11 passed, the
slowest 1.01 s wall; `swell-test262`: 87 passed.

Read by the coordinator on `14eaa726`: the diff of the 11 source files (the variant
with its `HeapBytes` and `children` arms, the head in `parser/statement.rs`, the
checker's `target`, the resolver's site and given name, the compiler's reference, read
and put of `Target::Call`, the instruction in `bytecode.rs`, `disasm.rs` and
`dispatch.rs`), the reports. One point for a later unit: a check of stack depth per
instruction must treat the code after `ThrowReferenceError` as unreachable.

The part run of the story on `14eaa726`: `passed 19 bound 19 B 11 F 8 R 0`. Not run by
the coordinator: the gate and the full run.
