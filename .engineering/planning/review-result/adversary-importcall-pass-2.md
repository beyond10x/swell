---
format: aep.planning-md/3
id: review-result:adversary-importcall-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit importcall: green, 2 cases, 13 mutants caught, two notes'
relations:
- reviews: story:import-call-and-import-meta-syntax
revision: 1
---
Adversary pass 2 on the unit importcall of wave big-3, on impl/importcall at fffefe01 (correction 1, the diff a8f2be9e..fffefe01, and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

unit: importcall
verdict: green
cases: executed 147→148 (swell-syntax --lib --test main), red 0
origin: introduced 2, pre-existing 0
wrote-outside-worktree: <scratch>/wave3/importcall/adversary-2 (logs, probes, mutant script and diffs) | none elsewhere
needs-coordinator: no

All 6 findings of pass 1 are closed. Every mutant I ran on head `fffefe01` fails at least one test. Two new findings, both notes: one comment of the correction overstates where `import.meta` is held, and the depth entry kept under ruling 2 is not needed for the stack bound (no change asked).

**New findings**
1. **The new comment says `import.meta` is held where it never is.** `crates/syntax/src/lib.rs:391-393` says a Script, eval code and a `Function` body can hold `import.meta`. In those three, `import.meta` always answers `import.meta outside a module` (my probes and `import_meta_in_every_dynamic_function_is_a_syntax_error`). The hold call does set the parser's `held` field, but it is never the answer. Only `dynamic import` is answered as a hold there, which is what the `sources.rs:1220` comment says, so that one is true. Origin: introduced (correction 1). Severity note.
2. **The seventh depth entry is not needed for the stack bound.** My probe found the smallest thread stack that holds 1,000 and 3,000 levels, dev profile, inside a pool job. One level of `import(` uses 1,008 bytes, the same in the second position; one level of `f(` uses 864.
   - Per counted entry that is 1,008/7 = 144 and 864/6 = 144 bytes. Without `import_call`'s entry (M14) it would be 1,008/6 = 168, still under `STACK_BYTES_PER_LEVEL` = 224.
   - So the entry only charges `import(` at the same rate as a call. That is why `import(` admits 12 levels at limit 100 and `f(` 14. The stack test has no per-kind measure of its own; it only checks that each kind fits.
   - Origin: introduced. Severity note; no change needed.

**Pass 1 findings**
1. Hold of `import()` in a module (M15): closed. It fails `import_call_and_import_meta_grammar_in_both_goals` and `the_first_hold_of_a_module_is_answered`.
2. `options` dropped from the walk (M9): closed. It fails `early_errors_inside_either_argument_are_reported` and `eval_code_errors_win_over_the_held_import_call`.
3. `[+In]` of the two arguments (M10, M11): closed. Each fails `import_call_and_import_meta_grammar_in_both_goals`.
4. `leave` dropped (M12): closed. It fails `import_calls_give_back_their_nesting_levels`.
5. `enter` and `leave` dropped (M14): closed. It fails `import_call_nesting_is_refused_at_its_depth` and my `adversary2_mixed_nest_is_refused_at_the_summed_depth`.
6. Stale comments: `sources.rs` is closed. `lib.rs` is reworded but overstates `import.meta` (new finding 1).

**What I checked**
- **The takeover of my 5 cases:** I renamed my pass 1 file the way the unit did and diffed it against the head. Bodies, sources and assertions are identical; nothing was weakened or dropped.
- **Ruling 2's count:**
  - It matches the code: `enter` is called in `assignment`, `binary`, `unary`, `left_hand_side`, `member_or_new`, `primary` and `import_call`, 7 per `import(` level. A `f(` level enters 6: `call_rest` and `arguments` instead of `member_or_new` and `primary`, which have left by then.
  - A nest is refused when the depth passes the limit (`depth > max`, `parser/mod.rs:613`).
  - My mixed nests at limit 100 are refused exactly where 11 + 7 per `import(` + 6 per `f(` passes 100: 15 nests, alternating in both orders and both argument positions, plus prefix mixes that reach 96 to 102.
- **Mutants of the four dynamic-function entries**, each caught by `import_meta_in_every_dynamic_function_is_a_syntax_error`:
  - M16 lets `import.meta` through where `yields` is set (the generator entries);
  - M17 does the same where `awaits` is set (the async entries);
  - M18 sets `module` on all three parses of the `Async` entry.
- **Mutants of `import_meta` and `import_call_after_new`**, each caught by a test of the head:
  - M19 reports "outside a module" at the token after `meta` instead of at `import`: caught by the grammar test;
  - M20 drops the check that the word after the dot is `meta`: caught by `new_import_and_bare_import_are_syntax_errors`;
  - M21 makes `new import.meta` an "import call after new": caught by the grammar test;
  - M22 tests for `.` instead of `(` after `new import`: caught by 4 tests, including two in `sources::`.
- **Engine, my probe in `eval.rs`:**
  - `eval`, indirect `eval`, `Function` and `new Function` with a held `import()` each throw a `SyntaxError` the script catches. The message starts with `dynamic import is not supported before slice 11`, and each one adds exactly one to `refusals()` (1 to 4).
  - `import.meta` in `eval` and in a `Function` body or parameters throws `SyntaxError` `import.meta outside a module` and counts no refusal.
  - `eval('import("a"); let x; let x;')` throws the duplicate-declaration error and counts none.
- **Source diff:** `git diff --stat a8f2be9e..fffefe01 -- crates/syntax/src` shows only `lib.rs`, and it is a comment.

**Cases added** (uncommitted):
- `crates/syntax/tests/import_call.rs`: `adversary2_mixed_nest_is_refused_at_the_summed_depth` (0.022 s)
- `crates/swell/tests/eval.rs`: `adversary2_held_import_call_met_by_eval_counts_one_refusal` (0.070 s)

**Commands and results**
- `cargo nextest run --locked -p swell-syntax --lib --test main` → `148 tests run: 148 passed, 0 skipped`, exit 0. That is the unit's 147 plus my 1.
- `cargo nextest run --locked -p swell-compiler` → `25 tests run: 25 passed, 0 skipped`
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main -E 'test(/adversary2_/)'` → `1 test run: 1 passed, 1806 skipped`
- Stack probe (temporary test, removed after the run) → `"import(" least [1021824, 3037824] bytes per nesting 1008.0`, `"import(0, "` the same, `"f(" least [877824, 2605824] bytes per nesting 864.0`
- Mutants M9–M12, M14–M22, one pool job each, file put back after each → all exit 100. Results in `adversary-2/mutants.out`, diffs in `adversary-2/mutants/`. `git status --short` afterwards lists only my two test files.
- `slot --timeout 30m task clippy` → `Finished dev profile [unoptimized] target(s) in 16.52s`, exit 0
- `cargo fmt --all --check` → exit 0
- `sh taskfiles/test-main.sh check` → `9 crate(s) with tests, each with one integration-test binary and its tests/main.rs as generated`
- `git diff --stat -- 'crates/*/src'` → empty

**Not attacked**
- No part run, as the order says: no parser code changed since pass 1.
- No `SWELL_FULL_COUNTS=1` stack run.
- I did not measure the stack frames in the release or `stack-debug` profiles.

```findings
- file: crates/syntax/src/lib.rs
  line: 391
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The reworded comment of parse_eval_with says a Script, eval code and a Function body can hold import.meta, but there import.meta always answers the SyntaxError import.meta outside a module and only dynamic import is answered as a hold.
- file: crates/syntax/src/parser/expression.rs
  line: 1302
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The depth entry of import_call is not needed for the stack bound (a level of import( uses 1008 bytes, 168 per entry without it against 224 allowed, while f( uses 864) and only charges import( at the rate of a call, admitting 12 levels at limit 100 against 14; no change needed.
```
