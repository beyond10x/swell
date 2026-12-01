---
format: aep.planning-md/3
id: review-result:evhoist-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit evhoist after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-eval-code-hoisting
revision: 1
---
Coordinator's read of the unit `evhoist` (`story:annexb-eval-code-hoisting`, wave big-4,
slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. B.3.2.3: a block function of non-strict eval code, direct or indirect,
gets a `var` binding of the eval code's VariableEnvironment in
EvalDeclarationInstantiation (`dynamic_code.rs`, `eval_block_functions`), over
`Code::annex_b` and the frame's bits of the function-code unit. Commits on the base
`95223f46` (the function-code unit before its correction): `0824ec8c` (the unit),
`1433f388` (the correction), `af7d86b0` (the wave branch at `cacf473f` taken, no conflict)
and `73f45ab0` (two test files after the merge).

Pass 1 (on `0824ec8c`): 14 cases, one red.

- The red case: a `catch` parameter that is a pattern (`catch ({ f })`, `catch ([f])`)
  stopped the hoisting and made `eval("var f")` a SyntaxError. The draft passes over the
  record of a Catch clause whatever the form of its parameter. The unit had named it as
  a deviation.
- Six mutants passed the unit's four tests: the place of the call among the steps, the
  order of the calls on the global object, the comparison's step charge.
- Four showed in nothing observable: a strict guard that no code reaches, `add_binding`
  over a name the record has, the catch exemption for any table of slots, the charge of
  the list of declared names.

Correction (`1433f388`), by a ruling of the coordinator: the engine follows the draft.
The compiler marks the names of a catch parameter's table (`SlotName::catch_parameter`,
bit 29 of the four bytes; the index keeps 29 bits and the constructors refuse a larger
one), for a name and for a pattern; `SlotNames::is_catch_parameter` reads it, and the
walk of step 13 and the older check of step 3 (`eval_var_conflicts`) both use that read.
A record carries no byte for it. One golden of the compiler moved
(`with-var-initializer.disasm`, `PushNamedEnv 0 catch "e"`). The pass's 14 cases are the
unit's (15 after one split for weight). The strict guard is replaced by a
`debug_assert!`, the one of the engine crates, with its reason. The charge of the list
of declared names is held by a library test that reads the charged bytes while the list
lives. 19 mutants, among them three for the mark, each fail a named test.

The merge of the wave branch (`af7d86b0`, `73f45ab0`): no conflict. The table test
`block_function_tables::script_eval_and_function_constructor_code_answer_as_before`
gains `"function"` for three eval entries, as B.3.2.3 asks. One budget test of the unit
took its reference from a run the merge changed and takes both references from runs
ended by the same budget now. The four step pins of an eval without a candidate (20, 57,
43, 35) held.

Results the unit reports on `73f45ab0`: the whole of `swell --test main` in the default
mode, 2,629 run, 2,627 passed; the two red tests
(`builtins_weak_ref_checkpoints::step_budget_sweep_returns_the_counter` and
`private_methods::memory_budget_at_every_8_bytes_across_two_levels`, killed at 60 s) are
red on the wave head without the unit and are the work of
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`. The filter
with a collection at every safe point: 226 passed. The compiler and syntax crates: 265
passed. `cargo fmt` and clippy exit 0. The part run reads `test262-slice 18 468 469 0 0
468 468 0 0`, with `passed 308`, `passed 160` and `passed 1798` for the direct list, the
indirect list and the guard. Each of the 31 tests of `block_functions::` alone: at most
0.96 CPU seconds in the default mode and 1.78 with a collection at every safe point.

Two slips of the unit, named: one version call of a Python interpreter, and the proof of
the two red tests on the wave head was built in a copy of the commit outside a managed
worktree. Neither left a file in the repository.

Read by the coordinator on `73f45ab0`: the reports, the pass, the hunks of the mark in
the compiler and of its read in `env/mod.rs`. Not run by the coordinator: the gate and
the full run. The unit of script code shares `block_functions.rs` with this one and takes
the wave branch after this merge.
