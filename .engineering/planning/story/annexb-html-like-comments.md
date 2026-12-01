---
format: aep.planning-md/3
id: story:annexb-html-like-comments
kind: story
status: active
title: HTML-like comments are trivia of the Script goal
summary: lexer.rs skip_trivia, createdynfn assembly if needed; order 1; 16 cases (14 failing, 2 passing); removes the HTML-comment refusal and Lexer::refused
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: inferred
  path: crates/swell/src/builtins/function.rs
- confidence: cited
  path: crates/swell/tests/dynamic_function.rs
- confidence: cited
  path: crates/swell/tests/eval.rs
- confidence: cited
  path: crates/swell/tests/frontend_ledger.rs
- confidence: cited
  path: crates/syntax/src/lexer.rs
- confidence: cited
  path: crates/syntax/tests/modules.rs
- confidence: cited
  path: crates/syntax/tests/sources.rs
- confidence: cited
  path: crates/syntax/tests/sources/refused/html-close-comment.js
- confidence: cited
  path: crates/syntax/tests/sources/refused/html-open-comment.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid/html-close-comment.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid/html-open-comment.js
- confidence: cited
  path: crates/test262/tests/fixtures/refused
- confidence: cited
  path: crates/test262/tests/run.rs
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:14Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:14Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
---
## Context

B.1.1 (`#sec-html-like-comments`) gives the Script goal two more comments: `<!--` anywhere, and `-->` where only white space or comments stand before it on its line (at the start of the input, after a line terminator, or after a multi-line comment that holds a line terminator), each to the end of the line. The lexer refuses both with "HTML-like comment is not supported before slice 18" (`crates/syntax/src/lexer.rs` line 324, the branch `!self.module && (<!-- || -->)` of `skip_trivia`, line 289). The Module goal has neither (`Lexer::module`), which stays.

The list of this story, `docs/plan/slice-18/story-comments.cases.txt`, is the key `comments` of `docs/plan/slice-18/scan.tsv`: 16 cases, 14 failing and 2 passing. 8 are `test/annexB/language/comments/` (8 failing: the refusal at the token, and 2 whose `-->` on the first line answers "unexpected token >"), 6 are `test/annexB/built-ins/Function/createdynfn-*html*` (failing: a counted refusal through `Function(...)`: the body or the parameters of a dynamic function hold the comment), and the 2 of `test/annexB/language/expressions/template-literal/` (legacy octal escapes, passing; they stay in this story because the lexer is its file). Counts on `ce8b09cb`: `test262-slice 18 1138 1459 0 0 1138 172 966 0`.

## Domain relations

- None new: a comment is trivia, no node of the AST and no relation to any other entity.

## Change

Failing tests first (the sources of `crates/syntax/tests/sources.rs` and one test of `crates/swell/tests/dynamic_function.rs`), red on the base because the lexer refuses.

- `crates/syntax/src/lexer.rs`, `skip_trivia` (line 289): the branch at line 315 stops returning the refusal and skips to the line terminator instead, as the `//` branch above it does (`self.tick()?` per code unit): `<!--` is a SingleLineHTMLOpenComment; `-->` is a SingleLineHTMLCloseComment when `newline` is set, or at position 0, or after a MultiLineComment that held a line terminator (the existing `newline` flag already is that). The two failing first-line cases (`single-line-html-close-first-line-2.js` and `-3.js`) decide whether a `-->` after white space or a comment that holds no line terminator on the first line is a comment: the text of B.1.1, `InputElementHashbangOrRegExp` and the cases say, and the unit reads them. The Module goal keeps lexing `<!--` and `-->` as punctuators.
- `crates/swell/src/builtins/function.rs`, only if the six `createdynfn` cases still fail after the lexer change: CreateDynamicFunction assembles `function anonymous(<parameters>\n) {\n<body>\n}`, and the cases `createdynfn-no-line-terminator-html-close-comment-body.js` and `-params.js` ask that the assembled text put a line terminator where the specification puts one (steps 11 to 15 of `#sec-createdynamicfunction`), so that `-->` at the start of the body or of the parameters is a comment and `-->` after `/*` with no line terminator is not. The unit reads the assembly and changes it only if it differs from the steps.
- Tests: `crates/syntax/tests/sources/refused/html-open-comment.js` and `html-close-comment.js` are replaced by `crates/syntax/tests/sources/valid/html-open-comment.js` and `html-close-comment.js` (a `// <anchor>: <what it shows>` first line as the others of `valid/` have); the test at `crates/syntax/tests/sources.rs` line 1610 to 1621 (`a <!-- x` answering the refusal) answers a successful parse and `parse_module` of the same text still a `SyntaxError`; `crates/syntax/tests/modules.rs` line 546 to 560 (a Script answers the refusal for `a <!-- b` and `x = 1;\n--> 0`) answers success and the Module half stays; `crates/swell/tests/eval.rs` line 463 (HOST-164 counts a refusal for `<!-- x`) and `crates/test262/tests/run.rs` line 612 to 632 with `crates/test262/tests/fixtures/refused/harness/refused.js` (a harness file that holds `<!--`) are the tests of the section below (the story moves them to the if-clause function). New tests: 3, in `crates/syntax/tests/sources.rs` and one in `crates/swell/tests/dynamic_function.rs`.

Insertion points. `crates/syntax/src/lexer.rs`: only the branch named, no other hunk. `crates/swell/src/builtins/function.rs`: only the function that assembles the source of CreateDynamicFunction, if at all. This story shares `crates/syntax/tests/sources.rs`, `crates/syntax/tests/modules.rs`, `crates/swell/tests/eval.rs` and `crates/test262/tests/run.rs` with the stories that remove the other refusals; the hunks are the tests named above and nothing else of those files.

## The refusal this story removes, and what the others leave

Four constructs are refused today with a message that ends in " is not supported before slice 18" (`crates/syntax/src/lexer.rs` line 324, `crates/syntax/src/parser/statement.rs` lines 211, 217 and 913): the HTML-like comment (this story), the initializer of a for-in head (`story:annexb-for-in-initializer-and-call-targets`), the function declaration as an if clause and the labelled function declaration (`story:annexb-if-and-labelled-functions`). The three stories are ordered by edges: `story:annexb-if-and-labelled-functions` depends on this story and on the for-in story, so it is the last of the three and owns what is left of the machinery. Each helper has one call site on the base, so each story removes the helper its own change leaves dead and no other (dead code fails the gate with `-D warnings`):

- This story removes `Lexer::refused` (`crates/syntax/src/lexer.rs`, its only call site is the branch of `skip_trivia` that this story changes). It leaves `Parser::refuse`, `Parser::refuse_at`, `SyntaxError::refused`, `MessageKind::Refusal`, `Agent::count_refusal` and the runner's "refused" outcome as they are.
- A test that pinned the HTML-like comment as a refusal moves to the construct that is still refused on this story's base, the if-clause function `if (a) function f() {}`, and keeps its subject (a counted refusal, a position, a message kind): `crates/swell/tests/eval.rs` `host_164_refusals_counts_every_refusal_caught_or_not` (its source `<!-- x` becomes `if (a) function f() {}`, the position and the count it asserts follow), `crates/test262/tests/run.rs` `a_refusal_inside_eval_script_fails_the_run` with its fixture `crates/test262/tests/fixtures/refused/harness/refused.js` (the harness file holds the if-clause function; the detail line the test asserts names that message and its position), `crates/swell/tests/frontend_ledger.rs` (the two sources `<!-- x` of HOST-168 and of `eval_charges_a_step_per_code_unit_before_its_parse` become the if-clause function; the repeat count of the second keeps the String at 100,000 code units), and `crates/swell/tests/dynamic_function.rs` lines 919 and 1350 (`AF("a", "<!-- x")`, `AGF("a", "<!-- x")`).
- The two fixtures `crates/syntax/tests/sources/refused/html-open-comment.js` and `html-close-comment.js` are removed; `function-declaration-in-if-clause.js` and `for-in-var-initializer.js` stay for the other stories, so `refused_sources_name_their_slice` and the test at line 734 of `crates/syntax/tests/sources.rs` still read a non-empty directory. The Script half of `crates/syntax/tests/modules.rs` line 546 to 560 answers success, as the Change says.
- This story writes none of the rewrites of the last story: `Parser::refuse`, the directory `refused/` and its readers are `story:annexb-if-and-labelled-functions`'s.


## Requirements

No new host requirement. HOST-164 (a count of refusals) keeps its number and its text; its test changes as the section above says. No public name of the host interface changes.

Writes: `crates/syntax/src/lexer.rs` (the branch of `skip_trivia`), `crates/swell/src/builtins/function.rs` (only if the six cases need it), `crates/syntax/tests/sources.rs`, `crates/syntax/tests/modules.rs`, `crates/swell/tests/eval.rs`, `crates/swell/tests/dynamic_function.rs`, `crates/test262/tests/run.rs`, `crates/test262/tests/fixtures/refused/` (removed or replaced as the section says), `crates/syntax/tests/sources/refused/html-open-comment.js` and `html-close-comment.js` (removed), `crates/syntax/tests/sources/valid/` (two new files), `crates/swell/tests/frontend_ledger.rs` (the two sources named in the refusals section), `crates/swell/tests/main.rs` (generated, one line if a test file is added, by `sh taskfiles/test-main.sh write`). No hunk in `crates/syntax/src/parser/mod.rs` or `crates/syntax/src/error.rs`. Design text: `for-coordinator.md` (the paragraph "HTML-like comments are Script-goal trivia"). Order 1; builds at the same time as every other story of order 1; `story:annexb-if-and-labelled-functions` depends on it.

## Acceptance

A Script with `<!--` or a line-start `-->` comment parses and runs, a Module with them is still a `SyntaxError`, and the 16 cases of `docs/plan/slice-18/story-comments.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax -E 'test(/^sources::/) | test(/^modules::/)'`, `cargo nextest run --locked -p swell-test262` (its `run.rs` holds the fixture the story moves) and `cargo nextest run --locked -p swell --test main -E 'test(/^dynamic_function::/) | test(/^eval::/) | test(/^frontend_ledger::/)'` pass, and `git grep -n "fn refused" crates/syntax/src/lexer.rs` prints nothing; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-comments.cases.txt docs/plan/slice-18/guard-statements.cases.txt`, and on the workstation `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-comments.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 16 bound 16 B 2 F 14 R 0` and exits 0 (the script counts the 16 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 2 bound 2 B 2 F 14 R 14` and fourteen lines `failing`.

## Out of scope

The other refusals and the machinery they leave (`story:annexb-for-in-initializer-and-call-targets`, `story:annexb-if-and-labelled-functions`); `docs/design/` text (written to `for-coordinator.md`); the Module goal.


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

Delivered on 2026-11-30 by the unit `htmlcomm` (`impl/htmlcomm`, two commits `ce904924`
and `a618e4d9` on the base `c4a79e4a`), read by one adversary pass and by the
coordinator.

- `crates/syntax/src/lexer.rs`: in the Script goal `<!--` and, where only white space
  and comments precede it on its line, `-->` start a comment that ends before the line
  terminator; each code unit of it is polled. The flag `at_start` is true for the first
  call of `skip_trivia` on the input, so a `-->` after white space or comments on the
  first line is a comment. `Lexer::refused` is gone.
- The Module goal lexes both as punctuators: `parse_module` of `a <!-- x` is the
  expression `a < !--x`, no SyntaxError (the story's text said it is one).
- `crates/swell/src/builtins/function.rs` is unchanged: the six cases of
  CreateDynamicFunction pass on the lexer change alone.
- The tests and fixtures that used `<!--` as their refused construct use a function
  declaration as an `if` clause: `conformance/ess/src/target.rs`, the fixtures under
  `crates/test262/tests/fixtures/` (`dynamic-refusal`, `eval-script`, `refused`), and
  tests of `crates/swell/tests/` (`dynamic_function.rs`, `eval.rs`,
  `frontend_ledger.rs`). That construct is refused in non-strict code only, so the
  three cases of the refused tree carry `noStrict` and run once each (`test262-refused
  3`). The position of the refusal for `evalScript("if (a) function f() {}")` is
  `(1:8)`.
- Tests: `crates/syntax/tests/html_comments.rs` (11 tests) and
  `crates/swell/tests/html_comments.rs` (4 tests) from the pass, two tests in
  `sources.rs`, one in `dynamic_function.rs`, two sources under `valid/`, the language
  scripts `html_comment_values.js` and `html_comment_dynamic.js`. `swell-syntax` runs
  162 tests.
- The part run of the story: `passed 16 bound 16 B 2 F 14 R 0`.
- For the story that removes the last refusal (the function declaration as an `if`
  clause): it replaces the `noStrict` fixtures, the refusal tests of
  `crates/test262/tests/run.rs` and the source of the target's test.
