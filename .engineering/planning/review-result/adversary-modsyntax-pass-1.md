---
format: aep.planning-md/3
id: review-result:adversary-modsyntax-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit modsyntax: green, 19 cases, three mutants no test caught, one note'
relations:
- reviews: story:module-syntax-and-early-errors
revision: 1
---
Adversary pass 1 on the unit modsyntax of wave big-3, on impl/modsyntax at 34f8fde6 (the unit's commits 191775ed..34f8fde6), 2026-11-28.
The adversary's own report follows as it was given.

unit: modsyntax
verdict: green
cases: executed 108→127, red 0
origin: introduced 4, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/modsyntax/adversary-1/ (logs, copies of the original files, case sources, plant sources)
needs-coordinator: no

None of my 19 new cases fails on head `34f8fde6`. The four findings are three gaps in the unit's tests and one note for a later story. No blocker.

**Findings**
1. **Mutant survives (namespace re-export).** At `crates/syntax/src/parser/module.rs:796` I changed `ImportName::Namespace => ExportImportName::Namespace` to `AllButDefault`. All 96 `--test main` tests and the unit's 12 `--lib` tests stayed green. My case `adversary_namespace_forms_yield_the_entries_of_the_draft` (lib.rs:670) catches it. Nothing else reaches this line: the namespace forms are held, so no test reads their entries. Origin: introduced.
2. **Mutants survive (`export * as` checks).** At `crates/syntax/src/early.rs:734-735` I removed `well_formed(name)` and `exported_name(name, …)` from the `StarAs` arm. The unit's tests stayed green. Without these lines, `export * as "\uD800" from "m"` and `export * as a from "m"; var a; export { a };` answer `namespace import is not supported before slice 11` instead of their SyntaxError. My cases `adversary_lone_surrogates_in_string_names_are_early_errors` and `adversary_duplicate_export_names_over_every_pair_of_forms` catch them. Origin: introduced.
3. **Mutant survives (legacy octal escape in a specifier).** At `crates/syntax/src/parser/module.rs:144` I removed the legacy-octal arm of `module_string`. The unit's tests stayed green and `import "\07";` then parses. My case `adversary_with_clause_forms` catches it. Origin: introduced.
4. **Note for `story:module-code-compiles` (read, not run).** `Module::scope` leaves out a nameless default declaration:
   - `scope.functions` only lists a function declaration with a name (`crates/syntax/src/scope.rs:401-404`).
   - `scope.lexical` only lists a class with a name (`scope.rs:80-88`).
   - So `export default function () {}` and `export default class {}` are in neither list. The compiler has to bind `*default*` itself, from `ExportDeclaration::DefaultDeclaration`.
   - Origin: introduced (the field `Module::scope` is new).

**Answers per attack point**
1. **Entries.** Every form named in the brief gives the entries the draft gives:
   - Each `export default` kind (named and nameless), the exported destructuring patterns, and the module requests (one per specifier and attribute set, in order of first appearance, attribute order ignored).
   - Attribute order: the pinned draft's WithClauseToAttributes sorts by key, so the code follows the draft, not the story, and the unit is right.
   - Re-exported imported namespace: the pinned draft's ParseModule rewrites it to an indirect entry with the import's [[ImportName]], namespace included, so the unit is right.
   - `export default (function () {})`: the tree has a `DefaultExpression` item holding a nameless function expression, so the compiler can see it needs NamedEvaluation with "default".
2. **Early errors.** Every case behaved as the clauses say, each with an accepted neighbour. Duplicate exported names were tried in seven pairs of forms. Undeclared exports covered the static-block var, the arrow var, the catch parameter, class and function expression names, a label, `for (let …)`, `eval` and `arguments`. Escaped `await` is refused in all three positions. Strict reserved words are refused as import bindings and accepted after `as`. A raw lone surrogate is refused. Also checked: private names at the top level, labels, HTML-like comments, hashbang, the `"\07"` prologue, escaped duplicate attribute keys, a non-string attribute value, `with` on its own line (accepted), `assert` (refused).
3. **Script goal.** `import`/`export` in a function body, in a block and in `parse_eval` answer the grammar message at the right line and column. The lexer's module flag cannot leak: `Parser::new` runs per parse and there is only one lexer per parser.
4. **Holds.**
   - A grammar error or an early error wins over a held construct, before or after it.
   - When two constructs are held, the first one in the source is answered; for these parses that is also the order the parser finds them.
   - `export * as ns` is held as `namespace import`, as the story says.
   - [[HasTLA]] follows "Contains await": set for a nested block, a class computed key and a class heritage. Not set for an `async` arrow or an async function. A static block, a field, and the default parameter of an arrow are errors.
5. **Compiler test after correction 0.**
   - A planted Script held source with nothing held that fails to parse is still caught (`compile.rs:205`: `does not parse`).
   - A planted `module-*` source with nothing held panics with `a module source with nothing held` (`compile.rs:207`). That is the intended state until `module-code-compiles` (order 2); the namespace hold is lifted later, at order 5.
   - No Script source reaches the empty binding name: the flag is set only in `module.rs` and is taken by the declaration's own name.
6. **Limits and budgets.** Costs grow linearly, measured in one pool job (ms at 1k / 10k / 100k):

   | Shape | 1k | 10k | 100k |
   |---|---|---|---|
   | imports | 11 | 121 | 1866 |
   | specifiers in one import | 5 | 56 | 586 |
   | exports of one name (n−1 errors) | 2 | 20 | 216 |
   | attributes | 6 | 62 | 995 |
   | export vars | 12 | 161 | 2056 |

   - The nesting limit holds inside `export const`, `export function` and `export default class`, and 10,000 module items parse.
   - Charges balance, and the parse stops cleanly at every budget.
   - No `unwrap`, `expect`, panic or unchecked index in library code. I read all of `module.rs` and the diffs of `early.rs`, `lib.rs`, the parser files, `lexer.rs` and `error.rs`, and `ast.rs` except its HeapBytes impls. I also searched all 1,524 added non-comment lines.
7. **Tests.** All 17 of the unit's tests were caught by one mutant each, run in three batches; I checked each failure message:
   - Batch A: the `"default"` import name, the duplicate-key error, `.take(1)` on declared names, the import frame name, the lexer's `!self.module`, the Script `export` arm, and `for await` setting the flag.
   - Batch B: the attribute sort, the default local name, the rewrite of imported names, the star list, import name well-formedness, and declaration export names.
   - Batch C: `lexical_base == 0`, the module `await` binding check, strict mode of the checker, and `max_nesting` tripled.
   - The two moved `early-errors` sources check the exact message (`sources.rs:195`).
8. **Diff.** Only `crates/syntax/` and `crates/compiler/tests/compile.rs` changed. No `unsafe`, no `std::`, no new dependency. `sh taskfiles/test-main.sh check` exits 0.

**Cases added (uncommitted)**
- `crates/syntax/tests/modules.rs`, 17 tests:
  - adversary_import_forms_yield_the_entries_of_the_draft
  - adversary_export_forms_yield_the_entries_of_the_draft
  - adversary_export_default_of_each_kind_binds_default
  - adversary_exported_patterns_export_every_bound_name
  - adversary_requests_are_kept_once_in_order_of_first_appearance
  - adversary_duplicate_export_names_over_every_pair_of_forms
  - adversary_exported_bindings_are_declared_at_the_module_level
  - adversary_await_is_no_identifier_anywhere_in_a_module
  - adversary_reserved_words_as_import_bindings_and_export_names
  - adversary_lone_surrogates_in_string_names_are_early_errors
  - adversary_module_top_level_rules
  - adversary_with_clause_forms
  - adversary_import_and_export_where_no_module_item_stands
  - adversary_holds_answer_after_every_error_and_in_source_order
  - adversary_nesting_limit_inside_import_and_export_forms
  - adversary_module_charges_balance
  - adversary_module_parse_stops_cleanly_at_every_budget
- `crates/syntax/src/lib.rs`, module `adversary_tests` (test code only):
  - adversary_namespace_forms_yield_the_entries_of_the_draft
  - adversary_top_level_await_flag_follows_contains
- None runs over 1 s; the slowest is 0.169 s. My cases are not rustfmt-formatted, so `cargo fmt --check` fails while they are in the tree. The timing test (6.6 s) was removed after its run.

**Commands and their result lines**

| Command | Result |
|---|---|
| `cargo nextest run --locked -p swell-syntax --test main` (final) | `113 tests run: 113 passed`, exit 0 |
| `cargo nextest run --locked -p swell-syntax --lib` (final) | `14 tests run: 14 passed`, exit 0 |
| Batch A (`modules::` / `--lib`) | `33 tests run: 16 passed, 17 failed` / `14 tests run: 12 passed, 2 failed` |
| Batch B | `33 tests run: 20 passed, 13 failed` / `14 tests run: 13 passed, 1 failed` |
| Batch C | `33 tests run: 23 passed, 10 failed` / `14 tests run: 14 passed` |
| Batch D (full `--test main` / `--lib`) | `113 tests run: 110 passed, 3 failed` / `14 tests run: 13 passed, 1 failed`; only my cases failed |
| Measurement job (`--run-ignored all --no-capture`) | `34 tests run: 34 passed`; the numbers are in point 6 |
| `slot task clippy` on the head | exit 0, `Finished dev profile … in 14.93s` |
| `cargo fmt --all --check` on the head | exit 0 |
| `sh taskfiles/test-main.sh check` | exit 0 |
| Compiler plant 1 / plant 2 | each `1 test run: 0 passed, 1 failed`, with the messages in point 5 |

Every mutant and plant was put back. `git status --short` shows only ` M crates/syntax/src/lib.rs` and ` M crates/syntax/tests/modules.rs`.

**Not attacked**
- No test262 part run: no finding needed one.
- Interrupt stops: poll was not tested, only budget stops.
- The collect build profile.
- Non-ASCII identifiers.
- `using` declarations: swell does not parse them.
- Module scope analysis beyond reading `scope.rs`.

```findings
- file: crates/syntax/src/parser/module.rs
  line: 796
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Mapping an imported namespace to AllButDefault in a re-export survives every test of the unit; adversary_namespace_forms_yield_the_entries_of_the_draft in lib.rs catches it.
- file: crates/syntax/src/early.rs
  line: 734
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Removing the well-formedness and duplicate-name checks of export star-as survives every test of the unit (the source then answers the namespace-import refusal); adversary_lone_surrogates_in_string_names_are_early_errors and adversary_duplicate_export_names_over_every_pair_of_forms catch it.
- file: crates/syntax/src/parser/module.rs
  line: 144
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Removing the legacy octal escape check of a module specifier survives every test of the unit; adversary_with_clause_forms catches it.
- file: crates/syntax/src/scope.rs
  line: 401
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Module::scope lists no nameless export default function or class, since scope analysis records only named declarations, so story module-code-compiles must bind *default* from the export item itself.
```
