---
format: aep.planning-md/3
id: review-result:adversary-usingsyn-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit usingsyn: no defect; four mutants passed the tests, one dead field; corrected'
relations:
- reviews: story:using-declarations-syntax-and-early-errors
revision: 1
---
Adversary pass 1 on the unit usingsyn of wave big-4, on impl/usingsyn at 84333735 (before the correction 1a01c837), 2026-11-30.
The adversary's own report follows as it was given.

unit: usingsyn (`using` and `await using` parser), branch `impl/usingsyn` at `84333735`, base `45981326`
verdict: green. I found no defect in the unit's code. The unit's own tests miss four mutants, and my files catch all four.
cases: executed 149→161 (`swell-syntax`; `swell-compiler` 57→57; 47 `language_scripts_answer_their_expected_outcome` parts passed), red 0
origin: introduced 7 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/usingsyn/adversary-1/` (logs, `run.sh`, `mutants.sh`, `orig/` copies of the two mutated files)
needs-coordinator: none

**1. Diff stat (`git --no-pager diff --stat`)**
```
 crates/syntax/tests/main.rs | 2 ++
 1 file changed, 2 insertions(+)
```
`crates/syntax/tests/main.rs` is the generated file. It gained `mod adversary_using;` and `mod adversary_using_more;` in the generator's byte order. Every other change is an untracked `adversary_*` file. `git diff --quiet -- crates/syntax/src crates/compiler/src` is clean. After each mutant I put `statement.rs` and `mod.rs` back and checked them with `cmp`. No implementation file differs from the head.

**2. Cases added (all green on the head)**
- `crates/syntax/tests/adversary_using.rs`, 6 tests:
  - `adversary_every_place_holds`: every place the grammar allows a declaration is held, and every `case` clause cleans up its `direct` state.
  - `adversary_script_top`: the script top level.
  - `adversary_other_entries`: strict code, eval, `Function` and `AsyncFunction` bodies, and modules.
  - `adversary_names_and_goals`: about 190 sources, covering `using` and `await` as names, `/` and template tokens after `using` or `of`, and the early errors.
  - `adversary_early_errors`: redeclarations, statement-body places, and `await using` outside async.
  - `adversary_second_peeked_token_is_credited`: a ledger that refuses each charge in turn, with a long name, string, template, BigInt or regexp as the second peeked token, through script, module and eval. Everything credited back (`held == 0`), and charged equals capacity on success.
- `crates/syntax/tests/adversary_using_more.rs`, 6 tests:
  - Exact hold messages and line:column positions.
  - Strict-mode binding names.
  - U+2028, U+2029, CR, and a comment holding a line terminator.
  - `{ using {} = null; }` and similar pattern cases with exact messages.
  - `for` heads with `using using`, an escaped `of`, and a `var` conflicting with a head name.
  - Module entries.
- `crates/syntax/tests/sources/early-errors/adversary_await-using-escaped.js` and `adversary_await-using-for-head-outside-async.js`.
- `crates/swell/tests/language/adversary_using-is-refused-in-eval-and-function.js`: ten `eval` / `Function` / `AsyncFunction` / `GeneratorFunction` sources, all throwing SyntaxError (`S,S,S,S,S,S,S,S,S,S`).

Red output of a case run alone: none exists, because no case was red on the head. The first runs went red only on my own wrong expectations, which I corrected:
- `await /*\n*/ using x` is two names on a line.
- `for (using of of [])` is `of[]`, an error.
- `-->` is a refusal of slice 18.
- Duplicate-lexical message wording.
- `for (using of instanceof o;;)` is an error.

I found no source that gets past the hold, no leak of `direct`, no wrong lexing of the second token, and no counter that fails to return.

**3. Runs, after the cases existed**
- `cargo nextest run --locked -p swell-syntax --no-fail-fast -E 'test(/adversary_|early_error_sources/)'` ran first. The only red was my duplicate-lexical message, then fixed.
- Final `cargo nextest run --locked -p swell-syntax`: `161 tests run: 161 passed, 0 skipped` in 19.7 s, exit 0. My slowest test took 0.051 s.
- `cargo nextest run --locked -p swell-compiler`: `57 tests run: 57 passed`, exit 0.
- `cargo nextest run --locked -p swell --no-fail-fast -E 'test(/language_scripts_answer_their_expected_outcome/)'`: `47 tests run: 47 passed, 2504 skipped`, exit 0, job ran 34 s.
- Mutants, each run through the full `swell-syntax` suite (the `Direct::ScriptTop` arm, the `await_at_top_level` call and `peeked_second.take()` were each planted whole):

| Mutant | Unit's own tests | Caught by |
|---|---|---|
| 1 `starts_using_binding` without the newline test | caught | unit and mine |
| 2 `is_using_after_await` without `escaped` | **survives** | my `adversary_await-using-escaped.js` and `adversary_names_and_goals` |
| 3 `using_head_declares` takes `of` before any token | caught | unit and mine |
| 4 for-in refusal removed | caught | unit and mine |
| 5 `Direct::ScriptTop` arm removed | caught | unit and mine |
| 6 `await_at_top_level` call removed | **survives** | nothing can catch it (finding 5) |
| 7 `peeked_second.take()` replaced by `None` | caught | unit and mine |
| 8 `Direct::Case` set removed | caught | unit and mine |
| 9 pattern refusal removed | caught | unit and mine |
| 10 await-outside-async check removed (statement) | caught | unit and mine |
| 11 await-outside-async check removed (`for` head) | **survives** | my `adversary_await-using-for-head-outside-async.js` |
| 12 and 13 hold calls removed | caught | unit and mine |
| 14 `{` removed from `starts_using_binding` | **survives** | my `adversary_pattern_after_using` |
| 17 escaped test of `of` removed | **survives** | my `adversary_for_heads` |

**4. Findings.** All cover tree `84333735`. I found nothing that reaches a compiled `using` declaration, so none is a blocker.
1. `statement.rs:90`, mutant, introduced, note. Dropping the `escaped` test of `await us\u0069ng x` leaves the unit's 149 tests green. What reaches it: nothing in a test. My source file `early-errors/adversary_await-using-escaped.js` fails the mutant.
2. `statement.rs:1020`, mutant, introduced, warning. With the `for`-head check for `await using` outside async removed, `function f(){ for (await using a of []) ; }` becomes a hold instead of an error. The unit has only the statement form. My source file `early-errors/adversary_await-using-for-head-outside-async.js` fails the mutant.
3. `statement.rs:80`, mutant, introduced, note. Without `{` as a start, `{ using {} = null; }` still ends in a SyntaxError ("unexpected token") but loses the message "a using declaration cannot bind a pattern". The unit only tests `[]` after a first binding. `adversary_pattern_after_using` pins the messages for `using {}`, `for (using {} ...)` and `await using {}`.
4. `statement.rs:1038`, mutant, introduced, note. Without the `escaped` test of `of`, `for (using \u006ff of []) ;` becomes an error instead of a hold. `adversary_for_heads` pins it.
5. `statement.rs:609` and `:938`, mutant, introduced, note, INFEASIBLE. The [[HasTLA]] call `await_at_top_level` cannot be observed. A module with `await using` is always refused by the hold, so `Module::top_level_await` is never readable. The run story that lifts the hold needs a test that reads it. The `for await` call at `:938` is in the same state.
6. `parser/mod.rs:104`, judgement, introduced, note. The field `script_body` is written and restored in `body` (`statement.rs:152,165`) and never read. Only the local `script` is used. The field and its save and restore can go.
7. `crates/syntax/tests/sources/held/`, judgement, introduced, note. No held source starts with `module-`, so the hold through `parse_module` has no source file. The module path of the hold is tested only by my `adversary_module_entries` and by `adversary_second_peeked_token_is_credited`.

**5. Attacked and could not break**
- Item 1: 50 sources, in a function, arrow, block, static block, method, generator, async function, `for` head, for-of head, `for await` head, module top, module block, `Function()` bodies, `eval` and a `switch` inside a block. All end in the hold. The engine path is confirmed by the language script.
- Item 2: `case 0:` with no statement, `case 0: default:`, a function or class item then `using` in a block, `f(); using x` in a clause, a nested `switch`, and a closure inside a clause. All correct. ScriptTop after a prologue, `{}`, a function or `;` is refused; blocks and functions are allowed; eval is refused and a `Function` body is allowed; a module top is allowed.
- Item 3: `/` and `/'/` regexps after `using of`, `await using` followed by `/`, template tokens, EOF and lexer-error third tokens, and `<!--` / `-->` (the `-->` case is the existing slice-18 refusal). All correct.
- Item 4: refusing each charge in turn for 31 sources through script, module and eval. The counter always returned.
- Item 5: all 22 name forms from the brief parse as `ok`.
- Item 6: every early error in the brief has the expected message. `{ using [] = null; }` is a SyntaxError ("unexpected token") and `{ using [x] = null; }` is a valid element assignment.
- Exact hold message and position for `using` / `await using` order, a hold followed by an early error, and a hold followed by a grammar error.
- Mutant 11 on the `for` head came from my own list; the `rescan_template` drop of `peeked_second` is unreachable (a template-ending `}` cannot follow a statement-start `await using`), so no test can reach it. I did not run that mutant.

**6. Paths written outside the worktree**
`<scratch>/wave4/usingsyn/adversary-1/` holds `run1.log`, `run2.log`, `run3.log`, `syntax-full.log`, `syntax-final.log`, `compiler-full.log`, `language.log`, `mutant-*.log` and `mutant-*.full`, `mutants.out`, `mutants2.out`, `mutants.done`, `run.sh`, `mutants.sh` and `orig/{statement.rs,mod.rs}`.

```findings
- file: crates/syntax/src/parser/statement.rs
  line: 90
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the escaped test of is_using_after_await leaves all 149 tests of the unit green; adversary_await-using-escaped.js and adversary_names_and_goals fail the mutant.
- file: crates/syntax/src/parser/statement.rs
  line: 1020
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Removing the await-outside-async refusal in the for head leaves the unit's tests green, so for (await using a of []) in a non-async function turns from an error into a hold; adversary_await-using-for-head-outside-async.js fails the mutant.
- file: crates/syntax/src/parser/statement.rs
  line: 80
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Removing the brace from starts_using_binding changes the message of using {} from 'cannot bind a pattern' to 'unexpected token' with the unit's tests green; adversary_pattern_after_using pins the messages.
- file: crates/syntax/src/parser/statement.rs
  line: 1038
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Removing the escaped test of of in using_head_declares leaves the unit's tests green, so for (using \u006ff of []) turns from a hold into an error; adversary_for_heads pins it.
- file: crates/syntax/src/parser/statement.rs
  line: 609
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The await_at_top_level call for await using (and the for await call at line 938) cannot be tested while the hold stands, because a module with await using is always refused and Module::top_level_await is never readable, so the run story must add the test.
- file: crates/syntax/src/parser/mod.rs
  line: 104
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The field script_body is saved and restored in body and never read (only the local script is used), so the field and its save and restore are dead state.
- file: crates/syntax/tests/sources/held
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: No held source starts with module-, so the hold through parse_module has no source file and only the adversary module cases exercise it.
```
