---
format: aep.planning-md/3
id: review-result:adversary-htmlcomm-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit htmlcomm: one blocker in a test of the conformance target; two mutants passed the tests; corrected'
relations:
- reviews: story:annexb-html-like-comments
revision: 1
---
Adversary pass 1 on the unit htmlcomm of wave big-4, on impl/htmlcomm at ce904924 (before the correction a618e4d9), 2026-11-30.
The adversary's own report follows as it was given.

unit: htmlcomm (story annexb-html-like-comments), branch `impl/htmlcomm` at `ce904924` (base `c4a79e4a`); the lexer file is byte-identical to the original after every mutant run
verdict: NEEDS-CHANGE
cases: executed syntax 151→162, swell unit filter 102→106 (+2 language scripts that run inside the existing `language::` parts), red 1 on the unmutated tree (the existing ess test below; none of my own cases is red there)
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 20 paths, all in `<scratch>/wave4/htmlcomm/adversary-1/` (part 6)
needs-coordinator: the `conformance/ess` fix (finding 1) is outside the story's writes list; the known-red `parts::the_count_from_parts…` is unchanged

**1. `git --no-pager diff --stat`** (test files only; no implementation file in the diff; the two `main.rs` hunks are the output of `sh taskfiles/test-main.sh write`)
```
 crates/swell/tests/main.rs  | 2 ++
 crates/syntax/tests/main.rs | 1 +
 2 files changed, 3 insertions(+)
```
Untracked, all mine: `crates/syntax/tests/adversary_html_comments.rs`, `crates/swell/tests/adversary_html_comments.rs`, `crates/swell/tests/language/adversary_html_comment_values.js`, `crates/swell/tests/language/adversary_html_comment_dynamic.js`. The `main.rs` changes only add the `mod adversary_html_comments;` lines. They go away with my files, or `task test-main` regenerates them.

**2. Cases added**
- Syntax, `adversary_html_comments.rs`: 11 tests.
  - Open and close comment grammar tables of about 75 sources, including ASI, `\r\n`, U+2028/9, hashbang, `/*\n*/` forms, `--->`, `-- >`, `<!-`, and `<!--` at end of input.
  - Re-scan of a regexp or template at position 0 and inside a template substitution.
  - `eval` in both modes.
  - `Function` parts: `Function("-->","")` is refused, `Function("a /*","*/ --> b")` is refused, `Function("\n-->","")` and `Function("a","-->")` are accepted.
  - The Module goal: errors for each source, and the AST of `a <!-- b` is a Binary in a module and an Identifier in a script.
  - Error line and column after comment lines (CRLF, U+2028/9, lone CR).
  - Poll count of a comment line equals that of a `//` line of the same length (100k units and 40,000 short lines).
  - Every one of the polls of a comment-heavy source stopped in turn ends in `Stopped(Interrupted)`.
  - A 1 MiB comment line.
- Swell, `adversary_html_comments.rs`: 4 tests. A step-budget sweep (12 limits × 5 openers) gives the same outcome as `//` and never an `EngineFault`. A second test checks the sweep reaches both ends (StepBudget at 1 step, Normal at the default). A memory-budget sweep and an `eval`-text sweep follow. The step sweep takes 2.2 s in the default mode and 2.1 s in the collect mode. The others take 0.5 s or less.
- Language scripts: `adversary_html_comment_values.js` covers `x = 1 <!-- 2`, `return <!-- x\n 1`, a call across a comment, `y\n--> y = 99`, `z /* a */ --> 0` as `z-- > 0`, `u /*\n*/ --> y`, `s <<!-- t`, a template substitution, and `<!--` inside a regexp, a string and `/* */`. `adversary_html_comment_dynamic.js` covers `eval`, `(0,eval)` and `Function` at position 0. Both run in strict and sloppy.
- My first run (`run1.log`) was red in 5 tests, all from wrong expectations of mine (`x /* a */ --> 0` is `x-- > 0`, `x <! -- c` is `x < !--c`, and similar). I corrected them; they are not findings.

Red output captured when the case was written:
- The existing ess test, run alone, fails on `ce904924`:
  ```
  FAIL swell-conformance target::tests::a_construct_the_parser_refuses_until_a_later_slice_is_unsupported_not_parse_failed
  panicked at src/target.rs:2210:9:  Ok(("parsed", None))
  ```
- Mutant m4a (the comment also eats its line terminator), unit's swell filter:
  ```
  FAIL language::language_scripts_answer_their_expected_outcome_part_3
  adversary_html_comment_values.js (sloppy): … found Errors(["unexpected token log (3:18)"])
  ```
- Mutant m5 (`self.tick()?` removed from the comment loop):
  ```
  FAIL adversary_a_comment_line_is_polled_as_a_slash_comment_is
  FAIL adversary_every_poll_of_a_comment_line_can_stop_the_parse
  ```

**3. Suite runs after my cases existed** (logs `final-*.log`)
- `cargo nextest run --locked -p swell-syntax --no-fail-fast` → `162 tests run: 162 passed`, exit 0.
- `cargo nextest run --locked -p swell --test main --no-fail-fast -E '<unit filter> | test(/adversary_/)'` → `106 tests run: 106 passed`, exit 0.
- The same with `--features collect-every-safe-point` (default profile, not the `collect` profile) → `106 passed`, exit 0.
- `cargo nextest run --locked -p swell-test262 --no-fail-fast` → `87 tests run: 86 passed, 1 failed`, exit 100. The one failure is the known `parts::the_count_from_parts_of_the_refused_tree_prints_what_the_whole_run_prints`.
- `cargo nextest run --locked --manifest-path conformance/ess/Cargo.toml --profile default --config-file .config/nextest.toml a_construct_the_parser_refuses` → `1 test run: 0 passed, 1 failed`, exit 100. I ran this without the gate's `RUSTFLAGS="-D warnings"`.
- Mutants, run over all of `swell-syntax` (162 tests). Each row lists which of the unit's tests and which of mine went red.

| Mutant | Unit's tests | Mine |
|---|---|---|
| m1 `!self.module` removed | 3 red | 1 red |
| m2 `<!--` only at line start | 4 red | 4 red |
| m3 `-->` after any token | 2 red | 4 red |
| m4a comment eats its line terminator | 0 red | 2 red (syntax) |
| m4b comment ends one unit early | 4 red | 8 red |
| m5 `tick` removed | 0 red | 2 red |
| m6 `at_start` always true | 2 red | 4 red |
| m7 `at_start` always false | 1 red | 4 red |

- m4a and m5 also survive the unit's swell filter (`mutant2-*.log`: m4a red only in my language script, m5 all green).

**4. Findings**

1. `conformance/ess/src/target.rs:2209`, introduced, `NEEDS-CHANGE`, blocker. The test `a_construct_the_parser_refuses_until_a_later_slice_…` still parses `<!-- an HTML-like comment, Annex B` and expects the refusal "HTML-like comment is not supported before slice 18"; the source now parses (red output above). What reaches it: `task conform-engine` runs `cargo nextest` on `conformance/ess/Cargo.toml`, and `conform-engine` is in `GATE_NEXTEST_STEPS` (`taskfiles/nextest.yml:29`), so the gate step fails. The story's writes list and acceptance commands never run this separate workspace. Fix: change the source to `if (a) function f() {}` and the expected text to "function declaration as an if clause is not supported before slice 18".
2. `crates/syntax/src/lexer.rs:329` (the `self.tick()?` in the comment loop), introduced, `NEEDS-CHANGE`, warning. Removing it leaves every syntax test and every test of the unit's swell filter green (m5). The rules require one test to go red when a step charge is removed. Without the tick the whole comment line is polled once instead of once per 4,096 units. My two syntax poll cases go red; the unit should take them or write its own.
3. `crates/syntax/src/lexer.rs:331`, introduced, `NEEDS-CHANGE`, warning. If the comment also consumed its line terminator, ASI over a comment line would be lost, and no unit test notices (m4a). The unit's sources use only `;`-ended lines (`x = 1; <!-- c\ny = 2;`). Missing: a source where ASI depends on the comment's line terminator, such as `x <!-- c\ny`, `return <!-- x\n 1`, or `x\n--> c\ny`. My `adversary_open_comment_cases` and `adversary_html_comment_values.js` cover it.
4. `crates/test262/tests/run.rs:372`, introduced, `CONFIRMED`, note. The moved fixtures and tests lost their strict half; the fixtures are `noStrict`, now one run each. No refusal that strict code reaches is left. The three remaining refusals are non-strict only: `parser/statement.rs:211`, `:217` and `:913` (`for (var i = 0 in {})` in strict code is an early error, not a refusal), and `HOLDS` is empty. The story that removes the last refusal must replace these tests.

**5. Attacked and not broken**
- Every grammar case of the brief gave the expected result, in `<!--`, `-->`, ASI and error-kind form.
- Re-scan of a regexp or template at position 0 and after comment lines.
- `at_start` for `eval`, `Function` params, `Function` body (a leading LF is always supplied), and `Function("-->","")` (accepted alone, refused in the whole parse, as test262 `createdynfn-no-line-terminator-…-params` requires).
- The Module goal: errors, or the expression the source spells.
- Error line and column after comment lines in all line-terminator forms.
- Poll equality with `//` for long and short lines; budget sweeps (no fault); a 1 MiB line.
- Mutants m1, m2, m3, m4b, m6 and m7 are caught by the unit's own tests.
- The unit's moved tests still pass in both modes.

**6. Paths written outside the worktree**

All under `<scratch>/wave4/htmlcomm/adversary-1/`:
- Mutant tooling: `head.txt`, `mid.txt`, `tail.txt`, `lexer.rs.orig`, `mutate.sh`, `runmutant.sh`, `runmutant2.sh`, `runall.sh`, `runall.done`, `final.sh`, `final.done`.
- Logs: `run1.log` to `run5.log`, `mutant-m1.log`, `mutant-m2.log`, `mutant-m3.log`, `mutant-m4a.log`, `mutant-m4b.log`, `mutant-m5.log`, `mutant-m6.log`, `mutant-m7.log`, `mutant2-m4a.log`, `mutant2-m5.log`, `final-syntax.log`, `final-swell.log`, `final-swell-collect.log`, `final-t262.log`, `ess.log`.
- Inside the worktree and ignored by git: `conformance/ess/target/` from the ess build.

```findings
- file: conformance/ess/src/target.rs
  line: 2209
  category: contract-drift
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the test a_construct_the_parser_refuses_until_a_later_slice_is_unsupported_not_parse_failed still expects the refusal of `<!--` and fails with Ok(("parsed", None)); the gate step conform-engine runs it and the story neither writes nor runs conformance/ess'
- file: crates/syntax/src/lexer.rs
  line: 329
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: removing self.tick()? from the HTML comment loop keeps every syntax test and every test of the unit's swell filter green, so no test goes red when the per-code-unit charge of a comment line is removed
- file: crates/syntax/src/lexer.rs
  line: 331
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a comment that also eats its line terminator (lost ASI after a comment line) survives the unit's tests, whose sources all end the statement before the comment line; no case has ASI that depends on the comment's line terminator
- file: crates/test262/tests/run.rs
  line: 372
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the moved refusal tests and fixtures lost their strict half and no refusal reachable from strict code is left (the three remaining refusals are non-strict only), so the story that removes the last refusal must replace them
```
