---
format: aep.planning-md/3
id: story:annexb-if-and-labelled-functions
kind: story
status: draft
title: Function declarations as if clauses and labelled function declarations in non-strict code
summary: 'parser/statement.rs only: if clause as a block of one declaration, label node dropped; order 1; 1 case (failing); removes two refusals'
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: crates/swell/tests/block_functions.rs
- confidence: cited
  path: crates/swell/tests/dynamic_function.rs
- confidence: inferred
  path: crates/swell/tests/eval.rs
- confidence: cited
  path: crates/swell/tests/interrupt.rs
- confidence: inferred
  path: crates/syntax/src/error.rs
- confidence: inferred
  path: crates/syntax/src/lexer.rs
- confidence: inferred
  path: crates/syntax/src/parser/mod.rs
- confidence: cited
  path: crates/syntax/src/parser/statement.rs
- confidence: inferred
  path: crates/syntax/tests/modules.rs
- confidence: cited
  path: crates/syntax/tests/sources.rs
- confidence: cited
  path: crates/syntax/tests/sources/refused/function-declaration-in-if-clause.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid/if-clause-function-declaration.js
- confidence: inferred
  path: crates/test262/tests/run.rs
revision: 3
---
## Context

Two Annex B forms of the statement grammar, both in non-strict code only, both refused today with "... is not supported before slice 18" (`crates/syntax/src/parser/statement.rs`, in the `Keyword::Function` arm of `Parser::statement`):

- B.3.3, `#sec-functiondeclarations-in-ifstatement-statement-clauses`: `if (x) function f() {}` and `else function f() {}` are accepted as if the declaration stood in a block of its own: "The following augmentations ... as if the FunctionDeclaration were in a Block". The refusal is `Place::IfClause if !self.strict` (line 210 on `ce8b09cb`). In strict code, and for a generator or async declaration, the SyntaxError stays.
- B.3.1, `#sec-labelled-function-declarations`: `L: function f() {}` where a LabelledItem is a FunctionDeclaration (the grammar of `LabelledItem : FunctionDeclaration`, early error only in strict code and where IsLabelledFunction is true for the statement of a loop or an `if` clause). The refusal is `Place::Labelled if !self.strict` (line 216). `Place::LabelledInStatement` keeps its SyntaxError in every mode (`while (0) L: function f() {}`).

The list of this story, `docs/plan/slice-18/story-iffn.cases.txt`, is the key `iffn` of `docs/plan/slice-18/scan.tsv`: 1 case, failing: `test/annexB/language/statements/labeled/function-declaration.js` (`label: function g() {}` and `label1: label2: function f() {}` at the top of a script). Every other case that has an if-clause function or a labelled function in non-strict code sits in `fncode`, `global` or `eval` of this slice and needs the story's parser change first (the three stories depend on this one: see Requirements).

What this story does not do: the var binding that B.3.3 and B.3.2 add for such a function (`story:annexb-function-code-hoisting`, `story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`). After this story alone an if-clause function is a function of a block of its own, visible only inside that block, as in strict code; a labelled function is hoisted like any declaration of its level.

## Domain relations

- None new: a labelled function declaration is the declaration of its level and an if-clause function declaration is the sole statement of a block, both existing AST forms.

## Change

Failing tests first: the case above on the base through the runner part below, and the two tests named under Tests, red because the parser refuses.

- `crates/syntax/src/parser/statement.rs`, only the `Keyword::Function` arm of `Parser::statement` and the function `labelled` (line 360 on):
  - `Place::IfClause` in non-strict code (the first arm that refuses, line 210): the clause is a synthesized block, the way `block_statement` (line 402) makes one: `reserve_stmt(Stmt::Block(Vec::new()))`, `function_declaration_statement`, `append(id, List::Block, s)`, `complete_stmt`, with the span of the declaration. The scope analysis (`crates/syntax/src/scope.rs`, `push_lexical` line 78 and the scan at line 401) then sees an ordinary block with one function and gives it its scope; the unit checks that nothing else needs a hunk, and if the scope of a block is keyed by something the parser does not set, it says so in its report. Strict code keeps `fail_here("function declaration as the body of a statement")`.
  - `Place::Labelled` in non-strict code (line 216): the declaration is parsed by `function_declaration_statement` and `labelled` returns that statement and not the `Stmt::Labelled` node when the item of the label (after any further labels, as in `label1: label2: function f() {}`) is a function declaration. So the declaration is a direct child of the list or the body that holds it, which is where `block_functions` (`crates/compiler/src/statement.rs` line 650), `Scope` collection and the resolver (`crates/compiler/src/resolve.rs`, the scans at lines 854, 898 and 1251) look for it, and no other file changes. The `Stmt::Labelled` node reserved for the label is not left in the arena unreachable if the arena can be shortened by `reserve_stmt`'s inverse; if it cannot, it stays and is charged, and a test shows the charge is bounded. Strict code keeps `fail_here("labelled function declaration in strict mode code")`.
  - The two `self.refuse(..., 18)` calls are removed; `Place::IfClause` and `Place::Labelled` lose the `!self.strict` guards that distinguished the refusal from the error. The doc comment at line 195 to 199 is kept up to date.
- Known gap of the default, named for the report: a duplicate label before a function declaration (`L: L: function f() {}`) is no longer found by `Walker::label` (`crates/syntax/src/early.rs` line 1595), which walks `Stmt::Labelled` nodes, because the nodes are not there. Alternative B keeps the nodes and looks through them at the four scans above, which are in files that `story:annexb-function-code-hoisting` also writes. The report's question 2: default A (the nodes are dropped; this story's file only).
- Refusal rule: see the section "The refusal this story removes" below. Tests that name the refusal of an if-clause function and move or change with it: `crates/syntax/tests/sources.rs` lines 527 to 545 (`code_after_a_class_is_not_strict`: the `if (a) function f() {}` entry changes from the refusal to `parses`; its doc comment, lines 520 to 526, is updated), `crates/syntax/tests/sources/refused/function-declaration-in-if-clause.js` (moves to `crates/syntax/tests/sources/valid/if-clause-function-declaration.js` with a first line of the form the others of `valid/` have), `crates/swell/tests/dynamic_function.rs` lines 821 and 1248 (`AF("if (a) function f() {}")` and `AGF(...)` count a refusal: they use a construct of the dynamic function that is still refused, if one is, else they assert the function is made and `refusals()` is unchanged), and `crates/swell/tests/interrupt.rs` line 253 (`REFUSED`, the source of `assert_refused`, an if-clause function: it moves to a construct that is still refused, and the position the test asserts, `1:8`, changes with it).
- Tests (2 added): `crates/syntax/tests/sources.rs` `an_if_clause_function_is_a_block_of_one_declaration_and_a_labelled_one_is_the_declaration` (the AST of `if (a) function f() {} else function g() {}` has two blocks of one declaration each; `L: M: function f() {}` has a `FunctionDeclaration` in the list and no `Labelled`; strict code, `while (0) L: function f() {}` and `if (a) function* g() {}` are still `SyntaxError`s with their messages) and `crates/swell/tests/block_functions.rs` `a_labelled_function_declaration_is_hoisted_to_the_top_of_its_level` (`function t() { return f(); L: function f() { return 1; } }` answers 1, and the same in a block and at script level). The two moved files and the changed lines are not tests added.

Insertion points in shared files. `crates/syntax/src/parser/statement.rs`: the two arms and `labelled` only; nothing in `crates/syntax/src/parser/mod.rs` or `error.rs` except by the refusal rule. `crates/compiler/src/*`: none. `crates/swell/tests/main.rs`: no line (no new test file).

## The refusal this story removes, and what is left when the last one goes

Four constructs are refused today with a message that ends in " is not supported before slice 18" (`crates/syntax/src/lexer.rs` line 324, `crates/syntax/src/parser/statement.rs` lines 211, 217 and 913): the HTML-like comment (`story:annexb-html-like-comments`), the initializer of a for-in head (`story:annexb-for-in-initializer-and-call-targets`), the function declaration as an if clause and the labelled function declaration (this story). Each story removes its own and the fixture that pins it. The stories are built at the same time, so none can know which one removes the last; the rule is the same for each, applied to the tree the story merges into:

- Before the change, `grep -n "refuse\(_at\)\?(\|refused(" crates/syntax/src` names the call sites that are left. A fixture or a test that pinned the removed refusal moves to a construct that is still refused, if there is one; if the story removes the last call site, it removes `Parser::refuse`, `Parser::refuse_at` and `Lexer::refused` too (dead code fails the gate with `-D warnings`), keeps `SyntaxError::refused` as a `pub` constructor with a unit test, and keeps `MessageKind::Refusal`, `Agent::count_refusal` and the runner's "refused" outcome unchanged: the precedent is `crates/regexp/src/lib.rs` line 31 ("Nothing is refused") with `crates/swell/tests/regexp_refusals.rs` ("None is left, and `refusals()` stays 0").
- The tests that can no longer make a refusal from a script (`crates/syntax/tests/sources.rs`: `refused_sources_name_their_slice`, which fails on an empty directory `crates/syntax/tests/sources/refused/`, and the test at line 734; `crates/syntax/tests/modules.rs` line 552; `crates/swell/tests/eval.rs` `host_164_refusals_counts_every_refusal_caught_or_not`; `crates/test262/tests/run.rs` `a_refusal_inside_eval_script_fails_the_run` with `crates/test262/tests/fixtures/refused/`) are rewritten by the story that removes the last call site: the directory `refused/` is removed and the two tests that read it stop reading it, `message_kind` is tested on literal messages, HOST-164's test keeps what a script can still show (`refusals()` stays 0 across a grammar error and the nesting limit) and the arm "one more per refusal" is shown by a unit test inside `crates/swell/src/host/agent.rs` that calls `count_refusal` with a literal message, and the runner's refusal fixtures are removed with their test. Open question 1 of the decomposition report names the alternatives; the default above stands until it is answered.

## Documentation text

For `for-coordinator.md`: decision 3 of `docs/design/engine.md` (lines 645 to 710): a paragraph "If-clause and labelled function declarations are parsed as a block of one declaration and as the declaration" with the known gap above.

## Requirements

No host requirement; no public name of the host interface changes. HOST-164 keeps its number and its text; its test changes only by the rule above. This story is a prerequisite of `story:annexb-function-code-hoisting` (the candidate analysis sees an if-clause function as a block function), which depends on it.

Writes: `crates/syntax/src/parser/statement.rs`, `crates/syntax/src/parser/mod.rs` and `crates/syntax/src/error.rs` and `crates/syntax/src/lexer.rs` only by the refusal rule, `crates/syntax/tests/sources.rs`, `crates/syntax/tests/sources/refused/function-declaration-in-if-clause.js` (removed), `crates/syntax/tests/sources/valid/if-clause-function-declaration.js` (new), `crates/syntax/tests/modules.rs`, `crates/swell/tests/dynamic_function.rs`, `crates/swell/tests/interrupt.rs`, `crates/swell/tests/block_functions.rs`, `crates/swell/tests/eval.rs` and `crates/test262/tests/run.rs` with `crates/test262/tests/fixtures/refused/` only by the refusal rule. Order 1; builds at the same time as every other story of order 1.

## Acceptance

`if (x) function f() {}`, `else function f() {}` and `L: function f() {}` parse and run in non-strict code, stay `SyntaxError`s in strict code and for a generator, an async function or a labelled function that is the statement of a loop or an `if`, and the 1 case of `docs/plan/slice-18/story-iffn.cases.txt` passes in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax -E 'test(/^sources::/) | test(/^modules::/)'` and `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^dynamic_function::/) | test(/^interrupt::/) | test(/^eval::/)'` pass; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-iffn.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-iffn.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 1 bound 1 B 0 F 1 R 0` and exits 0.

## Out of scope

The var binding of B.3.2 and B.3.3 (`story:annexb-function-code-hoisting`, `story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`); the other three refusals; `docs/design/` text (written to `for-coordinator.md`).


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
