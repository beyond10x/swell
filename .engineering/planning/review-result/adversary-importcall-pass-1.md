---
format: aep.planning-md/3
id: review-result:adversary-importcall-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit importcall: green, 5 cases, five mutants no test caught, two stale comments'
relations:
- reviews: story:import-call-and-import-meta-syntax
revision: 1
---
Adversary pass 1 on the unit importcall of wave big-3, on impl/importcall at a8f2be9e (the unit's commits 05f2ea63..a8f2be9e), 2026-11-28.
The adversary's own report follows as it was given.

unit: importcall
verdict: green
cases: executed 140→145, red 0
origin: introduced 5, pre-existing 1
wrote-outside-worktree: <scratch>/wave3/importcall/adversary-1 (logs, probes, mutant script and diffs) | none elsewhere
needs-coordinator: no

The parser gives the draft's answer on every source the brief lists, in both goals. All 291 runs of the 152 story cases pass, each on its own construct. The findings are tests that do not catch five mutants of the unit's code; my five new cases catch each one. Head `a8f2be9e`. `git diff --stat -- crates/*/src` is empty. The only change in the tree is `crates/syntax/tests/import_call.rs`, uncommitted.

**Findings**

1. **The `import()` hold in a module is not tested.** Mutant M15 at `crates/syntax/src/parser/expression.rs:1264` holds `dynamic import` only outside a module. All 140 tests of the unit stay green. The correction at `crates/syntax/tests/modules.rs:640` removed the only check of it, and both held sources for `import()` are Scripts. Without the hold, a module with `import()` would reach the compiler. My `adversary_import_grammar_in_both_goals` and `adversary_the_first_hold_in_the_source_is_answered` fail on it. Origin: introduced.
2. **The walk can skip the second argument unnoticed.** Mutant M9 at `crates/syntax/src/ast.rs:1829` drops `options` from `Expr::children`, and no test of the unit fails. Under it, `"use strict"; import("a", 010);` and `import("a", { b = 1 });` answer the hold instead of their early error. My `adversary_early_errors_inside_the_arguments_are_reported` and `adversary_eval_errors_win_over_the_held_import_call` fail on it. Origin: introduced.
3. **`in` inside the parentheses is not tested.** Mutants M10 and M11 at `parser/expression.rs:1305` and `:1307` parse either argument with `assignment(true)`. No unit test fails, although `for (import(a in b);;);` then becomes a SyntaxError. My `adversary_import_grammar_in_both_goals` fails on both. Origin: introduced.
4. **A leak in the depth counter is not tested.** Mutant M12 drops `self.leave()` at `parser/expression.rs:1314`. No unit test fails, yet many `import()` calls one after another would then hit the nesting limit. My `adversary_import_calls_and_the_nesting_limit` fails on it: 2,000 calls in a row at limit 40. Origin: introduced.
5. **The depth entry of `import_call` is not tested.** Mutant M14 drops both `enter` and `leave` in `import_call` (`parser/expression.rs:1302`/`1314`), and all 145 tests stay green. The stack bound still holds without that entry. Origin: introduced. Severity note.
6. **Two comments say no hold exists.** `crates/syntax/src/lib.rs:391` and `crates/syntax/tests/sources.rs:1220` still say `HOLDS` is empty. It has four lines, and since this unit a Script, eval code and a `Function` body can hold. Origin: pre-existing.

**What I checked**
- **Grammar:** 162 sources in both goals, plus eval with all context flags and private names, and `Function` parameters and body. Every answer matched the draft:
  - holds land in source order;
  - an error before or after a hold wins;
  - `import.meta` is refused in a Script, eval and `Function` at the right position, and held in every module position;
  - all escape forms are refused;
  - `new import.meta()` is held in a module and `new (import(a))` is allowed;
  - `parse_eval` has no flag that would treat eval code as module code.
- **Compiler:** a held answer is an `Err` before `compile_script_with` or `compile_eval_with` runs (`script.rs:293`, `dynamic_code.rs:487`). `Ast`'s arenas are `pub(crate)`, so no public way exists to build a tree with these nodes. The compiler arms cannot be reached, and I wrote no compiler test.
- **Mutants caught by the unit's tests:**
  - M1 (refuse instead of hold) is caught by `an_early_error_beside_an_import_call_is_reported`;
  - M2 by `import_call_is_no_assignment_or_update_target`;
  - M3 by `new_import_and_bare_import_are_syntax_errors`;
  - M4 by `import_meta_is_no_assignment_target_in_a_module`;
  - M5 by `escaped_import_and_escaped_meta_are_syntax_errors`;
  - M6 by `import_meta_in_eval_code_of_a_script_is_a_syntax_error` and the corrected `modules::export_and_import_in_a_script_are_syntax_errors`;
  - for the corrected `sources.rs`, a 1,024-byte local planted in `import_call` (M8) turns `every_nesting_kind_fits_the_stack_bound_part_12`, `_13` and `_14` red. A 256-byte one (M8b) stays inside the bound.
- **Scaling, timed inside one pool job:**
  - 25k / 50k / 100k statements of `import(a);`: 123 / 245 / 464 ms;
  - nesting 2.5k / 5k / 10k in the first argument: 5.8 / 10.8 / 22.4 ms;
  - nesting in the second argument: 9.6 / 19.9 / 40.9 ms.
  
  All linear.
- **Library code:** I read the 180 added lines in `crates/syntax/src` and `crates/compiler/src`. No `unwrap`, `expect`, panic, unchecked index, `unsafe` or `std::` path, and no new dependency. In `resolve.rs` the diff adds lines only, so no neighbouring line was reordered.
- **test262 sample:** I read 20 of the 152 cases against the runner's message and position. All 20 fail on their own construct. Across the whole list, 290 runs carry the expected message family. The 2 `assignmenttargettype/*import.meta.js` cases are Script-goal tests and pass on "import.meta outside a module". That is one of the two early errors the draft gives there, so it is not a wrong reason.
- **New sources:** each one under `early-errors/` and `held/` states its message and holds that one construct only.

**Cases added** (`crates/syntax/tests/import_call.rs`, uncommitted; each takes 0.004 to 0.037 s, none over 1 s):
- `adversary_import_grammar_in_both_goals`
- `adversary_early_errors_inside_the_arguments_are_reported`
- `adversary_the_first_hold_in_the_source_is_answered`
- `adversary_eval_errors_win_over_the_held_import_call`
- `adversary_import_calls_and_the_nesting_limit`

**Commands and results**
- `cargo nextest run --locked -p swell-syntax --lib --test main` → `145 tests run: 145 passed, 0 skipped`
- `cargo nextest run --locked -p swell-compiler` → `25 tests run: 25 passed, 0 skipped`
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main -E 'test(/^eval::/) | test(/^dynamic_function::/) | test(/^scripts::/)'` → `61 tests run: 61 passed, 1745 skipped`
- `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-11/run-part.sh <story list> <guard list>` → `test262-slice 11 152 291 0 0 152 152 0 0`, `ran 30s`
- `sh docs/plan/slice-11/check.sh ...` → `passed 1137 bound 1137 B 1007 F 130 R 0`, exit 0
- `slot --timeout 30m task clippy`: the first run failed with exit 201 on `type_complexity` in my own case. After a type alias it passed with exit 0.
- `cargo fmt --all --check` → exit 0
- `sh taskfiles/test-main.sh check` → `9 crate(s) with tests, each with one integration-test binary and its tests/main.rs as generated`
- `git grep -n 'not supported before slice 11'`: no hit in `crates/swell/tests` or `crates/test262`.
- Mutant runs, each one full `swell-syntax --lib --test main` run with the file put back after: M1–M6, M9–M12 and M15 exit 100; M8 exit 100; M8b and M14 exit 0. Results are in `adversary-1/mutants-1.out` and `adversary-1/mutants.out`, diffs in `adversary-1/mutants/`.

**Not attacked**
- `import.meta` in the generator, async and async-generator `Function` entries.
- An engine test that `eval('import("a")')` raises `Agent::refusals`. The counting code reads the message kind, and that message did not change.
- `SWELL_FULL_COUNTS=1` stack runs and `test-stack-profiles`.

```findings
- file: crates/syntax/tests/modules.rs
  line: 640
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: No test of the unit asserts the dynamic import hold in the Module goal, so a mutant at parser/expression.rs:1264 that holds it only outside a module stays green and lets a module with import() reach the compiler.
- file: crates/syntax/src/ast.rs
  line: 1829
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping options from Expr::children survives every test of the unit, and early errors inside the second argument of import() would then answer the hold instead of their SyntaxError.
- file: crates/syntax/src/parser/expression.rs
  line: 1305
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Parsing either import() argument with no_in set (lines 1305 and 1307) survives every test of the unit, although the draft's [+In] makes for (import(a in b);;); valid.
- file: crates/syntax/src/parser/expression.rs
  line: 1314
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping self.leave() in import_call leaks one depth level per call and survives every test of the unit; sibling import() calls past the nesting limit then fail.
- file: crates/syntax/src/parser/expression.rs
  line: 1302
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Dropping both enter and leave of import_call survives every test including the stack bound parts, so no test pins that import_call is an entry of the depth counter.
- file: crates/syntax/src/lib.rs
  line: 391
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The comments at lib.rs:391 and sources.rs:1220 say HOLDS is empty, but it has four lines and a hold is now reachable in a Script, eval code and a Function body.
```
