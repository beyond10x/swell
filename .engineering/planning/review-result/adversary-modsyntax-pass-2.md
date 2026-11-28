---
format: aep.planning-md/3
id: review-result:adversary-modsyntax-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit modsyntax: green, 7 cases, four mutants behind the holds, three notes on the module''s scope'
relations:
- reviews: story:module-syntax-and-early-errors
revision: 1
---
Adversary pass 2 on the unit modsyntax of wave big-3, on impl/modsyntax at d35d8ea7 (correction 1, the diff 34f8fde6..d35d8ea7, and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

unit: modsyntax
verdict: green
cases: executed 127→134, red 0
origin: introduced 7, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/modsyntax/adversary-2/ (logs, copies of the head and of my cases, case sources)
needs-coordinator: no

No blocker on head `d35d8ea7`. The correction took my 19 cases without dropping or loosening anything, and the part run reads exactly what the unit read. All 7 new cases pass on the head. The 7 findings are 4 mutants that no committed test catches (each now caught by one of my cases) and 3 places where `Module::scope` differs from the draft. `module-code-compiles` can mend all three from the tree as it stands, so none needs a change in `crates/syntax/`.

**1. The correction**
- **Only test code.** `git diff 34f8fde6..d35d8ea7` has two hunks in `crates/syntax/src/parser/module.rs`, both inside the `#[cfg(test)] mod tests` that starts at line 808: the `use` lines at line 807 and the two cases at line 833. The other hunk is in `crates/syntax/tests/modules.rs`. No hunk is outside test code.
- **Against my copies.**
  - I renamed my copy the way the unit did: `adversary_` dropped, `messages_of`, `units_with`, `HoldingLedger`, `CHARGED_SOURCES`.
  - I then took out whitespace, commas and comment lines from both sides and compared what was left. `diff` prints nothing.
  - The two library cases match line for line.
  - So no assertion was dropped or loosened, and no table row was left out.
- **My three mutants, planted again (one pool job each, file put back each time):**

  | Mutant | Result | Failing test |
  |---|---|---|
  | `module.rs:796` changed to `AllButDefault` | `127 tests run: 126 passed, 1 failed` | `parser::module::tests::namespace_forms_yield_the_entries_of_the_draft` |
  | `module.rs:144` removed | `126 passed, 1 failed` | `modules::with_clause_forms` |
  | `early.rs:734-735` removed | `125 passed, 2 failed` | `modules::duplicate_export_names_over_every_pair_of_forms`, `modules::lone_surrogates_in_string_names_are_early_errors` |

  These are the tests the unit's report names.

**2. What pass 1 did not attack**
- **Escaped and non-ASCII names.** All pass. The duplicate-export and undeclared-export checks compare names after the escapes are read:
  - `\u0062` against `b`, `\u{62}` against `"b"`, `\u0064efault` against `export default`;
  - `é` against `"\u00e9"`, and the astral `𐊧` against `"\uD800\uDEA7"`;
  - a decomposed string is a different name;
  - attribute keys `é` and `"\u00e9"` are equal.

  Entries carry the read name. An identifier that is a reserved word only after its escape is refused where a binding or a local binding stands (`\u0069f`, `n\u0065w`, `\u0061wait`, `yi\u0065ld`, `l\u0065t`, `st\u0061tic`, `\u0065num`, `n\u0075ll`, a namespace binding). It is admitted as an imported name, after `as` in an export, and in `export … from`.
- **Stops.** I followed the Script goal's ledger test (`ledger.rs`: `Counting`, `interrupt_at`) with a ledger of my own and used it on 7 large modules. One module per form (imports with attributes, named exports, re-exports, star exports, declarations with a nameless default class), one with early errors, one with held constructs.
  - An interrupt at every poll, from the first to the last, gives `Failure::Stopped(Interrupted)` with nothing held and no panic. This covers polls in the lexer, the early-error pass, the entries and the scope analysis, since every poll is tried. One poll past the last gives the unstopped answer.
  - Budget stops at 20 limits per module end with `Stopped(OverBudget)` and nothing held; when the parse finishes, what is held equals `Module::charged`.
- **`Module::scope` (read and run).** In 20 sources, the draft's VarDeclaredNames, LexicallyDeclaredNames and functions to instantiate came out right every time once three corrections were made from the tree: drop the top-level function names from the var names, add the import entries' local names, and add `*default*` taken from the export items. Uncorrected, the scope differs from the draft in three places (findings 5 to 7). The compiler can correct each from the tree.
- **The held forms.** No committed test reaches a `Module` built from a held source, so these properties were unheld:
  - `top_level_await` once the hold is lifted;
  - the attributes of the request of `export * as`;
  - the spans of the three forms;
  - the position of the held refusal: the existing tests compare only the message.

  My two library cases rebuild the module the way lifting a hold leaves it: they set `held` to `None` and call `crate::analyse_parsed_module`. They catch 4 new mutants, run in two jobs, and all 127 committed tests stayed green under each:
  - L1: `lib.rs:305` set to `false`;
  - L2: `module.rs:339` drops the `with` clause of `export * as`;
  - L3: `module.rs:221` holds at `declaration.span` instead of the `*`;
  - L4: `statement.rs:774` holds after the `await` token.

**3. Part run**
- `test262-slice 11 3 6 0 0 3 3 0 0`, `test262-refused 0`, job exit 0.
- `check.sh` printed `passed 988 bound 988 B 986 F 2 R 0`, exit 0, the same as the unit.
- The 2 cases under `F` are `test/language/global-code/export.js` and `import.js`. `F` counts the list's cases that did not pass on the base. There both failed on the refusal (`parse: refused: SyntaxError: export declaration is not supported before slice 11 (21:1)`, and the same for `import`). On this head they do not fail any more: all 4 runs pass with `SyntaxError: export|import declaration outside the top level of a module` (lines 21 and 22, column 1), so `R 0`.

**Cases added (uncommitted)**
- `crates/syntax/tests/modules.rs`:
  - adversary_escaped_and_non_ascii_names_compare_by_string_value
  - adversary_escaped_reserved_words_in_each_specifier_position
  - adversary_an_interrupt_at_every_poll_ends_a_module_parse_with_the_stop (0.911 s)
  - adversary_a_budget_stop_ends_a_large_module_parse_with_the_stop (0.780 s)
  - adversary_module_scope_against_the_draft_lists
- Test module of `crates/syntax/src/parser/module.rs`:
  - adversary_held_forms_answer_their_module_once_lifted
  - adversary_held_refusals_stand_at_the_first_token
- None runs over 1 s.

**Commands and result lines**
- `cargo nextest run --locked -p swell-syntax --lib --test main` with my cases: `134 tests run: 134 passed`, exit 0.
- The mutants of point 1, and L1–L4 together then L1+L4: each `134 tests run: 132 passed, 2 failed`, only my two library cases failing.
- The part run and `check.sh` as quoted in point 3.
- `git status --short` at the end: ` M crates/syntax/src/parser/module.rs`, ` M crates/syntax/tests/modules.rs`.

**Not attacked:** the collect build profile; rustfmt of my uncommitted cases; `using` declarations (swell does not parse them).

```findings
- file: crates/syntax/src/lib.rs
  line: 305
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Setting Module::top_level_await to false survives every committed test, since every top-level await source is held and never reaches a Module; adversary_held_forms_answer_their_module_once_lifted catches it.
- file: crates/syntax/src/parser/module.rs
  line: 339
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the with clause of export star-as survives every committed test; adversary_held_forms_answer_their_module_once_lifted catches it through the request's attributes.
- file: crates/syntax/src/parser/module.rs
  line: 221
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Holding a namespace import at the start of the declaration instead of its star survives every committed test, which compare the held message only; adversary_held_refusals_stand_at_the_first_token catches it.
- file: crates/syntax/src/parser/statement.rs
  line: 774
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Holding a top-level for await after its await token survives every committed test; adversary_held_refusals_stand_at_the_first_token catches it.
- file: crates/syntax/src/scope.rs
  line: 401
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Module::scope lists top-level function declarations of a module among var_names where the draft makes them lexically declared, which module-code-compiles can mend from the body's function declarations with no change in crates/syntax.
- file: crates/syntax/src/lib.rs
  line: 296
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Module::scope holds no import binding because scope analysis reads only Module::body, so module-code-compiles must take the import bindings from import_entries, which the tree has.
- file: crates/syntax/src/scope.rs
  line: 80
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Module::scope has no *default* binding for export default of an expression or a nameless class and no nameless default function to instantiate, so module-code-compiles must make them from the DefaultExpression and DefaultDeclaration items, which the tree has.
```
