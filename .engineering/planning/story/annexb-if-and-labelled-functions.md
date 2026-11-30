---
format: aep.planning-md/3
id: story:annexb-if-and-labelled-functions
kind: story
status: active
title: Function declarations as if clauses and labelled function declarations in non-strict code
summary: 'parser/statement.rs and parser/mod.rs: if clause as a block of one declaration, label node dropped with a duplicate-label check; order 2, after the comments and for-in stories; 1 case (failing); removes two refusals, Parser::refuse and the refusal fixtures'
relations:
- decomposes: epic:slice-18-annex-b
- depends_on: story:annexb-html-like-comments
- depends_on: story:annexb-for-in-initializer-and-call-targets
scope:
- confidence: inferred
  path: crates/swell/src/host/agent.rs
- confidence: cited
  path: crates/swell/tests/block_functions.rs
- confidence: cited
  path: crates/swell/tests/dynamic_function.rs
- confidence: inferred
  path: crates/swell/tests/eval.rs
- confidence: cited
  path: crates/swell/tests/frontend_ledger.rs
- confidence: cited
  path: crates/swell/tests/interrupt.rs
- confidence: inferred
  path: crates/syntax/src/parser/mod.rs
- confidence: cited
  path: crates/syntax/src/parser/statement.rs
- confidence: inferred
  path: crates/syntax/tests/modules.rs
- confidence: cited
  path: crates/syntax/tests/sources.rs
- confidence: cited
  path: crates/syntax/tests/sources/refused
- confidence: inferred
  path: crates/syntax/tests/sources/valid/if-clause-function-declaration.js
- confidence: cited
  path: crates/test262/tests/fixtures/refused
- confidence: inferred
  path: crates/test262/tests/run.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:15Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:15Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
---
## Context

Two Annex B forms of the statement grammar, both in non-strict code only, both refused today with "... is not supported before slice 18" (`crates/syntax/src/parser/statement.rs`, in the `Keyword::Function` arm of `Parser::statement`):

- B.3.3, `#sec-functiondeclarations-in-ifstatement-statement-clauses`: `if (x) function f() {}` and `else function f() {}` are accepted as if the declaration stood in a block of its own: "The following augmentations ... as if the FunctionDeclaration were in a Block". The refusal is `Place::IfClause if !self.strict` (line 210 on `ce8b09cb`). In strict code, and for a generator or async declaration, the SyntaxError stays.
- B.3.1, `#sec-labelled-function-declarations`: `L: function f() {}` where a LabelledItem is a FunctionDeclaration (the grammar of `LabelledItem : FunctionDeclaration`, early error only in strict code and where IsLabelledFunction is true for the statement of a loop or an `if` clause). The refusal is `Place::Labelled if !self.strict` (line 216). `Place::LabelledInStatement` keeps its SyntaxError in every mode (`while (0) L: function f() {}`).

The list of this story, `docs/plan/slice-18/story-iffn.cases.txt`, is the key `iffn` of `docs/plan/slice-18/scan.tsv`: 1 case, failing: `test/annexB/language/statements/labeled/function-declaration.js` (`label: function g() {}` and `label1: label2: function f() {}` at the top of a script). Every other case that has an if-clause function or a labelled function in non-strict code sits in `fncode`, `global` or `eval` of this slice and needs the story's parser change first (`story:annexb-function-code-hoisting` depends on this story, and the global and eval stories on that one).

This story is the last of the three that remove a refusal: it depends on `story:annexb-html-like-comments` and `story:annexb-for-in-initializer-and-call-targets`, and it owns what is left of the refusal machinery when its own two refusals go (the section below).

What this story does not do: the var binding that B.3.3 and B.3.2 add for such a function (`story:annexb-function-code-hoisting`, `story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`). After this story alone an if-clause function is a function of a block of its own, visible only inside that block, as in strict code; a labelled function is hoisted like any declaration of its level.

## Domain relations

- None new: a labelled function declaration is the declaration of its level and an if-clause function declaration is the sole statement of a block, both existing AST forms.

## Change

Failing tests first: the case above on the base through the runner part below, and the three tests named under Tests, red because the parser refuses or does not look for a duplicate.

- `crates/syntax/src/parser/statement.rs`, only the `Keyword::Function` arm of `Parser::statement` and the function `labelled` (line 360 on):
  - `Place::IfClause` in non-strict code (the first arm that refuses, line 210): the clause is a synthesized block, the way `block_statement` (line 402) makes one: `reserve_stmt(Stmt::Block(Vec::new()))`, `function_declaration_statement`, `append(id, List::Block, s)`, `complete_stmt`, with the span of the declaration. The scope analysis (`crates/syntax/src/scope.rs`, `push_lexical` line 78 and the scan at line 401) then sees an ordinary block with one function and gives it its scope; the unit checks that nothing else needs a hunk, and if the scope of a block is keyed by something the parser does not set, it says so in its report. Strict code keeps `fail_here("function declaration as the body of a statement")`.
  - `Place::Labelled` in non-strict code (line 216): the declaration is parsed by `function_declaration_statement` and `labelled` returns that statement and not the `Stmt::Labelled` node when the item of the label (after any further labels, as in `label1: label2: function f() {}`) is a function declaration. So the declaration is a direct child of the list or the body that holds it, which is where `block_functions` (`crates/compiler/src/statement.rs` line 650), `Scope` collection and the resolver (`crates/compiler/src/resolve.rs`, the scans at lines 854, 898 and 1251) look for it, and no other file changes (`crates/compiler/src/statement.rs` line 223 builds label sets from `Stmt::Labelled` nodes only, so no `break` or `continue` can name a label whose item is a function). The `Stmt::Labelled` node reserved for the label is not left in the arena unreachable if the arena can be shortened by `reserve_stmt`'s inverse; if it cannot, it stays and is charged, and a test shows the charge is bounded. Strict code keeps `fail_here("labelled function declaration in strict mode code")`.
  - The duplicate label, in this file: the dropped node is the one `Walker::label` (`crates/syntax/src/early.rs` line 1595) walks, so the parser itself keeps a stack of the labels that enclose the statement being parsed (a list of names on `Parser`, pushed by `labelled` around the parse of its item, charged by entry with the parser's other lists, emptied at the start of a function body, a class static block and a module, and restored at their end), and where `labelled` drops the node for a function declaration it refuses a label that is already on the stack with the error `duplicate label <name>` that `Walker::label` gives. The stack lives in `crates/syntax/src/parser/mod.rs` (one field and the save and restore where the parser enters a function body: the unit names the place).
  - The two `self.refuse(..., 18)` calls are removed; `Place::IfClause` and `Place::Labelled` lose the `!self.strict` guards that distinguished the refusal from the error. The doc comment at line 195 to 199 is kept up to date.
- Known gap, two early checks that the drop loses and this story does not take: the `yield` label in a generator body and the `await` label in an async body (`Walker::label` answers them for the `Stmt::Labelled` nodes that the drop removes; `yield: function f() {}` in a generator and `await: function f() {}` in an async function are accepted after this story, where they were refused). They go to `for-coordinator.md` as a backlog draft. A duplicate label, the third of the checks, is taken by this story as above.
- Refusal rule: the section "The refusal this story removes, and what is left when the last one goes" below. Tests that name the refusal of an if-clause function and move or change with it: `crates/syntax/tests/sources.rs` lines 527 to 545 (`code_after_a_class_is_not_strict`: the `if (a) function f() {}` entry changes from the refusal to `parses`; its doc comment, lines 520 to 526, is updated) and `crates/syntax/tests/sources/refused/function-declaration-in-if-clause.js` (moves to `crates/syntax/tests/sources/valid/if-clause-function-declaration.js` with a first line of the form the others of `valid/` have). The tests that pin a refusal and are rewritten here are in the section below.
- Tests (3 added): `crates/syntax/tests/sources.rs` `an_if_clause_function_is_a_block_of_one_declaration_and_a_labelled_one_is_the_declaration` (the AST of `if (a) function f() {} else function g() {}` has two blocks of one declaration each; `L: M: function f() {}` has a `FunctionDeclaration` in the list and no `Labelled`; strict code, `while (0) L: function f() {}` and `if (a) function* g() {}` are still `SyntaxError`s with their messages), `crates/syntax/tests/sources.rs` `a_duplicate_label_before_a_function_declaration_is_a_syntax_error` (`L: L: function f(){}` and `L: { L: function f(){} }` are each a `SyntaxError` with `duplicate label L`, and `L: function f(){} L: function g(){}` as siblings parses) and `crates/swell/tests/block_functions.rs` `a_labelled_function_declaration_is_hoisted_to_the_top_of_its_level` (`function t() { return f(); L: function f() { return 1; } }` answers 1, and the same in a block and at script level). The moved file and the changed lines are not tests added.

Insertion points in shared files. `crates/syntax/src/parser/statement.rs`: the two arms and `labelled` only. `crates/syntax/src/parser/mod.rs`: the label stack, the removal of `Parser::refuse` and the neighbourhood named in the refusal section (nothing of `HOLDS` or `hold`). `crates/syntax/src/error.rs`: none (`SyntaxError::refused` stays, see below). `crates/syntax/src/lexer.rs`: none (the comments story removed `Lexer::refused`). `crates/compiler/src/*`: none. `crates/swell/tests/block_functions.rs`: one test appended after the last test of the file. `crates/swell/tests/main.rs`: no line (no new test file).

## The refusal this story removes, and what is left when the last one goes

When this story starts, the comments story and the for-in story have merged: `Lexer::refused` and `Parser::refuse_at` are gone and the only call sites of `Parser::refuse` are the two this story removes (`grep -n "refuse(" crates/syntax/src` names them). This story removes `Parser::refuse` (`crates/syntax/src/parser/mod.rs`), the directory `crates/syntax/tests/sources/refused/` and every test that pins a refusal, and keeps what a script can still show:

- `SyntaxError::refused` (`crates/syntax/src/error.rs`) stays as a `pub` constructor with a unit test, `MessageKind::Refusal`, `Agent::count_refusal` and the runner's "refused" outcome unchanged: the precedent is `crates/regexp/src/lib.rs` line 31 ("Nothing is refused") with `crates/swell/tests/regexp_refusals.rs` ("None is left, and `refusals()` stays 0"). `hold` of `crates/syntax/src/parser/mod.rs` (the holds of later slices, with `HOLDS` and its `#[expect(dead_code)]`) calls `SyntaxError::refused` today and slice 15 edits `hold` and `HOLDS`; this story does not touch them, and the merge of the two slices reconciles what `SyntaxError::refused` is called from.
- The tests of `crates/syntax/tests/sources.rs`: `refused_sources_name_their_slice` (line 215) and `message_kind_tells_refusals_from_early_errors` (line 734) stop reading the directory: the first goes with the directory, the second tests `message_kind` on literal messages (a refusal of slice n, an early error). `crates/syntax/tests/modules.rs` line 552 is rewritten to what a Script now answers. `crates/swell/tests/eval.rs` `host_164_refusals_counts_every_refusal_caught_or_not` keeps what a script can still show (`refusals()` reads 0 on a new agent and stays 0 across a grammar error and the nesting limit, through `parse_script`, `eval` and `Function`), and its arm "one more per refusal" is shown by a unit test inside `crates/swell/src/host/agent.rs` that calls `count_refusal` with a literal message. `crates/swell/tests/interrupt.rs` line 253 (`REFUSED`, the source of `assert_refused`): no script is refused any more, so `assert_refused`, with the position `1:8` and the message kind it asserts, goes, and the interrupt tests that called it keep their assertions of no move of `refusals()`, while an assertion of a move by 1 becomes no move, with the same source, which now parses. `crates/swell/tests/dynamic_function.rs` lines 821 and 1248 (`AF("if (a) function f() {}")`, `AGF(...)`): they assert the function is made and `refusals()` is unchanged. `crates/swell/tests/frontend_ledger.rs`: the sources of its two tests are ordinary sources with no refusal; the tests keep the assertions on `refusals()` and their doc comments stop saying "refused". `crates/test262/tests/run.rs` `a_refusal_inside_eval_script_fails_the_run`, with `crates/test262/tests/fixtures/refused/` (its `refused.js`, `refusal-fails-the-run.js` and the count line `test262 language/eval-script 5 0 0 5 3 2 0`): the fixture and the test of the refusal are removed with the runner's refusal fixtures, and the nesting fixture and its test stay with their counts corrected.

## Documentation text

For `for-coordinator.md`: decision 3 of `docs/design/engine.md` (lines 645 to 710): a paragraph "If-clause and labelled function declarations are parsed as a block of one declaration and as the declaration", with the two checks of the known gap above.

## Requirements

No host requirement; no public name of the host interface changes. HOST-164 keeps its number and its text; its test changes as the section above says. This story is a prerequisite of `story:annexb-function-code-hoisting` (the candidate analysis sees an if-clause function as a block function), which depends on it.

Writes: `crates/syntax/src/parser/statement.rs`, `crates/syntax/src/parser/mod.rs` (the label stack and `Parser::refuse`), `crates/syntax/tests/sources.rs`, `crates/syntax/tests/sources/refused/` (the directory, removed), `crates/syntax/tests/sources/valid/if-clause-function-declaration.js` (new), `crates/syntax/tests/modules.rs`, `crates/swell/src/host/agent.rs` (one unit test), `crates/swell/tests/dynamic_function.rs`, `crates/swell/tests/interrupt.rs`, `crates/swell/tests/frontend_ledger.rs`, `crates/swell/tests/block_functions.rs`, `crates/swell/tests/eval.rs`, `crates/test262/tests/run.rs` and `crates/test262/tests/fixtures/refused/` (removed). Order 2: it builds after `story:annexb-html-like-comments` and `story:annexb-for-in-initializer-and-call-targets` have merged, and `story:annexb-function-code-hoisting` builds after it.

## Acceptance

`if (x) function f() {}`, `else function f() {}` and `L: function f() {}` parse and run in non-strict code, stay `SyntaxError`s in strict code and for a generator, an async function or a labelled function that is the statement of a loop or an `if`, a duplicate label before a function declaration is a `SyntaxError`, no refusal helper is left but `SyntaxError::refused`, and the 1 case of `docs/plan/slice-18/story-iffn.cases.txt` passes in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax`, `cargo nextest run --locked -p swell-test262` and `cargo nextest run --locked -p swell --test main -E 'test(/^block_functions::/) | test(/^dynamic_function::/) | test(/^interrupt::/) | test(/^eval::/) | test(/^frontend_ledger::/)'` plus `cargo nextest run --locked -p swell --lib -E 'test(/count_refusal/)'` pass; `git grep -nE "fn (refuse|refuse_at|refused)\b" crates/syntax/src` prints one line, the `pub fn refused` of `SyntaxError` in `crates/syntax/src/error.rs`; `git grep -n "Lexer::refused\|refuse_at\|\.refuse(" crates` prints nothing; and `ls crates/syntax/tests/sources/refused` and `ls crates/test262/tests/fixtures/refused` each answer "No such file or directory". Then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-iffn.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-iffn.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 1 bound 1 B 0 F 1 R 0` and exits 0 (the script counts the one case of the list only, not those of the guard list, which holds the labelled-function cases of the statement directories). Pre-state: with a copy of the base run as the third argument the same command prints `passed 0 bound 0 B 0 F 1 R 1` and one line `failing`.

## Out of scope

The var binding of B.3.2 and B.3.3 (`story:annexb-function-code-hoisting`, `story:annexb-global-code-hoisting`, `story:annexb-eval-code-hoisting`); the other two refusals; the `yield` and `await` label checks of the known gap; `docs/design/` text (written to `for-coordinator.md`).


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

Delivered on 2026-11-30 by the unit `iflabel` (`impl/iflabel`, two commits `65201fc3` and
`ed86a7b4` on the base `3efb58d3`), read by one adversary pass and by the coordinator.

- The clause of an `if` that is a plain function declaration, in non-strict code, is a
  `Stmt::Block` holding that one `Stmt::FunctionDeclaration`. A labelled function
  declaration is the declaration itself: `Parser::label_drop` in `parser/statement.rs`
  drops the `Stmt::Labelled` nodes of the chain.
- The label stack is `Parser::labels: Vec<(u32, usize)>`. It is not saved and restored
  at a function body, a static block and a module, as the story writes: a label counts
  as enclosing only when the length of `outer_yields` recorded with it equals the
  current one. Nothing of `function.rs` or `class.rs` changes.
- The node of a dropped label stays in the arena as a `Stmt::Empty` that no list
  reaches, its name credited: one node per dropped label, charged like any node.
- The duplicate-label check is the parser's for a dropped label. The checks of a label
  `yield` in a generator body and `await` in an async function body before a function
  declaration are not taken:
  `story:a-yield-or-await-label-before-a-function-declaration-is-an-early-error`.
- `crates/syntax/src/error.rs` is untouched: `SyntaxError::refused` stays `pub(crate)`
  and `hold` still calls it, where the story asks for a `pub` constructor with a unit
  test. On this base the `using` and `await using` declarations are still held.
- `crates/test262/tests/fixtures/refused/` is gone; its nesting and early-error cases
  moved to `fixtures/parse-errors/`. A new tree `fixtures/held/` (two cases with
  `await using` in an async function body) holds the runner's refused run, and
  `crates/test262/tests/parts.rs` reads it.
- The test of HOST-164 counts the refusals through `parse_script`, direct `eval`,
  `Function` and indirect `eval` on the held source.
- The task file names two tests of `crates/test262/tests/run.rs` by name; their names
  keep "refusal" and their doc comments say what they hold now.
- Tests: `swell-syntax` 187 to 194; the engine's `main` 2300 to 2303; `swell-test262`
  101 to 99; one library test of `count_refusal`.
- The part run of the story, on `65201fc3`: `test262-slice 18 1 1 0 0 1 1 0 0`,
  `passed 1 bound 1 B 0 F 1 R 0`. It was not run again on `ed86a7b4`.
