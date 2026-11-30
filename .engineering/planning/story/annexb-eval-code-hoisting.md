---
format: aep.planning-md/3
id: story:annexb-eval-code-hoisting
kind: story
status: active
title: 'B.3.2 block functions in eval code: the walk, the var binding and its bit'
summary: dynamic_code.rs eval_declaration_instantiation, catch-record flag; order 4; 468 cases in two lists (386 failing, 82 passing)
relations:
- decomposes: epic:slice-18-annex-b
- depends_on: story:annexb-function-code-hoisting
scope:
- confidence: cited
  path: crates/swell/src/dynamic_code.rs
- confidence: inferred
  path: crates/swell/src/env/declarative.rs
- confidence: inferred
  path: crates/swell/src/env/mod.rs
- confidence: inferred
  path: crates/swell/src/interp/lexical.rs
- confidence: cited
  path: crates/swell/tests/block_functions.rs
- confidence: cited
  path: crates/swell/tests/dynamic_function.rs
- confidence: cited
  path: crates/swell/tests/eval.rs
- confidence: cited
  path: crates/swell/tests/lexical_declarations.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:09Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:10Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

B.3.2.3, `#sec-web-compat-evaldeclarationinstantiation`: the step EvalDeclarationInstantiation gets in non-strict eval code, direct or indirect, for each function declared in a Block, a `case` or `default` clause or a `try` block of the eval code (if-clause blocks included). For each such declaration `f` named F whose static test passes (`Scope::annex_b` of the eval code, `story:annexb-function-code-hoisting`): walk the environments from the eval's LexicalEnvironment out to the VariableEnvironment, passing over the records of `with` statements (object records); a record that has a binding F makes `bindingExists` true, with the exception of B.3.4 (a record that is the environment of a `catch` clause is passed over). Then, when the VariableEnvironment is the global environment: `fnDefinable` is false when its [[DeclarativeRecord]] has F (`HasLexicalDeclaration`), else CanDeclareGlobalVar(F); in any other VariableEnvironment `fnDefinable` is true. When `bindingExists` is false and `fnDefinable` is true: if no top-level function or `var` of the eval code and no earlier candidate is named F (declaredFunctionOrVarNames), the binding is created, deletable and `undefined` (`CreateGlobalVarBinding(F, true)` on the global environment; on a declarative record, a mutable binding initialized `undefined` unless the record has F), and the declaration, when evaluated, copies the block binding's value to the VariableEnvironment's binding with `SetMutableBinding(F, value, false)`. A declaration whose checks fail keeps its block binding and nothing else, and throws nothing.

After `story:annexb-function-code-hoisting` the compiler emits, at each candidate's place in the eval code, the load of the block binding and `AnnexBStore { index }`, which stores into `Frame::var_env` only when bit `index` of the frame is set (`Agent::enable_annex_b`, `crates/swell/src/interp/mod.rs`); `Code::annex_b` lists the candidates in source order. This story is the run-time half for eval code: it walks, makes the bindings and sets the bits. The existing walk of step 3 of the same instantiation (`eval_var_conflicts`, `crates/swell/src/dynamic_code.rs` line 819 on `ce8b09cb`) has the same shape: from `EvalEnvironments::caller` to `EvalEnvironments::variable`, passing `with` records, with a step per record; the new walk is a second function beside it that answers "binding exists" instead of throwing, and does not change that function's answers.

The list of this story is the key `eval` of `docs/plan/slice-18/scan.tsv`, committed as two files: 468 cases, 386 failing and 82 passing, all `test/annexB/language/eval-code/`. `docs/plan/slice-18/story-eval-direct.cases.txt` holds the 308 under `direct/` (309 runs; 55 passing and 253 failing: `*-eval-func-*` where the caller is a function, `*-eval-global-*` where it is a script, `*decl-nostrict.js`) and `docs/plan/slice-18/story-eval-indirect.cases.txt` the 160 under `indirect/` (160 runs; 27 passing and 133 failing: `*-eval-global-*`). The 82 passing are the families whose answer is "no hoisting" (an early-error conflict, a parameter, an existing lexical binding) and must go on passing.

## Domain relations

- None new: the binding is a property of the global object or a binding added to a declarative record by the existing code of eval.

## Change

Failing tests first: the runner part below on the base, and the tests named under Tests, red on the base.

- `crates/swell/src/dynamic_code.rs`, `eval_declaration_instantiation` (line 740): a new block after steps 8 and 10 of the global case (line 776, the end of `if envs.variable.is_none() { .. }`) and before step 17, only for non-strict code: for each entry `i` of `code.annex_b`, in source order, one step per entry and one per record walked: the walk above, then the creation as the text says (a set of the names already created, charged by entry and credited when the function returns, as the file's other sets are; the names of `code.function_declarations` and `code.var_names` count as already present, since step 18 makes those bindings), then `self.enable_annex_b(i)?`, the `Agent` method of `story:annexb-function-code-hoisting` that charges the growth and sets bit `i` of the top frame, which is the frame `run_frame` made for the eval code (`eval_frame`, line 499). This story adds no accessor and no hunk in `frame.rs` or `interp/mod.rs`. The new walk is a function of its own placed after `eval_var_conflicts`; steps 17 and 18 and the function `eval_var_conflicts` are not changed. The doc comment of the function (line 715 on) loses the line "The block-level function declarations of B.3.2.3 (step 12) are slice 18" and says what the block does.
- The `catch` exception: `SlotKind::Mutable` (`crates/swell/src/env/mod.rs` line 103) covers a `var`, a parameter, `arguments`, a `catch` parameter and a block function's binding alike, so a record's names alone do not say that the record is a catch clause's. The unit adds the distinction in the least shared way: a flag on the record, set where the catch environment is made (the instructions that make it are named in `docs/design/engine.md`, "Lexical bindings", the catch paragraph), is preferred to a new `SlotKind`, which every `match` on the kind in the engine would have to handle; the report names the choice. The files this may add a hunk to are `crates/swell/src/env/mod.rs`, `crates/swell/src/env/declarative.rs` and `crates/swell/src/interp/lexical.rs`, each named in the report if touched; `crates/compiler/` is not touched.
- The tests of earlier slices that this turns red, with the change that keeps their subject: `crates/swell/tests/block_functions.rs`, `a_block_function_in_eval_code_belongs_to_its_block`: the sloppy answers of its list (`eval("{ function f() { return 1; } } typeof f")`, `eval("{ function f() {} }"); typeof f`, the `function g()` line, the `(0, eval)` lines and the `switch (a)` line) become `"function"`, the strict halves and `'use strict'` eval stay, and the subject, that the block's own binding is the block's, stays in `eval("{ function f() { return 1; } f(); }")` and in new lines that reassign the hoisted var and read the block's binding; this story changes entries only: the header of the file and the doc comment are rewritten once by `story:annexb-function-code-hoisting`, in words that hold for all three stories of B.3.2. `crates/swell/tests/eval.rs`, `crates/swell/tests/dynamic_function.rs` and `crates/swell/tests/lexical_declarations.rs` (`lexical_declarations_of_eval_code_live_in_their_own_record`, line 270), only where a source declares a function in a block of non-strict eval code: found by running the modules once; each is named in the report with its change.
- Tests (3 added, in `crates/swell/tests/block_functions.rs`, appended after the last test of the file on the story's base; the global story appends its own after the last test of its base, and the later merge keeps both blocks): `an_eval_block_function_var_is_deletable_and_a_catch_parameter_does_not_stop_it` (`delete f` after the eval answers true; `try { throw 1 } catch (f) { eval("{ function f() {} }") }` makes a var `f` of the function, B.3.4), `a_block_function_in_eval_code_does_not_hoist_over_a_caller_let_or_a_separate_parameter_record` (a caller's `let f`, a caller's block function `f`, and a parameter `f` of a function whose parameters have an initializer, which lives in a separate parameter record that the walk visits, so `bindingExists` is true: no var, no throw, the block binding works; a `with` object that has `f` is passed over and does not stop the var; and a second line that a simple parameter `f` of a function with simple parameters is overwritten, because it lives in the variable environment that the walk does not reach, as the eight `func-block-decl-eval-func-no-skip-param` cases assert: the parameter is the function after the eval) and `many_eval_block_functions_are_charged_a_step_each` (an eval of `limit / 2` blocks that each declare a function ends with the step budget's termination, not a fault). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/dynamic_code.rs`: the block in `eval_declaration_instantiation`, the new walk after `eval_var_conflicts`, the doc comment; nothing else in the file. `crates/swell/src/script.rs`, `crates/swell/src/interp/frame.rs`, `interp/mod.rs`, `interp/dispatch.rs`, `crates/compiler/`, `crates/syntax/`: none. `BuiltinId`, `run_builtin` and the shared lists of the library: none. `crates/swell/tests/main.rs`: no line. `conformance/host/surface.txt`, `realm_places.txt`: none.

## Documentation text

For `for-coordinator.md`: the paragraph "Block functions in eval code" for decision 3 of `docs/design/engine.md` (the walk, B.3.4 and the record flag), and in the design's section on eval the removal of "slice 18" from the sentence on block-level functions.

## Requirements

No host requirement. No public name of the host interface changes. Depends on `story:annexb-function-code-hoisting` (the candidate list, `AnnexBStore`, `Agent::enable_annex_b`).

Writes: `crates/swell/src/dynamic_code.rs`, `crates/swell/tests/block_functions.rs` (entries and appended tests only), `crates/swell/tests/eval.rs`, `crates/swell/tests/dynamic_function.rs` and `crates/swell/tests/lexical_declarations.rs` (only the lines named), and, only for the catch flag, `crates/swell/src/env/mod.rs`, `crates/swell/src/env/declarative.rs` and `crates/swell/src/interp/lexical.rs`. Order 4; builds at the same time as `story:annexb-global-code-hoisting`, after `story:annexb-function-code-hoisting` merged.

## Acceptance

In non-strict direct and indirect eval code a function declared in a block is assigned to a `var` of the eval's VariableEnvironment when its declaration is evaluated, unless a binding of the caller's scopes, a lexical declaration of the global environment, an early error or a global object that takes no `var` forbids it, and the 468 cases of `docs/plan/slice-18/story-eval-direct.cases.txt` (308) and `docs/plan/slice-18/story-eval-indirect.cases.txt` (160) pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^eval::/) | test(/^dynamic_function::/) | test(/^lexical_declarations::/) | test(/^budgets::/)'` passes and `block_functions::` counts three tests more than on the base; then one job names its time, `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-eval-direct.cases.txt docs/plan/slice-18/story-eval-indirect.cases.txt docs/plan/slice-18/guard-statements.cases.txt` (`--timeout 30m` is the `SLOT_TIMEOUT=30m` of a call the shim wraps; a `timeout` around the command extends nothing), and on the workstation `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-eval-direct.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 308 bound 308 B 55 F 253 R 0` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-eval-indirect.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 160 bound 160 B 27 F 133 R 0`, each exiting 0 (the script counts the cases of its list only, so the two lines sum to 468, 82 and 386). If the part does not end in that one job (exit 124), it runs as two halves, each in its own job with the same flags: the first with `story-eval-direct.cases.txt` and the guard list, the second with `story-eval-indirect.cases.txt` alone, and each list is checked against its own half's `runs.tsv`; the guard list is on the first half only, and a guard case that regressed is a line `regressed` of the first check. The unit times the part once (the job's seconds, from `slot status` or the job's record) and names the seconds in its report. Pre-state: with a copy of the base run as the third argument the two checks print `passed 55 bound 55 B 55 F 253 R 253` and `passed 27 bound 27 B 27 F 133 R 133`.

## Out of scope

Function code (`story:annexb-function-code-hoisting`), script code (`story:annexb-global-code-hoisting`); `docs/design/` text; a change to EvalDeclarationInstantiation steps 3 to 18 other than the block named.


## Rules every story carries

- No `unsafe` (every crate forbids it), no third-party crate, no panic in library code (no `unwrap`, `expect`, unchecked index or arithmetic that can overflow; an error is a completion or a `Result`). The engine crates are `#![no_std]` with `extern crate alloc`: `core::` and `alloc::` paths, float functions from `swell_num`, `task libm-check` holds this.
- The failing test is written first and its red output kept for the report. A test of the story's own is added only for what test262 does not hold (a host requirement, a limit or budget, a charge of steps or bytes, a fault the engine must not raise); each is under 1.5 CPU seconds alone, one over 5 s is named with its time in the report, and the story says how many it adds.
- Time: a test runs at most 60 s, the gate's test steps end within 120 s, a pool job ends within 10 minutes unless it names its time with `slot --timeout` (30 minutes at most; `SLOT_TIMEOUT=30m cargo ...` for a call the shim wraps). A job that ended with exit 124 is not started again unchanged. A `timeout` wrapped around a command extends nothing.
- No Python in anything committed (Rust, POSIX sh, awk). A script that only measures, probes, watches or waits starts without the `slot` prefix; a build or a test takes it (`slot task check`, `cargo` through the shim).
- One integration-test binary per crate: a new test file goes under `crates/<crate>/tests/` and `sh taskfiles/test-main.sh write` regenerates `tests/main.rs`, which a unit that meets a conflict in it regenerates, taking either side. No debug info in test builds. An expensive product is made once, never per test.
- No person's name, login, employer name, home path or private host name, no decision number of a session, no time estimate and no effort size in any file of the repository or in a commit message.
- Public names of the host interface (`conformance/host/surface.txt`, compared by the gate) change only where the story says so. The files that are the coordinator's are not edited: `CHANGELOG.md`, `AGENTS.md`, `README.md`, `Cargo.lock`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/slices-delivered.txt`, `website/data/status.json`, `docs/plan/waves.md`, `docs/plan/slice-18/` and everything under `.engineering/`; the text a story would put there goes into `<scratch>/for-coordinator.md` and the report says so.
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`. The generated fixtures (`realm_places.txt`, the sizes line of `crates/swell/tests/builtins_symbol_values.rs`, `crates/swell/tests/main.rs`) are regenerated at a merge and never picked by text: `task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, then `sh taskfiles/test-main.sh write`.
- The shared lists of the library (the `BuiltinId` enum, the dispatch line of `run_builtin`, the fault lists of its parts, `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` of `crates/swell/src/object/array.rs`) are written by units of other slices at the same time: a story that adds to one adds after the last entry of its group on its base, lists the file in its writes, and says "the same line" where two stories of the slice edit one line. The parts of `run_builtin` hold nine groups at most: a story that adds a group to a part counts the groups of the part on its base. The stories of this slice that add no `BuiltinId`, no arm of `run_builtin` and no part say so in their insertion points.
- `docs/plan/slice-18/check.sh` counts `passed`, `bound`, `B`, `F` and `R` over the cases of the story's list only, never over a guard case, and prints a line `regressed` for a guard case or a case of the list whose run passed before and does not pass after; the acceptance line of each story is what it prints over the part run of the story's list and its guard list. The script is the decomposition's and a unit does not change it.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.

## As delivered

Delivered on 2026-11-30 by the unit `evhoist` (`impl/evhoist`: `0824ec8c`, the correction
`1433f388`, the wave branch taken in `af7d86b0` and two test files in `73f45ab0`, on the
base `95223f46`), read by one adversary pass and by the coordinator.

- The record of a Catch clause is told by a mark on the names of its table, not by a flag
  on the record: `SlotName::catch_parameter` (bit 29 of the four bytes; the index keeps
  29 bits), set by the compiler for a parameter that is a name (`PushNamedEnv`) and for a
  pattern (the scope `ScopeKey::CatchParameter`). `SlotNames::is_catch_parameter` reads
  it; the walk of the hoisting and `eval_var_conflicts` of step 3 both pass over such a
  record. The story named no file of the compiler; `bytecode.rs`, `statement.rs`,
  `class.rs`, `lib.rs` and `disasm.rs` changed, and one golden
  (`with-var-initializer.disasm`).
- The step is step 13 of the pinned draft's list of B.3.2.3; the story's "step 12" is of
  an older draft.
- A parameter `f` of a function whose parameters have an initializer: an eval code in a
  parameter initializer meets the parameters' record in its walk and makes no `var`; an
  eval code in the body does not meet it, and the `var` is made and shadows the
  parameter. One test holds both answers.
- `many_eval_block_functions_are_charged_a_step_each` compares two eval codes of equal
  length (a candidate and a generator, which is none) and does not eval half the step
  limit of blocks: the source's length alone would end the run.
- `Agent::enable_annex_b`: the `expect(dead_code)` attribute is removed.
- The strict guard around the call of `eval_block_functions` is gone (strict code has no
  candidate); a `debug_assert!` in the function says so. It is the one debug assertion
  of the engine crates.
- The charge of the list of declared names (`ChargedVec<Key>`) shows in no budget; a
  library test reads the charged bytes through a hook of test builds while the list
  lives.
- `an_eval_without_a_candidate_costs_what_it_cost_before` holds the steps of four evals
  as numbers (20, 57, 43, 35); they held across the merge of the wave branch.
- `block_function_tables::script_eval_and_function_constructor_code_answer_as_before`:
  three eval entries read `"function"` where they read `"undefined"`.
- Tests: 31 in `crates/swell/tests/block_functions.rs` (the story's four, the
  adversary's 14 adopted in the correction, one of them split in two), one in the
  compiler's `compile.rs`, one in the library.
- The part run of the story: 468 of 468 cases pass.
