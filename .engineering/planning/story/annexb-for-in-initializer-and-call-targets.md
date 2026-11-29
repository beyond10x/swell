---
format: aep.planning-md/3
id: story:annexb-for-in-initializer-and-call-targets
kind: story
status: draft
title: The for-in var initializer and a call as an assignment target in non-strict code
summary: ast ForInTarget::VarInit, early.rs target, compiler call target with ThrowReferenceError; order 1; 19 cases (8 failing, 11 passing); removes the for-in refusal
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: crates/compiler/src/bytecode.rs
- confidence: cited
  path: crates/compiler/src/disasm.rs
- confidence: cited
  path: crates/compiler/src/expression.rs
- confidence: cited
  path: crates/compiler/src/statement.rs
- confidence: inferred
  path: crates/compiler/tests/sources
- confidence: cited
  path: crates/swell/src/interp/dispatch.rs
- confidence: inferred
  path: crates/swell/tests/main.rs
- confidence: cited
  path: crates/syntax/src/ast.rs
- confidence: cited
  path: crates/syntax/src/early.rs
- confidence: inferred
  path: crates/syntax/src/error.rs
- confidence: inferred
  path: crates/syntax/src/parser/mod.rs
- confidence: cited
  path: crates/syntax/src/parser/statement.rs
- confidence: cited
  path: crates/syntax/tests/sources.rs
- confidence: inferred
  path: crates/syntax/tests/sources/early-errors
- confidence: cited
  path: crates/syntax/tests/sources/refused/for-in-var-initializer.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid
revision: 3
---
## Context

Two web-compatibility forms of the language that no other story of slice 18 owns, both in the parser, the early errors and the compiler's lowering of targets and loops, none in scope analysis:

- B.3.5 (`#sec-initializers-in-forin-statement-heads`): `for (var a = init in obj) body` in non-strict code, `var` with one BindingIdentifier (not a pattern, not `let` or `const`, not `for-of`): `init` is evaluated and assigned to `a` once, before the head's expression is evaluated. The parser refuses it with "initializer in a for-in head is not supported before slice 18" (`crates/syntax/src/parser/statement.rs` lines 902 to 914, the call at line 913); the grammar errors of the same block (strict code, lexical kinds, patterns, for-of) stay `SyntaxError`s.
- "Runtime Errors for Function Call Assignment Targets" (Annex B, `#sec-runtime-errors-for-function-call-assignment-targets`): in non-strict code `f() = 1`, `f() += 1`, `f()++`, `++f()`, `for (f() in x)` and `for (f() of x)` are not early errors; the call is evaluated, then a `ReferenceError` is thrown at the point where the reference would be put (the right side of `=` and `+=` is not evaluated, no value is read). Strict code and the logical assignments keep the early error. `crates/syntax/src/early.rs`, `Walker::target` (line 1146) answers "invalid assignment target" for `Expr::Call`; the cover grammar `async() = 1` takes the same path.

The list of this story, `docs/plan/slice-18/story-targets.cases.txt`, is the key `targets` of `docs/plan/slice-18/scan.tsv`: 19 cases, 8 failing (the 7 of `test/annexB/language/expressions/assignmenttargettype/`, whose first failure is "parse: SyntaxError: invalid assignment target", and `test/annexB/language/statements/for-in/nonstrict-initializer.js`, the refusal) and 11 passing (6 more of `statements/for-in/`: the early errors of the other shapes; 5 of `statements/try/`: `catch-redeclared-*`, which this change must not break: they are the B.3.4 rule that a `var` of a catch parameter's name is no error, which `crates/swell/src/dynamic_code.rs` line 722 and the early errors already implement).

## Domain relations

- A for-in head's `var` declaration → its initializer: zero or one, owned by the head, evaluated before the head's expression — inferable (inferred from `crates/syntax/src/ast.rs` line 564, `ForInTarget::Var(DeclKind, BindingTarget)`, which holds none today, and ECMA-262 `#sec-initializers-in-forin-statement-heads`; no `ess/1` document declares it).
- A call expression → assignment target: a call has the target type `web-compat` in non-strict code (a reference that evaluates its call and throws when put) and `invalid` in strict code — inferable (inferred from `#sec-static-semantics-assignmenttargettype` and `crates/syntax/src/early.rs` line 1162).

## Change

Failing tests first, red on the base: the parse tests below and a run of the 8 failing cases through the runner part.

- `crates/syntax/src/ast.rs`: the head's declaration with an initializer is a new variant of `ForInTarget` placed directly after `Var` (line 566): `VarInit(BindingTarget, ExprId)`, its `HeapBytes` arm placed with the others (line 1552 on): the identifier of the declaration and the initializer expression. `Stmt::ForIn` keeps its fields.
- `crates/syntax/src/parser/statement.rs`: the block at lines 902 to 914 builds `ForInTarget::VarInit` where it returns the refusal now (the checks of strict code, lexical kinds, patterns and for-of above it stay). No other hunk of the file; the if-clause and labelled-function arms (lines 205 to 220) belong to `story:annexb-if-and-labelled-functions`.
- `crates/syntax/src/early.rs`: `Walker::target` (line 1146) takes `Expr::Call` (a call with arguments, an optional call excluded) as a valid target when the code is non-strict and the target is not that of a logical assignment (`&&=`, `||=`, `??=`) or a pattern; the walk of the head's `VarInit` visits its initializer. No other hunk; the stories that follow in `early.rs` (`story:annexb-function-code-hoisting`: the duplicate-declaration check around line 133) add elsewhere.
- `crates/compiler/src/expression.rs`: `Compiler::target` gets a form for a call target (a new variant of the compiler's target enum, placed after the last one) whose reference evaluates the call, discards its value and emits `Instruction::ThrowReferenceError`, so the right side of `=` and `+=` is never evaluated; `Expr::Update` (line 521) and `Expr::Assign` (line 584) need no hunk if the target form carries the throw in its `reference` step. `crates/compiler/src/statement.rs`: `for_in` and `for_of` heads with `ForInTarget::Expression` of a call lower to the call, the pop and the throw at the assignment of the first value; the lowering of `ForInTarget::VarInit` evaluates the initializer, stores it to the variable (the var binding, `Site` of the declaration) and then goes on as `ForInTarget::Var`; hunk at the `Stmt::ForIn` arm (line 410) and in `for_in` itself.
- `crates/compiler/src/bytecode.rs`: `Instruction::ThrowReferenceError(u32)` (the message is a string constant of the code) directly after `ThrowSyntaxError(u32)` (line 646), with its arm in `crates/compiler/src/disasm.rs` after the arm of `ThrowSyntaxError`, and in `crates/swell/src/interp/dispatch.rs` after the arm of `ThrowSyntaxError`; the interpreter throws a `ReferenceError` through the machinery `ThrowSyntaxError` uses. If a story built at the same time added a variant after `ThrowSyntaxError`, this story's lands after the earlier one.
- Compiler goldens (`crates/compiler/tests/sources/*.disasm`): no source of the base holds a call as a target or a for-in initializer, so none of the 292 files changes; the unit adds two sources (`annexb-call-target.js`, `annexb-for-in-initializer.js` with their `.disasm`, first line `// <anchor>: <what it shows>`).
- Tests (4 added: in `crates/syntax/tests/sources.rs` the sources of `valid/` and `early-errors/` that pin both sides of the line: non-strict `f() = 1` parses, strict `f() = 1` and `f() &&= 1` do not, `for (var a = 0 in x)` parses, `for (let a = 0 in x)`, `for (var [a] = 0 in x)` and `for (var a = 0 of x)` do not; in `crates/swell/tests/` one test that a `ReferenceError` from `f() = g()` leaves `g` uncalled and a step charged for the throw). `crates/syntax/tests/sources/refused/for-in-var-initializer.js` is removed.

## Documentation text

The paragraph "The initializer of a for-in head and the call as a target" goes to `for-coordinator.md` (ruling 2): the two web-compat forms above, with the AST variant and the instruction as the design of this story.


## The refusal this story removes, and what is left when the last one goes

Four constructs are refused today with a message that ends in " is not supported before slice 18" (`crates/syntax/src/lexer.rs` line 324, `crates/syntax/src/parser/statement.rs` lines 211, 217 and 913): the HTML-like comment (`story:annexb-html-like-comments`), the initializer of a for-in head (`story:annexb-for-in-initializer-and-call-targets`), the function declaration as an if clause and the labelled function declaration (`story:annexb-if-and-labelled-functions`). Each story removes its own and the fixture that pins it. The stories are built at the same time, so none can know which one removes the last; the rule is the same for each, applied to the tree the story merges into:

- Before the change, `grep -n "refuse\(_at\)\?(\|refused(" crates/syntax/src` names the call sites that are left. A fixture or a test that pinned the removed refusal moves to a construct that is still refused, if there is one; if the story removes the last call site, it removes `Parser::refuse`, `Parser::refuse_at` and `Lexer::refused` too (dead code fails the gate with `-D warnings`), keeps `SyntaxError::refused` as a `pub` constructor with a unit test, and keeps `MessageKind::Refusal`, `Agent::count_refusal` and the runner's "refused" outcome unchanged: the precedent is `crates/regexp/src/lib.rs` line 31 ("Nothing is refused") with `crates/swell/tests/regexp_refusals.rs` ("None is left, and `refusals()` stays 0").
- The tests that can no longer make a refusal from a script (`crates/syntax/tests/sources.rs`: `refused_sources_name_their_slice`, which fails on an empty directory `crates/syntax/tests/sources/refused/`, and the test at line 734; `crates/syntax/tests/modules.rs` line 552; `crates/swell/tests/eval.rs` `host_164_refusals_counts_every_refusal_caught_or_not`; `crates/test262/tests/run.rs` `a_refusal_inside_eval_script_fails_the_run` with `crates/test262/tests/fixtures/refused/`) are rewritten by the story that removes the last call site: the directory `refused/` is removed and the two tests that read it stop reading it, `message_kind` is tested on literal messages, HOST-164's test keeps what a script can still show (`refusals()` stays 0 across a grammar error and the nesting limit) and the arm "one more per refusal" is shown by a unit test inside `crates/swell/src/host/agent.rs` that calls `count_refusal` with a literal message, and the runner's refusal fixtures are removed with their test. Open question 1 of the decomposition report names the alternatives; the default above stands until it is answered.


## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/syntax/src/ast.rs` (`ForInTarget` after `Var`, its `HeapBytes` arm), `crates/syntax/src/parser/statement.rs` (the for-in head block, lines 880 to 930), `crates/syntax/src/early.rs` (`Walker::target` and the walk of a for-in head), `crates/compiler/src/expression.rs` (`Compiler::target` and its enum), `crates/compiler/src/statement.rs` (the `Stmt::ForIn` arms from line 402, `for_in`, `for_of`), `crates/compiler/src/bytecode.rs` (after `ThrowSyntaxError`), `crates/compiler/src/disasm.rs` and `crates/swell/src/interp/dispatch.rs` (each after the arm of `ThrowSyntaxError`), `crates/compiler/tests/sources/` (two new sources with goldens), `crates/syntax/tests/sources.rs`, `crates/syntax/tests/sources/refused/for-in-var-initializer.js` (removed), `crates/syntax/tests/sources/valid/` and `early-errors/` (new files), the tests named by the refusals section, `crates/swell/tests/main.rs` (generated, one line, by `sh taskfiles/test-main.sh write`), and `crates/syntax/src/parser/mod.rs`, `crates/syntax/src/error.rs` only by the rule of the refusals section. Design text: `for-coordinator.md`. Order 1. Shares `parser/statement.rs` with `story:annexb-if-and-labelled-functions` (disjoint hunks: the for-in head here, the `Keyword::Function` arm there) and `early.rs`, `bytecode.rs`, `disasm.rs`, `dispatch.rs`, `expression.rs`, `statement.rs` with `story:annexb-function-code-hoisting` of order 2, which adds after what this story added.

## Acceptance

In non-strict code a call as an assignment, update or loop target evaluates the call and throws a `ReferenceError` without evaluating the right side, `for (var a = init in obj)` assigns `init` once before the loop, and the 19 cases of `docs/plan/slice-18/story-targets.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax -E 'test(/^sources::/)'`, `cargo nextest run --locked -p swell-compiler` and `cargo nextest run --locked -p swell --test main -E 'test(/^lexical_declarations::/)'` pass; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-targets.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-targets.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 19 bound 19 B 11 F 8 R 0` and exits 0.

## Out of scope

The if-clause and labelled function declarations, the HTML-like comments (the stories named in the refusals section); the logical assignments with a call target (early errors stay); a call as a target in strict code (early error stays).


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
