---
format: aep.planning-md/3
id: review-result:adversary-forin-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit forin: no defect; one mutant passed the tests, two guards no input reaches, one claim without a test; corrected'
relations:
- reviews: story:annexb-for-in-initializer-and-call-targets
revision: 1
---
Adversary pass 1 on the unit forin of wave big-4, on impl/forin at c0268543 (before the correction 14eaa726), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: forin (story annexb-for-in-initializer-and-call-targets), branch impl/forin at c0268543 (base c4a79e4a)
verdict: nothing found against the tree as delivered; one test gap shown by a mutant that no unit test catches (warning)
cases: executed 269→296 (derived by subtraction), red 0 on the tree as delivered, 1 on mutant M6
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, <scratch>/wave4/forin/adversary-1 (logs and two scripts)
needs-coordinator: no
```

## Findings

Origin for all of them is "introduced".

1. **`Stmt::children`'s `VarInit` arm is untested** (`crates/syntax/src/ast.rs:2048`, mutant M6).
   - With `ForInTarget::VarInit(..) => {}`, every unit test and every `swell-syntax`, `swell-compiler`, `annexb_targets` test stays green. Only my `adversary_for_in_initializer_is_checked_for_early_errors` goes red.
   - The initializer is then never walked for early errors. `for (var a = (1 = 2) in {}) ;`, `for (var a = function () { break; } in {}) ;`, `for (var a = /(/ in {}) ;` and a duplicate-constructor class all parse.
   - What reaches it: sloppy code only, and only if someone removes that arm. Nothing today.
   - Verdict: CONFIRMED, warning.
2. **Dead guard at the pattern callers** (`crates/syntax/src/early.rs:1705` and `:1714`, mutant M2).
   - `self.target(*t, false)` changed to `true` leaves all 222 selected tests green.
   - The parser already rejects a call target in an assignment pattern ("invalid destructuring assignment target"), so no input reaches `Checker::target` there. I tried `[f()]`, `[...f()]`, `{a: f()}`, `{...f()}`, `[f() = 1]`, `for ([f()] of x)`, and arrow parameters.
   - Verdict: INFEASIBLE, note.
3. **Dead `!self.strict` in the compiler arm** (`crates/compiler/src/expression.rs:171`, mutant M3a).
   - Removing it leaves all 222 green. The early check blocks strict code first.
   - Verdict: INFEASIBLE, note.
4. **Sloppy `for await (f() of x)` is covered only by my case.**
   - The unit claims it. `valid/annexb-call-targets.js` and `annexb_targets.rs` lack it, and the `for-await-invalid-target.js` fixture is strict-only.
   - `**=` and the `&&=` / `||=` forms are also covered only by my `adversary_call_targets_*` syntax cases. The unit has the `??=` fixture only.
   - Verdict: CONFIRMED, note, file `crates/syntax/tests/sources/valid/annexb-call-targets.js`.
5. **Dead code after the throw pops an empty stack.**
   - In `annexb-call-target.disasm`, `f() += 1` emits `Number 1; Add; ThrowReferenceError` after the first throw (0015 to 0017). The `f()++` shape likewise emits `ToNumeric`, `Dup`, `Increment` (0024 to 0027).
   - It is unreachable and nothing checks stack depth today, so this is a note on a future verifier.
   - Verdict: INFEASIBLE, note, file `crates/compiler/tests/sources/annexb-call-target.disasm:15`.

## 1. Diff stat

`git --no-pager diff --stat`: only `crates/swell/tests/main.rs` (+4) and `crates/syntax/tests/main.rs` (+2). Those are the generated `mod` lines that register my files.

Untracked, all mine: `crates/swell/tests/adversary_annexb.rs`, `crates/swell/tests/adversary_annexb_init.rs`, `crates/syntax/tests/adversary_annexb.rs`, `crates/syntax/tests/adversary_annexb_ledger.rs`. No implementation file differs from HEAD; every mutant was put back with `git checkout --` and `git status --short` confirms it.

## 2. Cases added

All are green on the delivered tree, as expected from the findings above.

**`crates/syntax/tests/adversary_annexb.rs`, 11 tests:**
- `adversary_call_targets_sloppy_only_parse_and_strict_fails`: 56 call-target forms, each parses sloppy and fails with a `"use strict"` prologue.
- `adversary_call_targets_valid_in_both`: member-of-call forms such as `f().x = 1`.
- `adversary_call_targets_error_in_both`: 84 forms that stay errors, for example `??=`, optional calls, tagged templates, `import()`, `new f()`, patterns, arrow parameters and `(a?.b())`.
- `adversary_call_targets_error_when_strictness_comes_from_inside`: nested directives, class bodies, class field initializers and computed keys.
- `adversary_call_targets_module_eval_and_dynamic_function`.
- `adversary_for_in_initializer_sloppy_only`, `adversary_for_in_initializer_errors` and `adversary_for_in_initializer_module_and_eval`.
- `adversary_for_in_initializer_declaration_conflicts_match_a_plain_var`: 32 shapes, compared with and without the initializer.
- `adversary_for_in_initializer_is_checked_for_early_errors`: **red under M6**, red output below.
- `adversary_strict_call_target_errors_stand_at_the_call`: line, column and message for the four edited fixtures and others.

**`crates/syntax/tests/adversary_annexb_ledger.rs`, 2 tests:**
- `adversary_for_in_initializer_ledger_is_exact`: held bytes equal the tree's charge, and nothing is held after any refused charge or after an error. A budget one byte under the peak stops with `OverBudget`, and a budget equal to the peak succeeds. It runs init, plain and error sources, including 300-loop sources.
- `adversary_for_in_initializer_bytes_grow_linearly_and_match_plain`.

**`crates/swell/tests/adversary_annexb.rs`, 6 tests:**
- 4 chunks of `adversary_call_targets_run_as_specified_part_0` to `_3`: about 100 runtime cases covering a single call of `f`, `g` never called, `ReferenceError`, `TypeError` from the call's own throw, `for (f() in {})` and `for (f() of [])` calling nothing, iterator `return` called once, `try`/`finally`, generators, `eval`, `Function`, `super.m()`, and closures and `with` in call arguments.
- `adversary_async_call_targets_and_initializers`: `for await`, `await` in a call argument, `await` in an initializer inside `with`, and an async generator `yield`.

**`crates/swell/tests/adversary_annexb_init.rs`, 4 tests:**
- 3 chunks of `adversary_for_in_initializer_runs_as_specified_part_0` to `_2`: 56 runtime cases. They cover the `with` order (reference before initializer, including the getter that deletes the key), hoisting, once-only evaluation, function naming, closures, catch parameter, parameter scopes, generators and `eval`.
- `adversary_for_in_initializer_against_earlier_scripts_of_the_realm`: a global `let`, `const`, `class` or `function` from an earlier script.

Red output of the case that caught M6 (`mutant-m6.log`):

```
FAIL swell-syntax::main adversary_annexb::adversary_for_in_initializer_is_checked_for_early_errors
for (var a = (1 = 2) in {}) ;: parses, but `((1 = 2));` is an error
for (var a = function () { let x; let x; } in {}) ;: parses, but `(function () { let x; let x; });` is an error
for (var a = function () { break; } in {}) ;: parses, but `(function () { break; });` is an error
```

Mutants, each run with the unit's tests plus my cases:

| Mutant | Unit tests that fail | My cases that fail |
|---|---|---|
| M1 `ThrowReferenceError` removed from `Target::reference` | `annexb_targets::a_call_target...`, `compile::disassembly_matches_for_each_source` | call-target run |
| M2 `web_compat` true for the pattern callers | none (equivalent) | none |
| M3a compiler `!self.strict` removed | none (equivalent) | none |
| M3b `!self.strict` removed from `Checker::target` | `sources::valid_sources_parse_in_both_modes`, `early_error_sources_fail_with_their_message`, `message_kind_tells_refusals_from_early_errors` | syntax and runtime cases |
| M4 logical-assignment exception removed | `early_error_sources_fail_with_their_message`, `message_kind_tells_refusals_from_early_errors` | `call_targets_error_in_both` |
| M5 `for_in_initializer` not called | `annexb_targets::a_for_in_initializer_var...`, `compile::disassembly_matches_for_each_source` | initializer runtime cases |
| M6 `children` `VarInit` arm removed | none | early-error case only |
| M7 `scope.rs` `VarInit` arm removed | `annexb_targets::a_for_in_initializer_var...`, `compile::disassembly_matches_for_each_source` | initializer runtime cases |
| M8 `given_names` entry removed | `annexb_targets::a_for_in_initializer_var...` | runtime names case |
| M9 `self.strict` dropped from the parser test | `early_error_sources_fail_with_their_message`, `valid_sources_parse_in_both_modes`, `message_kind_tells_refusals_from_early_errors`, `annexb_targets::a_for_in_initializer_var...` | initializer syntax and runtime cases |
| M10 `Pop` dropped in `for_in_initializer` | `compile::disassembly_matches_for_each_source` only | initializer runtime cases |
| M11 initializer compiled before the reference | `compile::disassembly_matches_for_each_source`, `annexb_targets::a_for_in_initializer_var...` | `with`-order and earlier-script cases |

## 3. Suite runs

All exit 0; logs are in the scratch directory. These runs ran after my cases existed.

- `cargo nextest run --locked --no-fail-fast -p swell-syntax -p swell-compiler`: 219 tests, 219 passed. This count includes 13 of mine.
- `cargo nextest run --locked --no-fail-fast -p swell -E 'test(/^annexb_targets::/) | test(/^lexical_declarations::/) | test(/^language::/) | test(/^adversary_annexb/)'`: 67 tests, 67 passed. That was before I split my tables into chunks.
- The same filter with `--features collect-every-safe-point`: 67 tests, 67 passed. Slowest were two of my pre-split tests at 5.6 s and 2.5 s, so I split them. In the later run of mine alone with collection at every safe point, 9 tests passed, each at most 1.1 s.
- `cargo nextest run --locked --no-fail-fast -p swell-test262 -p swell -E 'package(swell-test262) | test(/^adversary_annexb/)'`: 96 tests, 96 passed. This includes my 9 swell tests.
- Syntax adversary tests alone: 13 passed.
- Neither my first run of the 11 syntax cases nor any later run showed a red case on the delivered tree. A few were red because my own expectations were wrong (I wrote `+f()++;` and `catch (e) { for (var e in …) }` as errors), and I corrected them.

Test262: no test outside the unit's part set expects a sloppy call target to be a SyntaxError. I grepped the pinned checkout and found none. Comparing the part run to the base, 8 cases went Failed to Passed and none regressed.

## 4. Fixtures and positions (item 4)

- The four fixtures that gained `"use strict";` still fail with "invalid assignment target". My position test confirms the error stands at the first character of the call (line 3, column 1 for `f() = 1`).
- The non-strict text those fixtures had before is covered by `valid/annexb-call-targets.js`, except `for await (f() of x)` (finding 4).

## 5. Attacked and not broken

- Call as a target: every form in the brief's list, with `=`, `+=`, `**=`, `&&=`, `||=`, `??=`, prefix and postfix `++` and `--`, and as for-in and for-of heads. Syntax matches the spec text (`#sec-static-semantics-assignmenttargettype`) in both modes. Strictness from a function directive, class body, field initializer, computed key, module, `eval` in strict code, own directive in `eval`, and `Function(...)` all behave.
- Call-target evaluation: `f` called once, `g` never; `ReferenceError`; own error passes through; iterator `return` called once; loops over nothing call nothing; `try`/`finally`, generators, `typeof`, `delete f()`, `eval(...)` as target, and closures, `with`, `super.m()` and `new.target` inside the call all behave.
- Initializer grammar: the brief's list held, with one correction. `for (var a = 0 in {} in {})` is not an error. The head after `in` is `Expression[+In]`, so `{} in {}` is a valid object expression, and the implementation parses it correctly.
- Initializer evaluation: `with` order, hoisting, once-only, naming, catch-parameter semantics, parameter scopes, direct `eval`, redeclaration conflicts, and generators and async functions holding a dynamic reference across a suspension.
- Ledger: held bytes are exact, and credited on every refused charge and every error path. A budget one under the peak stops with `OverBudget`.
- Compiled code: I read both golden disassemblies. No stack depth mismatch between two paths into a label shows up in any run, in either mode.
- Not attacked: cross-realm `ReferenceError` identity (the test host builds one realm per agent), and `for await` closing when the iterator's `return` itself rejects.

## 6. Paths written outside the worktree

- `<scratch>/wave4/forin/adversary-1/`, holding:
  - `mutant-run.sh`
  - `all-mutants.sh`
  - `all-mutants.out`
  - `all-mutants2.out`
  - `mutant-m1.log`, `mutant-m2.log`, `mutant-m3a.log`, `mutant-m3b.log`, `mutant-m4.log`, `mutant-m5.log`, `mutant-m6.log`, `mutant-m7.log`, `mutant-m8.log`, `mutant-m9.log`, `mutant-m10.log`, `mutant-m11.log`
  - `run1.log`, `run2.log`, `run3.log`
  - `suite-a.log`, `suite-b.log`, `suite-c.log`, `suite-d.log`, `suite-e.log`
  - `syn3.log`
- The agent harness also wrote the background-task output files under `<home>/.cache/claude-tmp/<session>/tasks/`.

```findings
- file: crates/syntax/src/ast.rs
  line: 2048
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: removing the VarInit arm of Stmt::children leaves every unit test green, and early errors inside a for-in initializer (for (var a = (1 = 2) in {}), a nested break outside a loop, a bad regexp) then go unreported; only adversary_for_in_initializer_is_checked_for_early_errors goes red
- file: crates/syntax/src/early.rs
  line: 1705
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: passing true instead of false at the two pattern callers of Checker::target changes nothing because the parser already rejects a call inside an assignment pattern, so the web_compat false there is a guard no input reaches and no test pins
- file: crates/compiler/src/expression.rs
  line: 171
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the !self.strict guard of the compiler's Target::Call arm is equivalent to its absence because Checker::target refuses a strict call target first; removing it leaves every test green
- file: crates/syntax/tests/sources/valid/annexb-call-targets.js
  line: 1
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the unit claims for await (f() of x), **=, &&=, and ||= in the call-target rules, but its valid fixture and annexb_targets tests never run for await in non-strict code, and only a ??= fixture pins the logical-assignment exception
- file: crates/compiler/tests/sources/annexb-call-target.disasm
  line: 15
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: code after ThrowReferenceError is unreachable but pops an empty stack (Number 1; Add after the first throw of f() += 1, ToNumeric/Dup/Increment for f()++); nothing checks stack depth today, so a future bytecode verifier would reject the golden
```
