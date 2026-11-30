---
format: aep.planning-md/3
id: story:annexb-for-in-initializer-and-call-targets
kind: story
status: active
title: The for-in var initializer and a call as an assignment target in non-strict code
summary: ast ForInTarget::VarInit, scope.rs, early.rs, resolve.rs, compiler call target with ThrowReferenceError; order 1; 19 cases (8 failing, 11 passing); removes the for-in refusal and Parser::refuse_at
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
  path: crates/compiler/src/resolve.rs
- confidence: cited
  path: crates/compiler/src/statement.rs
- confidence: inferred
  path: crates/compiler/tests/sources
- confidence: cited
  path: crates/swell/src/interp/dispatch.rs
- confidence: inferred
  path: crates/swell/tests/annexb_targets.rs
- confidence: inferred
  path: crates/swell/tests/main.rs
- confidence: cited
  path: crates/syntax/src/ast.rs
- confidence: cited
  path: crates/syntax/src/early.rs
- confidence: inferred
  path: crates/syntax/src/parser/mod.rs
- confidence: cited
  path: crates/syntax/src/parser/statement.rs
- confidence: cited
  path: crates/syntax/src/scope.rs
- confidence: cited
  path: crates/syntax/tests/sources.rs
- confidence: inferred
  path: crates/syntax/tests/sources/early-errors
- confidence: cited
  path: crates/syntax/tests/sources/refused/for-in-var-initializer.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:10Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:11Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
---
## Context

Two web-compatibility forms of the language that no other story of slice 18 owns, both in the parser, the early errors, the scope analysis of the `var` name and the compiler's lowering of targets and loops:

- B.3.5 (`#sec-initializers-in-forin-statement-heads`): `for (var a = init in obj) body` in non-strict code, `var` with one BindingIdentifier (not a pattern, not `let` or `const`, not `for-of`): `init` is evaluated and assigned to `a` once, before the head's expression is evaluated. The parser refuses it with "initializer in a for-in head is not supported before slice 18" (`crates/syntax/src/parser/statement.rs` lines 902 to 914, the call at line 913); the grammar errors of the same block (strict code, lexical kinds, patterns, for-of) stay `SyntaxError`s.
- "Runtime Errors for Function Call Assignment Targets" (Annex B, `#sec-runtime-errors-for-function-call-assignment-targets`): in non-strict code `f() = 1`, `f() += 1`, `f()++`, `++f()`, `for (f() in x)` and `for (f() of x)` are not early errors; the call is evaluated, then a `ReferenceError` is thrown at the point where the reference would be put (the right side of `=` and `+=` is not evaluated, no value is read). Strict code and the logical assignments keep the early error. `crates/syntax/src/early.rs`, `Walker::target` (line 1146) answers "invalid assignment target" for `Expr::Call`; the cover grammar `async() = 1` takes the same path.

The list of this story, `docs/plan/slice-18/story-targets.cases.txt`, is the key `targets` of `docs/plan/slice-18/scan.tsv`: 19 cases, 8 failing (the 7 of `test/annexB/language/expressions/assignmenttargettype/`, whose first failure is "parse: SyntaxError: invalid assignment target", and `test/annexB/language/statements/for-in/nonstrict-initializer.js`, the refusal) and 11 passing (6 more of `statements/for-in/`: the early errors of the other shapes; 5 of `statements/try/`: `catch-redeclared-*`, which this change must not break: they are the B.3.4 rule that a `var` of a catch parameter's name is no error, which `crates/swell/src/dynamic_code.rs` line 722 and the early errors already implement).

## Domain relations

- A for-in head's `var` declaration → its initializer: zero or one, owned by the head, evaluated before the head's expression — inferable (inferred from `crates/syntax/src/ast.rs` line 564, `ForInTarget::Var(DeclKind, BindingTarget)`, which holds none today, and ECMA-262 `#sec-initializers-in-forin-statement-heads`; no `ess/1` document declares it).
- A call expression → assignment target: a call has the target type `web-compat` in non-strict code (a reference that evaluates its call and throws when put) and `invalid` in strict code — inferable (inferred from `#sec-static-semantics-assignmenttargettype` and `crates/syntax/src/early.rs` line 1162).

## Change

Failing tests first, red on the base: the parse tests below and a run of the 8 failing cases through the runner part.

- `crates/syntax/src/ast.rs`: the head's declaration with an initializer is a new variant of `ForInTarget` placed directly after `Var` (line 566): `VarInit(BindingTarget, ExprId)`, its `HeapBytes` arm placed with the others (line 1552 on): the identifier of the declaration and the initializer expression. `Stmt::ForIn` keeps its fields.
- Every exhaustive match on `ForInTarget` takes the new variant (the compiler names each one): `crates/syntax/src/scope.rs` (the arm at line 491, `Stmt::ForIn` with `ForInTarget::Var(DeclKind::Var, ..)`, which collects the `var` name with `c.var`: `VarInit` joins it, or the `var` of the head is not hoisted), `crates/syntax/src/early.rs` (the arms at lines 1048 and 1511: the walk of the head visits the initializer; `VarInit` is never lexical), `crates/compiler/src/resolve.rs` (the `Stmt::ForIn` arm of the walk, lines 1585 to 1591: `occur(Site::ForInVar(id), ..)` for the name and a walk of the initializer expression; `for_in_identifier`, line 1389: counts `VarInit` as an identifier head; the arms at lines 1310 and 1562 stay lexical-only) and `crates/compiler/src/statement.rs` (lines 827, 845, 913 and 1022).
- `crates/syntax/src/parser/statement.rs`: the block at lines 902 to 914 builds `ForInTarget::VarInit` where it returns the refusal now (the checks of strict code, lexical kinds, patterns and for-of above it stay). No other hunk of the file; the if-clause and labelled-function arms (lines 205 to 220) belong to `story:annexb-if-and-labelled-functions`.
- `crates/syntax/src/early.rs`: `Walker::target` (line 1146) takes `Expr::Call` (a call with arguments, an optional call excluded) as a valid target when the code is non-strict and the target is not that of a logical assignment (`&&=`, `||=`, `??=`) or a pattern; the walk of the head's `VarInit` visits its initializer. No other hunk; the stories that follow in `early.rs` (`story:annexb-function-code-hoisting`: the duplicate-declaration check around line 133) add elsewhere.
- `crates/compiler/src/expression.rs`: `Compiler::target` gets a form for a call target (a new variant of the compiler's target enum, placed after the last one) whose reference evaluates the call, discards its value and emits `Instruction::ThrowReferenceError`, so the right side of `=` and `+=` is never evaluated; `Expr::Update` (line 521) and `Expr::Assign` (line 584) need no hunk if the target form carries the throw in its `reference` step. `crates/compiler/src/statement.rs`: `for_in` and `for_of` heads with `ForInTarget::Expression` of a call lower to the call, the pop and the throw at the assignment of the first value; the lowering of `ForInTarget::VarInit` evaluates the initializer, stores it to the variable (the var binding, `Site` of the declaration) and then goes on as `ForInTarget::Var`; hunk at the `Stmt::ForIn` arm (line 410) and in `for_in` itself.
- `crates/compiler/src/bytecode.rs`: `Instruction::ThrowReferenceError(u32)` (the message is a string constant of the code) directly after `ThrowSyntaxError(u32)` (line 646), with its arm in `crates/compiler/src/disasm.rs` after the arm of `ThrowSyntaxError` (line 495), in `crates/swell/src/interp/dispatch.rs` after the arm of `ThrowSyntaxError` (line 597), and in the exhaustive match of `Instruction::target` in `crates/compiler/src/bytecode.rs` (the third place), as a line `| Instruction::ThrowReferenceError(_)` directly after `Instruction::ThrowSyntaxError(_)` (line 1135); the interpreter throws a `ReferenceError` through the machinery `ThrowSyntaxError` uses. If a story built at the same time added a variant after `ThrowSyntaxError`, this story's lands after the earlier one.
- Compiler goldens (`crates/compiler/tests/sources/*.disasm`): no source of the base holds a call as a target or a for-in initializer, so none of the 292 files changes; the unit adds two sources (`annexb-call-target.js`, `annexb-for-in-initializer.js` with their `.disasm`, first line `// <anchor>: <what it shows>`).
- Tests (5 added: in `crates/syntax/tests/sources.rs` the sources of `valid/` and `early-errors/` that pin both sides of the line: non-strict `f() = 1` parses, strict `f() = 1` and `f() &&= 1` do not, `for (var a = 0 in x)` parses, `for (let a = 0 in x)`, `for (var [a] = 0 in x)` and `for (var a = 0 of x)` do not; in the new file `crates/swell/tests/annexb_targets.rs` one test `a_call_target_throws_a_reference_error_without_evaluating_the_right_side` that a `ReferenceError` from `f() = g()` leaves `g` uncalled and a step charged for the throw, and a second `a_for_in_initializer_var_is_hoisted_and_assigned_once` that `function t() { for (var a = 7 in {}) {} return a; }` answers 7 with the `var` hoisted; `sh taskfiles/test-main.sh write` adds the one line of `crates/swell/tests/main.rs`). `crates/syntax/tests/sources/refused/for-in-var-initializer.js` is removed.

## Documentation text

The paragraph "The initializer of a for-in head and the call as a target" goes to `for-coordinator.md`: the two web-compat forms above, with the AST variant and the instruction as the design of this story.

## The refusal this story removes, and what the others leave

Four constructs are refused today with a message that ends in " is not supported before slice 18" (`crates/syntax/src/lexer.rs` line 324, `crates/syntax/src/parser/statement.rs` lines 211, 217 and 913): the HTML-like comment (`story:annexb-html-like-comments`), the initializer of a for-in head (this story), the function declaration as an if clause and the labelled function declaration (`story:annexb-if-and-labelled-functions`). The three stories are ordered by edges: `story:annexb-if-and-labelled-functions` depends on this story and on the comments story, so it is the last of the three and owns what is left of the machinery. Each helper has one call site on the base, so each story removes the helper its own change leaves dead and no other (dead code fails the gate with `-D warnings`):

- This story removes `Parser::refuse_at` (`crates/syntax/src/parser/mod.rs`, its only call site is the for-in head block of `crates/syntax/src/parser/statement.rs`, line 913). It leaves `Parser::refuse`, `Lexer::refused`, `SyntaxError::refused`, `MessageKind::Refusal`, `Agent::count_refusal` and the runner's "refused" outcome as they are.
- No test pins the for-in initializer through a script other than the fixture `crates/syntax/tests/sources/refused/for-in-var-initializer.js`, which this story removes; `crates/syntax/tests/sources/refused/` keeps the three other files, so `refused_sources_name_their_slice` and the test at line 734 of `crates/syntax/tests/sources.rs` still read a non-empty directory. If a test of the base turns out to pin this refusal in another place, the unit moves it to the if-clause function `if (a) function f() {}`, which is still refused on this story's base, and names it in the report.
- This story writes none of the rewrites of the last story: `Parser::refuse`, the directory `refused/` and its readers are `story:annexb-if-and-labelled-functions`'s.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/syntax/src/ast.rs` (`ForInTarget` after `Var`, its `HeapBytes` arm), `crates/syntax/src/parser/statement.rs` (the for-in head block, lines 880 to 930), `crates/syntax/src/parser/mod.rs` (the removal of `Parser::refuse_at` and nothing else), `crates/syntax/src/scope.rs` (the `Stmt::ForIn` arm at line 491 only), `crates/syntax/src/early.rs` (`Walker::target` and the walk of a for-in head), `crates/compiler/src/resolve.rs` (the `Stmt::ForIn` arm of the walk at lines 1585 to 1591 and `for_in_identifier` at line 1389 only), `crates/compiler/src/expression.rs` (`Compiler::target` and its enum), `crates/compiler/src/statement.rs` (the `Stmt::ForIn` arms from line 402, `for_in`, `for_of`), `crates/compiler/src/bytecode.rs` (three places: the variant after `ThrowSyntaxError(u32)`, line 646, and the line after `Instruction::ThrowSyntaxError(_)` in the match of `Instruction::target`, line 1135), `crates/compiler/src/disasm.rs` and `crates/swell/src/interp/dispatch.rs` (each after the arm of `ThrowSyntaxError`), `crates/compiler/tests/sources/` (two new sources with goldens), `crates/syntax/tests/sources.rs`, `crates/syntax/tests/sources/refused/for-in-var-initializer.js` (removed), `crates/syntax/tests/sources/valid/` and `early-errors/` (new files), `crates/swell/tests/annexb_targets.rs` (new) and `crates/swell/tests/main.rs` (generated, one line, by `sh taskfiles/test-main.sh write`). No other hunk of `error.rs`, `lexer.rs` or the tests of the refusals. Design text: `for-coordinator.md`. Order 1. Shares `parser/statement.rs` with `story:annexb-if-and-labelled-functions` (disjoint hunks: the for-in head here, the `Keyword::Function` arm there; that story depends on this one and removes `Parser::refuse` after it). Shares `early.rs`, `scope.rs`, `resolve.rs`, `bytecode.rs`, `disasm.rs`, `dispatch.rs`, `expression.rs` and `statement.rs` with `story:annexb-function-code-hoisting`, which adds after what this story added; the edge from that story to this one is the shared files (disjoint anchors, one after the other), not a dependency of its subject.

## Acceptance

In non-strict code a call as an assignment, update or loop target evaluates the call and throws a `ReferenceError` without evaluating the right side, `for (var a = init in obj)` assigns `init` once before the loop, and the 19 cases of `docs/plan/slice-18/story-targets.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell-syntax -E 'test(/^sources::/)'`, `cargo nextest run --locked -p swell-compiler` and `cargo nextest run --locked -p swell --test main -E 'test(/^annexb_targets::/) | test(/^lexical_declarations::/)'` pass, and `git grep -n "refuse_at" crates` prints nothing; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-targets.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-targets.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 19 bound 19 B 11 F 8 R 0` and exits 0 (the script counts the 19 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 11 bound 11 B 11 F 8 R 8` and eight lines `failing`.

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
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`. The generated fixtures (`realm_places.txt`, the sizes line of `crates/swell/tests/builtins_symbol_values.rs`, `crates/swell/tests/main.rs`) are regenerated at a merge and never picked by text: `task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, then `sh taskfiles/test-main.sh write`.
- The shared lists of the library (the `BuiltinId` enum, the dispatch line of `run_builtin`, the fault lists of its parts, `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` of `crates/swell/src/object/array.rs`) are written by units of other slices at the same time: a story that adds to one adds after the last entry of its group on its base, lists the file in its writes, and says "the same line" where two stories of the slice edit one line. The parts of `run_builtin` hold nine groups at most: a story that adds a group to a part counts the groups of the part on its base. The stories of this slice that add no `BuiltinId`, no arm of `run_builtin` and no part say so in their insertion points.
- `docs/plan/slice-18/check.sh` counts `passed`, `bound`, `B`, `F` and `R` over the cases of the story's list only, never over a guard case, and prints a line `regressed` for a guard case or a case of the list whose run passed before and does not pass after; the acceptance line of each story is what it prints over the part run of the story's list and its guard list. The script is the decomposition's and a unit does not change it.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.

## As delivered

Delivered on 2026-11-30 by the unit `forin` (`impl/forin`, two commits `c0268543` and
`14eaa726` on the base `c4a79e4a`), read by one adversary pass and by the coordinator.

- `crates/syntax/src/ast.rs`: `ForInTarget::VarInit(BindingTarget, ExprId)`, after
  `ForInTarget::Var`, with an arm in `HeapBytes` and one in `Stmt::children` (the
  initializer is a child of the statement, so the early walk and the scope walk visit
  it; the story named only the variant and its `HeapBytes` arm).
- `crates/syntax/src/parser/statement.rs`: `for_in_head` makes the variant for a `var`
  of a name in non-strict code; a `let`, a `const`, a pattern, a for-of head and strict
  code keep their grammar errors. `Parser::refuse_at` is gone.
- `crates/syntax/src/early.rs`: the story's `Walker::target` is `Checker::target`; it
  takes `web_compat`: true for the head of a for-in, for-of or for-await, an update
  operand and an assignment that is not logical; false for the elements of an
  assignment pattern, where the parser refuses a call first.
- `for await (f() of x)` in non-strict code parses too: the clause has one rule for all
  heads. The story named only for-in and for-of.
- `crates/compiler/src/`: `Target::Call` evaluates the call, drops its value and emits
  `Instruction::ThrowReferenceError(k)` (after `ThrowSyntaxError` in `bytecode.rs`),
  message "invalid assignment target: the result of a function call"; in a loop head
  the throw is at the assignment of each value. `for_in_initializer` puts the
  initializer to the `var` binding once, before the head's expression. None of the 292
  older disassembly goldens changed; two are new.
- The code after the `ThrowReferenceError` of a call target (the right side, the read,
  the put) is emitted and never reached. A later check of stack depth per instruction
  must treat it as unreachable.
- Four early-error fixtures that pinned a call as a target in non-strict code keep
  their subject under a `"use strict";` directive; the refused source
  `for-in-var-initializer.js` is removed.
- Tests: `crates/syntax/tests/annexb_targets.rs` (13 tests) and
  `crates/swell/tests/annexb_targets.rs` (the unit's two and 10 from the pass), eight
  more early-error fixtures and two `valid/` fixtures.
- The part run of the story: `passed 19 bound 19 B 11 F 8 R 0`.
