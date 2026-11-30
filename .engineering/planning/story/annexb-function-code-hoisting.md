---
format: aep.planning-md/3
id: story:annexb-function-code-hoisting
kind: story
status: active
title: 'B.3.2 block functions in function code: candidates, duplicates and the var copy'
summary: Scope::annex_b from early.rs, resolve.rs var, AnnexBStore, Agent::enable_annex_b, goldens; order 3; 159 cases (125 failing, 34 passing)
relations:
- decomposes: epic:slice-18-annex-b
- depends_on: story:annexb-if-and-labelled-functions
scope:
- confidence: cited
  path: crates/compiler/src/bytecode.rs
- confidence: cited
  path: crates/compiler/src/disasm.rs
- confidence: cited
  path: crates/compiler/src/lib.rs
- confidence: cited
  path: crates/compiler/src/resolve.rs
- confidence: cited
  path: crates/compiler/src/statement.rs
- confidence: inferred
  path: crates/compiler/tests/sources
- confidence: cited
  path: crates/swell/src/interp/dispatch.rs
- confidence: cited
  path: crates/swell/src/interp/frame.rs
- confidence: cited
  path: crates/swell/src/interp/mod.rs
- confidence: cited
  path: crates/swell/tests/block_functions.rs
- confidence: cited
  path: crates/syntax/src/ast.rs
- confidence: cited
  path: crates/syntax/src/early.rs
- confidence: cited
  path: crates/syntax/src/lib.rs
- confidence: cited
  path: crates/syntax/src/scope.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:11Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:12Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
---
## Context

B.3.2 (`#sec-block-level-function-declarations-web-legacy-compatibility-semantics`) in function code (`#sec-web-compat-functiondeclarationinstantiation`) and B.3.2.4 (duplicate declarations, `#sec-web-compat-blockdeclarationinstantiation`), and, through the if-clause blocks of `story:annexb-if-and-labelled-functions`, B.3.3. In non-strict code a function declared in a Block, a `case` or `default` clause or a `try`, `catch` or `finally` block also gets a `var` binding of the enclosing function, when replacing the declaration by `var F;` would produce no early error and F is not a parameter name; the `var` starts as `undefined` (unless a `var`, parameter or function of that name exists, and never for `arguments`), and when the declaration is evaluated, at its place in the statement list, the value of the block's binding is copied to the `var`. A Block or CaseBlock of non-strict code may declare a function twice (the later wins; `let`, `const`, `var` or a class of the same name stay errors).

The design says what it adds and what it must not undo: `docs/design/engine.md` decision 3, "Function declarations in a block", item 4 (line 699): the `var` binding made by the instantiations "as a `var` is", an instruction at the declaration's place that copies the block binding's value, the block binding unchanged, and the duplicate declarations of non-strict code. Today non-strict code answers as strict code does: `crates/syntax/src/early.rs` lines 130 to 134 (the duplicate declarations "wait for slice 18"), `crates/swell/tests/block_functions.rs` lines 10 and 80 to 86.

The list of this story, `docs/plan/slice-18/story-fncode.cases.txt`, is the key `fncode` of `docs/plan/slice-18/scan.tsv`: 159 cases, 125 failing and 34 passing, all `test/annexB/language/function-code/`: 22 `block-decl-*`, 95 `if-decl-*` (else-decl a and b, else-stmt, no-else), 40 `switch-*` and 2 `function-redeclaration-*`. The 34 passing are cases that expect no var binding (the `skip` families: an early-error conflict, a parameter, `arguments`) or a strict function; they must go on passing. Global and eval code have lists of their own (`story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`), and the three stories build the same analysis once, here.

## Domain relations

- A function declaration in a block of non-strict code → the `var` binding of the enclosing function, script or eval code: zero or one for each declaration, decided statically by the early-error test and the names of the code, enabled for script and eval code by the instantiation at run time — inferable (inferred from ECMA-262 B.3.2.1 to B.3.2.3 and `docs/design/engine.md` line 699; no `ess/1` document declares it).

## Change

Failing tests first: the runner part below on the base (125 failing cases), and the tests of the section Tests that name the changed answers, red on the base.

The story builds the part of B.3.2 that is shared and the whole of it for function code. The two stories of global and eval code then fill what this one leaves empty and touch no file of this one.

- `crates/syntax/src/ast.rs`: `Scope` (line 1091) gets one field after `parameters_contain_direct_eval` (line 1121), `annex_b: Vec<AnnexBFunction>`, and a new `pub struct AnnexBFunction { pub name: String, pub function: FunctionId, pub statement: StmtId }` after `Scope`: the declarations of the body's own code (not a nested function's) that satisfy the static half of the test, in source order, one entry for each declaration, so duplicates are entries too. The static half: the code is non-strict; the declaration is a plain `FunctionDeclaration` (no generator, no async) directly in a Block, a `case` or `default` clause or a block of a `try`; replacing it by `var F` is no early error, that is `F` is no lexical name of any scope between the declaration's own block (its own binding does not count) and the top of the body, of a `catch` with a pattern as its parameter (a simple catch parameter does not conflict, B.3.4: the case family `skip-early-err-try` against `no-skip-try`), of a `for` head with `let` or `const` (`for`, `for-in`, `for-of`: the three `skip-early-err-for*` families) and of the body's top level (`let`, `const`, class); and `F` is no parameter name (`skip-param`, `skip-dft-param`). The run-time half (`F` is not `arguments`; no existing binding; for script and eval code the global and variable environments) is the instantiation's. `crates/syntax/src/early.rs` computes it, because only its walk holds the frames of the enclosing lexical names (`scope.rs` has none: `walk_step`, line 389, is a flat walk with an explicit stack; early.rs line 895 on and `Walker::label` show the frames' shape). `early::check` (line 327) answers `Vec<SyntaxError>` and cannot write `Scope`, which `scope::analyse` builds afterwards, so `check` gets a second output, the candidate lists by body (`Vec<AnnexBFunction>` for each body, keyed by the body's function), and `crates/syntax/src/lib.rs` carries it to `Scope::annex_b` at the two sites that call `check` and `analyse` (lines 298 and 640); `Scope`'s `heap_bytes` and the meter charge the list by entry, as the sets of names are. A `using` or `await using` binding of slice 15 is a lexical name like `let` in this test: that slice adds `DeclKind::Using` and `AwaitUsing` arms in `early.rs` and `scope.rs`, and the later merge of the two slices makes the conflict test list them with `let`, `const` and class.
- `crates/syntax/src/early.rs`, B.3.2.4: the frame check of a block's function names (the function of line 895 with its `functions: bool`, `frame_name`) lets two declarations of one name stand when the code is non-strict and every declaration of that name in that frame is a plain `FunctionDeclaration`; the module comment at lines 130 to 134 is updated. A `var` of the name in the block, a `let`, `const` or class stay errors in both modes (`function-redeclaration-block.js`, `-switch.js`).
- `crates/compiler/src/resolve.rs`: `function_body` (line 2494; slice 19's story `function-declaration-named-like-a-destructured-parameter` also edits this function, for parameters that are patterns, and excludes Annex B: this story's hunk is the loop over `scope.annex_b` after the parameters are declared, and the later merge of the two keeps both) declares, for each entry of `scope.annex_b` whose name is not an element of `var_names`, a parameter name or `arguments` (the run-time half for function code, and B.3.2.1 step 29.a), a `var` of the function in the function's variable scope (`Kind::Vars` when the parameters have expressions, line 2497 on), initialized `undefined`; a name that is already a var, a parameter or a function keeps its binding and its value. `declare_lexical` (line 1248) lets a second function of one name in one scope reuse the binding (the later closure replaces the earlier: `block_functions` in `crates/compiler/src/statement.rs`, line 650, makes both in source order into the one binding, which already gives the last the win). The store of the copy names the function's variable binding itself, not the name from the block's scope: a `catch (f)` or a `let f` of an intermediate scope must not be written (`block-decl-func-no-skip-try.js`).
- `crates/compiler/src/statement.rs`: the arm `Stmt::Empty | Stmt::Debugger | Stmt::FunctionDeclaration(_) => {}` (line 275) splits: a declaration that is an entry of `scope.annex_b` of the code being compiled emits, at its place in the list, the copy: load of the block binding (`Site::Declaration`), store to the function's `var`, `Pop`; in function code with the existing instructions only, always; in script and eval code the load is followed by the instruction `AnnexBStore` below in place of the store. The completion value of the statement is unchanged (it is empty).
- The part that script and eval code fill: `crates/compiler/src/bytecode.rs`: `Code` gets `annex_b: Vec<AnnexBEntry>` directly after `eval_scope` and before `template_sites` (line 1451 on; one entry for each declaration, in source order, the `functions` index and the name as a `strings` index; the byte charge `charged` counts it) and the instruction `AnnexBStore { index: u32 }` is appended after `ImportCall { options: bool }` (the last variant, line 998): it pops the value the load before it pushed and, when the bit `index` of the frame is set, stores it by name into the frame's VariableEnvironment as `SetMutableBinding(F, value, false)` does (`Frame::var_env`, frame.rs line 197: `None` is the global environment, a record is a declarative one whose binding is set with `set_declarative_binding`); with the bit clear it only pops. It does not look the name up from the block, where the block's own binding and any `catch (F)` or `let F` between would shadow the target. The third place of the file is the exhaustive match of `Instruction::target` (line 1002), where `Instruction::ImportMeta | Instruction::ImportCall { .. } => None` (line 1172) becomes `Instruction::ImportMeta | Instruction::ImportCall { .. } | Instruction::AnnexBStore { .. } => None`. `crates/compiler/src/disasm.rs`: its arm after `ImportCall` (line 540). `crates/compiler/src/lib.rs`: `compile_script` (line 132) and `compile_eval` (line 183) fill `Code::annex_b` from the scope they have, and emit the load and `AnnexBStore` where function code emits the plain copy; a function's template needs neither. `crates/swell/src/interp/frame.rs`: `Frame` (line 179) gets `annex_b: Vec<u64>`, empty and not charged until a bit is set. `crates/swell/src/interp/mod.rs`, beside `pop_frame`: `pub(crate) fn enable_annex_b(&mut self, index: usize) -> Completion<()>` on `Agent`, the one entry the global and eval stories call and the only place that sets a bit: it charges the growth of the list with `Agent::charge_bytes` (`crates/swell/src/object/mod.rs` line 621; `Frame` itself has no accounting), takes the top frame (`top_frame()`), grows `annex_b` to the bit, sets it and adds the growth to the frame's `charged`, which `pop_frame` credits as it does the frame's other charges; a refusal of the budget is the `Completion`'s error. The two later stories have no hunk in `frame.rs` or `interp/mod.rs`. `crates/swell/src/interp/dispatch.rs`: the arm of `AnnexBStore` after the arm of `ImportCall` (line 679). A test of this story makes an agent with a running frame, calls `enable_annex_b` and shows the instruction's store on a global and on a declarative variable environment. No code sets a bit yet: in script and eval code B.3.2's copy therefore never runs after this story, as today.
- Goldens: the compiler's goldens that carry a function declared in a block of non-strict code are regenerated on the base the story builds on, by the rule "the source's functions of a block, in a non-strict function, show the copy after the declaration's place": `crates/compiler/tests/sources/block-function-block.disasm`, `block-function-captured.disasm`, `block-function-case.disasm` and `block-function-loop.disasm` (those whose source is non-strict: it is compiled as a script, so the load and `AnnexBStore` appear where it declares in a block), and any other `.disasm` the compiler's test shows changed (`disassembly_matches_for_each_source` in `crates/compiler/tests/compile.rs` names each source that differs; the unit writes the new text from the disassembler and lists the files it changed in its report with the rule). Add `block-function-function-code.js` and its `.disasm` (a block function in a non-strict function body: the plain copy).
- The tests of earlier slices that this turns red, named with the change that keeps their subject: `crates/swell/tests/block_functions.rs`, `a_block_function_is_not_visible_after_the_block`: only the function-body halves change their answer (`function g() { { function f() {} } return f; } g();` now answers the function, and `typeof f` `"function"`), and the subject, "no `var` for a strict block function and none for a name that conflicts", stays in the strict half and in a new function-body case whose name is also a `let` of the body; the script-level and `switch` lines of the same test change with `story:annexb-global-code-hoisting`, and the eval lines of `a_block_function_in_eval_code_belongs_to_its_block` with `story:annexb-eval-code-hoisting`. This story rewrites the header of the file (lines 9 to 12) and the doc comment (lines 76 to 82) once, in words that hold for the three stories of B.3.2 (function code is delivered by this story, script code by `story:annexb-global-code-hoisting`, eval code by `story:annexb-eval-code-hoisting`), and takes the function-body entries of the `for` array and the `both(...)` calls of that test; the other two stories change only their own entries and append their tests after the last test of the file, and the later merge keeps both. Any other test of `crates/swell/tests/` or `crates/syntax/` that this makes red is found by running the commands of the Acceptance once, and each is named in the report with its change; none changes in kind.
- Tests (5 added; the fifth is a unit test in `crates/swell/src/interp/frame.rs` named `annex_b_store_writes_the_variable_environment_only_when_its_bit_is_set`): in `crates/swell/tests/block_functions.rs`: `a_non_strict_block_function_is_assigned_to_the_var_when_its_declaration_is_evaluated` (before the declaration the var is `undefined`, after it the function, the block's binding and the var are the same object while the block does not reassign it, and a reassignment of the block's binding after the declaration is not copied), `a_block_function_does_not_hoist_over_a_parameter_a_let_an_arguments_or_a_pattern_catch` (the four static skips, one source each) and `a_block_may_declare_a_function_twice_in_non_strict_code_and_the_last_wins` (a Block and a `switch`; strict code and a `var` of the name stay `SyntaxError`s); in the `tests` module of `crates/syntax/src/scope.rs` (beside `the_scope_sets_are_charged_per_entry`, line 589): `annex_b_candidates_are_the_block_functions_that_a_var_would_allow` (the field `annex_b` of the scope of the same sources, with the budget's charge per entry credited when the scope drops). test262 holds the rest.

Insertion points in shared files (each is named above): `crates/syntax/src/ast.rs`: after `Scope`'s last field and after `Scope`. `crates/syntax/src/early.rs`: the analysis in the walk, the output of `check`, the frame check and the module comment. `crates/syntax/src/lib.rs`: the two sites that call `check` and `analyse`. `crates/syntax/src/scope.rs`: none (the test module only). `crates/compiler/src/bytecode.rs`: `Code`'s field after `eval_scope`, the end of `Instruction` after `ImportCall`, and the `ImportMeta | ImportCall` line of `Instruction::target`. `crates/compiler/src/disasm.rs`: after the `ImportCall` arm. `crates/compiler/src/lib.rs`: `compile_script`, `compile_eval`. `crates/compiler/src/statement.rs`: line 275. `crates/compiler/src/resolve.rs`: `function_body`, `declare_lexical`. `crates/swell/src/interp/dispatch.rs`: after the `ImportCall` arm. `crates/swell/src/interp/frame.rs`: `Frame`'s field. `crates/swell/src/interp/mod.rs`: `Agent::enable_annex_b` beside `pop_frame`. `crates/swell/src/realm/`, `realm_places.txt` and `surface.txt`: none. `crates/swell/tests/main.rs`: no line (no new test file).

## Documentation text

For `for-coordinator.md`: item 4 of decision 3, "Function declarations in a block" (line 699), rewritten as what this story built (static candidates in `Scope::annex_b`, `AnnexBStore` and the frame's bits), the paragraph on duplicate declarations, and the removal of the paragraph "Non-strict code until slice 18" (line 660; the whole of B.3.2 is in the design after the three stories; the section's `omit` line is the close's).

## Requirements

No host requirement. No public name of the host interface changes. Depends on `story:annexb-if-and-labelled-functions` (the candidates include the blocks it synthesizes). It has no edge of its own to `story:annexb-for-in-initializer-and-call-targets`: the if-clause story depends on that one, so it is merged first. The two stories share `early.rs`, `scope.rs`, `bytecode.rs`, `disasm.rs`, `dispatch.rs`, `resolve.rs` and compiler `statement.rs` at different anchors (the for-in story adds `ThrowReferenceError` after `ThrowSyntaxError` and its `ForInTarget` arms; this story adds after `ImportCall`, at line 275 of compiler `statement.rs` and in `function_body`), and this story builds on the tree that holds what that one added. `story:annexb-global-code-hoisting` and `story:annexb-eval-code-hoisting` depend on this story.

Writes: `crates/syntax/src/ast.rs`, `crates/syntax/src/early.rs`, `crates/syntax/src/lib.rs`, `crates/syntax/src/scope.rs` (its test module), `crates/compiler/src/bytecode.rs`, `crates/compiler/src/disasm.rs`, `crates/compiler/src/lib.rs`, `crates/compiler/src/statement.rs`, `crates/compiler/src/resolve.rs`, `crates/compiler/tests/sources/block-function-*.disasm` (regenerated) and `block-function-function-code.js` and `.disasm` (new), `crates/swell/src/interp/dispatch.rs`, `crates/swell/src/interp/frame.rs`, `crates/swell/src/interp/mod.rs`, `crates/swell/tests/block_functions.rs`, and the tests named above. Order 3; builds after `story:annexb-if-and-labelled-functions` merged.

## Acceptance

A function declared in a block of non-strict function code is assigned to a `var` of the function when its declaration is evaluated, with the exceptions of the specification, a block may declare a function twice in non-strict code, strict code is unchanged, and the 159 cases of `docs/plan/slice-18/story-fncode.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax` (its unit tests of `scope.rs` and `early.rs` and the `sources::` tests), `cargo nextest run --locked -p swell-compiler` and `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^eval::/) | test(/^budgets::/)'` pass and `block_functions::` counts three tests more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-fncode.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-fncode.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 159 bound 159 B 34 F 125 R 0` and exits 0 (the script counts the 159 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 34 bound 34 B 34 F 125 R 125` and 125 lines `failing`.

## Out of scope

Script and eval code (`story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`: the bits of `Frame::annex_b`, the `var` bindings of global and eval code); the parser forms (`story:annexb-if-and-labelled-functions`); `docs/design/` text; Module code, which is strict and has no B.3.2.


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

Delivered on 2026-11-30 by the unit `fnhoist` (`impl/fnhoist`: `95223f46`, the correction
`7ae7bf6d` and the wave branch taken in `f9a28405`, on the base `6b4c1cbd`), read by one
adversary pass and by the coordinator.

- `crates/syntax/src/scope.rs` has one edit the story did not list: the `Scope { .. }`
  literal in `Collect::finish` gets `annex_b: Vec::new()`. `lib.rs` (`attach_annex_b`)
  fills the list after `scope::analyse`, from what `early::check` found; `early::check`
  answers a pair of errors and candidates.
- `Site::AnnexB(FunctionId)` is the one new resolver site. It is looked up from the scope
  of the function's `var` names and counted from the block. A `with` record between the
  two is a hop and no lookup by name. `Resolution::annex_b_indices` gives script and eval
  code the index of each candidate.
- A candidate named `arguments`: no candidate with the arguments object bound (test262
  `block-decl-func-skip-arguments.js`); stored into a `var` or a top-level function of
  that name; not stored in an arrow function, which has no such binding. The last is a
  named deviation from the draft's SetMutableBinding, with an omission line for
  `sec-web-compat-functiondeclarationinstantiation` at the close of the slice.
- `Frame::annex_b` is `Option<Box<AnnexBBits>>` (`AnnexBBits { words: Vec<u64> }`): 8
  bytes, `None` until `enable_annex_b` sets a first bit. `Frame` is 232 bytes (224
  before). The box and the words are charged when made and when they grow and credited
  by `pop_frame`. The pins moved: `heap/accounting.rs` 2,320,000, `module/mod.rs` 232,
  `CALLEE_RISE` of `dispatch.rs` 2,056.
- `Agent::enable_annex_b` carries `cfg_attr(not(test), expect(dead_code))` until the
  script and eval stories call it.
- The disassembly has a header line `annexb <function> "<name>"` for script and eval
  code with candidates, and `AnnexBStore <index>`.
- `script.rs`, `dynamic_code.rs`, `module/evaluate.rs` and `object/ecmascript_function.rs`
  each gain the line `annex_b: None` in a `Frame { .. }` literal.
- `crates/syntax/tests/sources/early-errors/block-function-duplicate.js` is removed
  (legal in non-strict code by B.3.2.4); `block-function-duplicate-strict.js` stays.
- Tests of the wave that record the base's answers moved at the merge: three files of
  `crates/compiler/tests/list_order/`, two cases of `crates/syntax/tests/list_order.expected`
  and two step counts of `crates/swell/tests/list_steps.rs`.
- Tests added besides the story's five: `block_function_tables.rs` (8 tests) and
  `frame::tests::enable_annex_b_charges_the_box_and_the_words_and_pop_frame_credits_them`.
- The part run of the story: 159 of 159 cases pass.
