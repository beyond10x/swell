---
format: aep.planning-md/3
id: story:annexb-global-code-hoisting
kind: story
status: active
title: 'B.3.2 block functions in script code: the var binding and its bit'
summary: script.rs global_declaration_instantiation only; order 4; 153 cases (123 failing, 30 passing)
relations:
- decomposes: epic:slice-18-annex-b
- depends_on: story:annexb-function-code-hoisting
scope:
- confidence: cited
  path: crates/swell/src/script.rs
- confidence: cited
  path: crates/swell/tests/block_functions.rs
- confidence: cited
  path: crates/swell/tests/lexical_declarations.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:12Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:13Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

B.3.2.2, `#sec-web-compat-globaldeclarationinstantiation`: the step GlobalDeclarationInstantiation gets in non-strict script code for each function declared in a Block, a `case` or `default` clause or a `try` block (the if-clause blocks of `story:annexb-if-and-labelled-functions` included). For each such declaration `f` named F whose static test passes (replacing it by `var F;` is no early error in the script; the analysis is `Scope::annex_b` of `story:annexb-function-code-hoisting`), when the global environment's [[DeclarativeRecord]] has no lexical declaration F (`HasLexicalDeclaration`, an earlier script's `let`, `const` or class) and CanDeclareGlobalVar(F) answers true, then, if no top-level function or `var` of the script and no earlier candidate is named F (the spec's declaredFunctionOrVarNames), `CreateGlobalVarBinding(F, false)` makes a property of the global object, not configurable, `undefined`; and whatever its outcome the declaration, when evaluated, copies the block binding's value to the global binding with `SetMutableBinding(F, value, false)` only if the two checks passed. A declaration whose checks fail keeps its block binding and nothing else, and throws nothing.

After `story:annexb-function-code-hoisting` the compiler already emits, at each candidate's place, the load of the block binding and `AnnexBStore { index }`, whose store takes place only when bit `index` of the frame is set (`Agent::enable_annex_b`, `crates/swell/src/interp/mod.rs`, which sets the bit of the top frame and charges it); `Code::annex_b` lists the candidates in source order. This story is the run-time half for scripts: it makes the bindings and sets the bits.

The list of this story, `docs/plan/slice-18/story-global.cases.txt`, is the key `global` of `docs/plan/slice-18/scan.tsv`: 153 cases, 123 failing and 30 passing, all `test/annexB/language/global-code/` (19 each of `block-decl-global-*`, `if-decl-else-decl-a-global-*`, `if-decl-else-decl-b-global-*`, `if-decl-else-stmt-global-*`, `if-decl-no-else-global-*`, `switch-case-global-*` and `switch-dflt-global-*`, 19 of `if-stmt-else-decl-global-*`, and `script-decl-lex-collision.js`: `if (true) { function test262Fn() {} }` then a second script `var x; let test262Fn;` throws a `SyntaxError` and binds nothing). The passing 30 are the families whose answer is "no hoisting" (an early-error conflict, `skip-early-err-*`) and must go on passing. Most cases run their checks in a second script through `$262.evalScript`, which the runner supports.

## Domain relations

- None new: the binding is a property of the global object made by the existing CreateGlobalVarBinding.

## Change

Failing tests first: the runner part below on the base, and the tests named under Tests, red on the base.

- `crates/swell/src/script.rs`, `global_declaration_instantiation` (line 787), a new block after step 10 (the loop of CanDeclareGlobalVar, line 849 on `ce8b09cb`) and before step 15 (the lexical bindings): for each entry `i` of `code.annex_b`, in source order, one step per entry (`self.step()?`): `has_lexical_declaration(realm, F)?` false and `can_declare_global_var(realm, F)?` true, then `create_global_var_binding(realm, F, false)?` unless F is a name of `code.function_declarations`, of `code.var_names` or of an earlier entry that created it (a set of the names, charged by entry as the other sets of names of the file are, and credited when the function returns), then `self.enable_annex_b(i)?`, the `Agent` method of `story:annexb-function-code-hoisting` that charges the growth and sets bit `i` of the top frame, which is the frame `run_frame` made for the script (the function is called inside it, `script.rs` line 777). This story adds no accessor and no hunk in `frame.rs` or `interp/mod.rs`. Both checks use the state before step 15 creates this script's lexical names; the static half already excluded a conflict with the script's own `let`, `const` and class. Steps 3, 4, 8 and 10 and step 15 onwards do not change; a refusal in this block (a `TypeError` of a Proxy global, a memory budget) ends the instantiation as the other steps do.
- `crates/swell/src/env/global.rs`: no hunk expected (`has_lexical_declaration` line 134, `can_declare_global_var` line 313 and `create_global_var_binding` line 342 exist). The `SetMutableBinding` of the copy is `AnnexBStore`'s (`story:annexb-function-code-hoisting`), so no file of that story changes here.
- The tests of earlier slices that this turns red, with the change that keeps their subject: `crates/swell/tests/block_functions.rs`, `a_block_function_is_not_visible_after_the_block`: the script-level and `switch` lines (`{ function f() {} } f;`, `f();`, `switch (0) { case 0: function f() {} } f;`, `typeof f`, `"f" in this`, the `var f = "outer"` and `function f() { return "outer"; }` lines) answer the hoisted function in the non-strict half; the subject, that a block function is a lexical binding of its block, stays in the strict half and in new lines that read the binding inside the block after a reassignment of the hoisted one (the block binding does not follow the global). This story changes the entries only: the header and the doc comment of the file are rewritten once by `story:annexb-function-code-hoisting`, in words that hold for all three stories of B.3.2. `crates/swell/tests/lexical_declarations.rs`, `a_later_script_sees_and_conflicts_with_lexical_bindings` (line 226) and `script_lexical_bindings_are_no_properties_of_the_global_object` (line 206), only if a source of theirs declares a function in a block of non-strict code: found by running the module once; each is named in the report with its change.
- Tests (2 added, in `crates/swell/tests/block_functions.rs`, appended after the last test of the file on the story's base; the eval story appends its own after the last test of its base, and the later merge keeps both blocks): `many_global_block_functions_are_charged_a_step_each` (a script of `limit / 2` blocks that each declare a function ends with the step budget's termination, not a fault, and a script just under it runs) and `a_block_function_on_a_global_object_that_cannot_take_a_var_is_not_hoisted` (`Object.preventExtensions(globalThis)` in a first script, then a second script with a block function: no property F, no throw, the block binding works inside the block). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/script.rs`: one block in `global_declaration_instantiation`; no other function of the file (the `HostObject` literal at line 109 is the one hunk of `story:annexb-html-dda`, far from this one). `crates/swell/src/interp/`, `crates/compiler/`, `crates/syntax/`: none (the function story's). `BuiltinId`, `run_builtin` and the shared lists of the library: none. `crates/swell/tests/main.rs`: no line. `conformance/host/surface.txt`, `realm_places.txt`: none.

## Documentation text

For `for-coordinator.md`: the paragraph "Block functions in script code" for decision 3 of `docs/design/engine.md` (what the step reads and sets, and that `Code::annex_b` and the frame's bits are the interface to the eval case).

## Requirements

No host requirement. No public name of the host interface changes. Depends on `story:annexb-function-code-hoisting` (the candidate list, `AnnexBStore`, `Agent::enable_annex_b`).

Writes: `crates/swell/src/script.rs`, `crates/swell/tests/block_functions.rs` (entries and appended tests only), `crates/swell/tests/lexical_declarations.rs` (only the lines named); nothing else. Order 4; builds at the same time as `story:annexb-eval-code-hoisting`, after `story:annexb-function-code-hoisting` merged.

## Acceptance

In non-strict script code a function declared in a block is assigned to a `var` of the global object when its declaration is evaluated, unless a lexical declaration, a conflicting early error or a global object that takes no `var` forbids it, and the 153 cases of `docs/plan/slice-18/story-global.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^lexical_declarations::/) | test(/^budgets::/)'` passes and `block_functions::` counts two tests more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-global.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-global.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 153 bound 153 B 30 F 123 R 0` and exits 0 (the script counts the 153 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 30 bound 30 B 30 F 123 R 123` and 123 lines `failing`.

## Out of scope

Function code (`story:annexb-function-code-hoisting`), eval code (`story:annexb-eval-code-hoisting`); `docs/design/` text; a change to GlobalDeclarationInstantiation steps 3 to 18 other than the block named.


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

Delivered on 2026-11-30 by the unit `glhoist` (`impl/glhoist`: `c41eca00`, the correction
`c4352c53` and the wave branch taken in `e6388d08`, on the base `95223f46`), read by one
adversary pass and by the coordinator.

- The block of B.3.2.2 is a function of its own, `Agent::global_block_functions`, called
  after step 10 and before step 15 of `global_declaration_instantiation` when
  `Code::annex_b` is not empty.
- declaredFunctionOrVarNames is a `KeyedMap<Key, ()>` with a charge, seeded from the
  script's function declarations and `var` names with a step for each name, so that a
  lookup scans no list. Its table grows by 128 buckets of 13 bytes at the 113th name; a
  test names that constant.
- `Agent::enable_annex_b`: the `expect(dead_code)` attribute is removed.
- Two older tests of `block_functions.rs` changed expectations: the script-level answers
  of `a_block_function_is_not_visible_after_the_block` are the hoisted function's, and
  `typeof f` after an if-clause function in a script is `"function"` (the story did not
  name the second).
- `block_function_tables::script_eval_and_function_constructor_code_answer_as_before`:
  three script entries read `"function"`. One read `"number"` before: the script
  redefines the value of the property the instantiation made, and the store at the
  declaration takes.
- The story's termination test at 100,000 names is written with 10,000 blocks (2,500
  with a collection at every safe point): the parse of 100,000 ends on the memory budget
  of the test.
- The steps of a script without a block function are pinned as numbers (22, 25, 28).
- Tests: 20 in `crates/swell/tests/block_functions_global.rs` (the adversary's 19,
  adopted in the correction, and the step-budget case) and two in `block_functions.rs`.
- The part run of the story: 153 of 153 cases pass; `check.sh` prints `B 80 F 73` where
  the story has `B 30 F 123`, since the base run already passed 50 more cases of the
  list.
