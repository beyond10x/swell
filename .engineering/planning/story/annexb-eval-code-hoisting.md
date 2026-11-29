---
format: aep.planning-md/3
id: story:annexb-eval-code-hoisting
kind: story
status: draft
title: 'B.3.2 block functions in eval code: the walk, the var binding and its bit'
summary: dynamic_code.rs eval_declaration_instantiation, catch-record flag; order 3; 468 cases (386 failing, 82 passing)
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
revision: 3
---
## Context

B.3.2.3, `#sec-web-compat-evaldeclarationinstantiation`: the step EvalDeclarationInstantiation gets in non-strict eval code, direct or indirect, for each function declared in a Block, a `case` or `default` clause or a `try` block of the eval code (if-clause blocks included). For each such declaration `f` named F whose static test passes (`Scope::annex_b` of the eval code, `story:annexb-function-code-hoisting`): walk the environments from the eval's LexicalEnvironment out to the VariableEnvironment, passing over the records of `with` statements (object records); a record that has a binding F makes `bindingExists` true, with the exception of B.3.4 (a record that is the environment of a `catch` clause is passed over). Then, when the VariableEnvironment is the global environment: `fnDefinable` is false when its [[DeclarativeRecord]] has F (`HasLexicalDeclaration`), else CanDeclareGlobalVar(F); in any other VariableEnvironment `fnDefinable` is true. When `bindingExists` is false and `fnDefinable` is true: if no top-level function or `var` of the eval code and no earlier candidate is named F (declaredFunctionOrVarNames), the binding is created, deletable and `undefined` (`CreateGlobalVarBinding(F, true)` on the global environment; on a declarative record, a mutable binding initialized `undefined` unless the record has F), and the declaration, when evaluated, copies the block binding's value to the VariableEnvironment's binding with `SetMutableBinding(F, value, false)`. A declaration whose checks fail keeps its block binding and nothing else, and throws nothing.

After `story:annexb-function-code-hoisting` the compiler emits, at each candidate's place in the eval code, the load of the block binding and `AnnexBStore { index }`, which stores into `Frame::var_env` only when bit `index` of the frame is set (`Frame::enable_annex_b`); `Code::annex_b` lists the candidates in source order. This story is the run-time half for eval code: it walks, makes the bindings and sets the bits. The existing walk of step 3 of the same instantiation (`eval_var_conflicts`, `crates/swell/src/dynamic_code.rs` line 819 on `ce8b09cb`) has the same shape: from `EvalEnvironments::caller` to `EvalEnvironments::variable`, passing `with` records, with a step per record; the new walk is a second function beside it that answers "binding exists" instead of throwing, and does not change that function's answers.

The list of this story, `docs/plan/slice-18/story-eval.cases.txt`, is the key `eval` of `docs/plan/slice-18/scan.tsv`: 468 cases, 386 failing and 82 passing, all `test/annexB/language/eval-code/`: 308 under `direct/` (`*-eval-func-*` where the caller is a function, `*-eval-global-*` where it is a script, `var-env-lower-lex-catch-non-strict.js`, `*decl-nostrict.js`) and 160 under `indirect/` (`*-eval-global-*`). The 82 passing are the families whose answer is "no hoisting" (an early-error conflict, a parameter, an existing lexical binding) and must go on passing.

## Domain relations

- None new: the binding is a property of the global object or a binding added to a declarative record by the existing code of eval.

## Change

Failing tests first: the runner part below on the base, and the tests named under Tests, red on the base.

- `crates/swell/src/dynamic_code.rs`, `eval_declaration_instantiation` (line 740): a new block after steps 8 and 10 of the global case (line 776, the end of `if envs.variable.is_none() { .. }`) and before step 17, only for non-strict code: for each entry `i` of `code.annex_b`, in source order, one step per entry and one per record walked: the walk above, then the creation as the text says (a set of the names already created, charged by entry and credited when the function returns, as the file's other sets are; the names of `code.function_declarations` and `code.var_names` count as already present, since step 18 makes those bindings), then `frame.enable_annex_b(i)`. The new walk is a function of its own placed after `eval_var_conflicts`; steps 17 and 18 and the function `eval_var_conflicts` are not changed. The frame is the one `run_frame` made for the eval code (`eval_frame`, line 499); the unit passes it as the file's other helpers get it. The doc comment of the function (line 715 on) loses the line "The block-level function declarations of B.3.2.3 (step 12) are slice 18" and says what the block does.
- The `catch` exception: `SlotKind::Mutable` (`crates/swell/src/env/mod.rs` line 103) covers a `var`, a parameter, `arguments`, a `catch` parameter and a block function's binding alike, so a record's names alone do not say that the record is a catch clause's. The unit adds the distinction in the least shared way: a flag on the record, set where the catch environment is made (the instructions that make it are named in `docs/design/engine.md`, "Lexical bindings", the catch paragraph), is preferred to a new `SlotKind`, which every `match` on the kind in the engine would have to handle; the report names the choice. The files this may add a hunk to are `crates/swell/src/env/mod.rs`, `crates/swell/src/env/declarative.rs` and `crates/swell/src/interp/lexical.rs`, each named in the report if touched; `crates/compiler/` is not touched.
- The tests of earlier slices that this turns red, with the change that keeps their subject: `crates/swell/tests/block_functions.rs`, `a_block_function_in_eval_code_belongs_to_its_block`: the sloppy answers of its list (`eval("{ function f() { return 1; } } typeof f")`, `eval("{ function f() {} }"); typeof f`, the `function g()` line, the `(0, eval)` lines and the `switch (a)` line) become `"function"`, the strict halves and `'use strict'` eval stay, and the subject, that the block's own binding is the block's, stays in `eval("{ function f() { return 1; } f(); }")` and in new lines that reassign the hoisted var and read the block's binding; its doc comment and the file header (lines 10 and 80 to 86) say B.3.2 is delivered for eval code. `crates/swell/tests/eval.rs`, `crates/swell/tests/dynamic_function.rs` and `crates/swell/tests/lexical_declarations.rs` (`lexical_declarations_of_eval_code_live_in_their_own_record`, line 270), only where a source declares a function in a block of non-strict eval code: found by running the modules once; each is named in the report with its change.
- Tests (3 added, in `crates/swell/tests/block_functions.rs` after the tests of `story:annexb-global-code-hoisting` or, if that story is not merged yet, after `a_non_strict_block_function_is_assigned_to_the_var_when_its_declaration_is_evaluated`): `an_eval_block_function_var_is_deletable_and_a_catch_parameter_does_not_stop_it` (`delete f` after the eval answers true; `try { throw 1 } catch (f) { eval("{ function f() {} }") }` makes a var `f` of the function, B.3.4), `a_block_function_in_eval_code_does_not_hoist_over_a_caller_let_with_or_parameter_binding` (a caller's `let f`, a caller's block function `f`, a parameter `f`: no var, no throw, the block binding works) and `many_eval_block_functions_are_charged_a_step_each` (an eval of `limit / 2` blocks that each declare a function ends with the step budget's termination, not a fault). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/dynamic_code.rs`: the block in `eval_declaration_instantiation`, the new walk after `eval_var_conflicts`, the doc comment; nothing else in the file. `crates/swell/src/script.rs`, `interp/frame.rs`, `interp/dispatch.rs`, `crates/compiler/`, `crates/syntax/`: none. `crates/swell/tests/main.rs`: no line. `conformance/host/surface.txt`, `realm_places.txt`: none.

## Documentation text

For `for-coordinator.md`: the paragraph "Block functions in eval code" for decision 3 of `docs/design/engine.md` (the walk, B.3.4 and the record flag), and in the design's section on eval the removal of "slice 18" from the sentence on block-level functions.

## Requirements

No host requirement. No public name of the host interface changes. Depends on `story:annexb-function-code-hoisting` (the candidate list, `AnnexBStore`, `Frame::enable_annex_b`).

Writes: `crates/swell/src/dynamic_code.rs`, `crates/swell/tests/block_functions.rs`, `crates/swell/tests/eval.rs`, `crates/swell/tests/dynamic_function.rs` and `crates/swell/tests/lexical_declarations.rs` (only the lines named), and, only for the catch flag, `crates/swell/src/env/mod.rs`, `crates/swell/src/env/declarative.rs` and `crates/swell/src/interp/lexical.rs`. Order 3; builds at the same time as `story:annexb-global-code-hoisting`, after `story:annexb-function-code-hoisting` merged.

## Acceptance

In non-strict direct and indirect eval code a function declared in a block is assigned to a `var` of the eval's VariableEnvironment when its declaration is evaluated, unless a binding of the caller's scopes, a lexical declaration of the global environment, an early error or a global object that takes no `var` forbids it, and the 468 cases of `docs/plan/slice-18/story-eval.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^eval::/) | test(/^dynamic_function::/) | test(/^lexical_declarations::/) | test(/^budgets::/)'` passes and `block_functions::` counts three tests more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-eval.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-eval.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 468 bound 468 B 82 F 386 R 0` and exits 0. The part holds 468 cases in up to two modes each, so the job names its time (`--timeout 30m`); the runner's step is the unit's to measure, and a part over the 10 minute limit is split by directory (`direct/` and `indirect/`) and each half checked with `check.sh` on its own list, which the unit produces from `story-eval.cases.txt` with `grep`.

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
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`; a conflict in that file is resolved by running the task again, taking either side first.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.
