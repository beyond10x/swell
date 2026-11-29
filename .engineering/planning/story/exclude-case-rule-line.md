---
format: aep.planning-md/3
id: story:exclude-case-rule-line
kind: story
status: draft
title: 'The swell-slices block can exclude one case: the line exclude-case <path> <reason>'
summary: slices.rs and count.rs read and count the new line kind; 5 tests; the close writes the 3 lines; order 1; builds for 3 cases.
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: cited
  path: crates/test262/src/count.rs
- confidence: cited
  path: crates/test262/src/slices.rs
- confidence: inferred
  path: crates/test262/tests/fixtures/design.md
- confidence: cited
  path: crates/test262/tests/runner.rs
revision: 5
---
## Context

The epic asks every run of slice 19 to pass, and a case that cannot pass is "moved to a later slice or excluded, recorded where the gate reads it, never left implicit" (epic, Constraints and acceptance 4; `AGENTS.md`, "A case that cannot pass in its slice"). The `swell-slices` block of `docs/design/engine.md` (section 12) can exclude a feature (`exclude <feature> <reason>`), a slice (`exclude-slice`) and a harness file (`exclude-include`), and can put a case into a slice (`dir <file> <slice>`, `feature`, `flag`); it has no line that excludes one case. Three cases of slice 19 need one: they carry no `feature` that is excluded, and each contradicts a decision of the design or the pinned draft, so no story builds what they ask (option A of the open question on these three, the default; if a case is built instead, it leaves this list and the coordinator drafts the story):

- `test/staging/sm/Date/non-iso.js` (2 runs): `Date.parse` of forms outside the three of decision 6, which fixes exactly three forms and no fallback (`crates/swell/src/builtins/date.rs`, `time_value_of_text`); reason word `date-parse-forms`.
- `test/staging/sm/statements/regress-642975.js` (2 runs): the legacy static properties of `RegExp` (`RegExp.lastMatch`, decision 7; the feature `legacy-regexp` is excluded as stage 3 but this case does not name it in its front matter, so the feature line does not reach it); reason word `legacy-regexp`.
- `test/staging/sm/fields/await-identifier-script.js` (2 runs): `await` as an identifier in a field initializer inside an async function; the pinned draft reads an AwaitExpression there (`?Await`), which the parser's stated difference keeps (`crates/syntax/src/parser/class.rs`, `AWAIT_IN_FIELD`); reason word `await-in-field`.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): the three are on `docs/plan/slice-19/close-decided.cases.txt` (key `close-decided` of `docs/plan/slice-19/scan.tsv`, 6 runs, all failing); the story builds the line kind, and the close of the slice (`story:slice-19-conformance-close`) writes the three lines in the block, with the rows of the table that count them, because section 12 and `conformance/test262/` are written by the close alone.

## Domain relations

- None new.

## Change

Decision carried by this story (the default of the open question on this point; no design commit comes first): a fourth family of exclusion, one case by path. The line is `exclude-case <path> <reason>`: three words, the path as `dir` lines write a file (starting `test/`, the whole path of one `.js` file), the reason one word. A case named by it is counted in the slice its other lines give it (its row of the table and the `exist` column keep it), takes the plan `Plan::Excluded` (the `excluded` column of its directory line and of its slice line) and runs in no mode. A line naming no case of the checkout the gate reads is a complaint of the gate (a stale line cannot stay).

Failing tests first, inline in the files they test (no new test file, so the generated `crates/test262/tests/main.rs` is unchanged):

- `crates/test262/src/slices.rs`: `an_exclude_case_line_is_read_with_its_reason` (the block of one `exclude-case` line is read with no problem and `Rules::excludes_case` answers its reason for that path and `None` for another path and for a prefix of it); `an_exclude_case_line_needs_three_words_and_a_path_under_test` (two words, four words and a path that does not start `test/` are each a problem of `read`); `an_exclude_case_line_leaves_the_slice_of_the_case_alone` (`slice_of` answers the same slice with and without the line). They fail on the base (`unknown kind exclude-case`).
- `crates/test262/tests/runner.rs`: `a_case_named_by_an_exclude_case_line_is_counted_excluded` over the fixtures `crates/test262/tests/fixtures/` (a design copy with one `exclude-case` line for a case of the fixture tree: its directory line and its slice line print it in `exclude`, not in `run`, and no run line of it is made); `an_exclude_case_line_naming_no_case_is_a_complaint` (the line names a path the tree lacks: `count` prints `swell-slices: exclude-case names no case: <path>` and exits non-zero). Both fail on the base.

- `crates/test262/src/slices.rs`: `Rules.exclude_cases: BTreeMap<String, String>` after `exclude_includes` (line 54 on `ce8b09cb`); `"exclude-case"` in the list of known kinds (line 95) and its arm in the `match kind` after the arm of `"exclude-include"` (line 136): `rules.exclude_cases.insert(first, second)`, with the problem `swell-slices: an exclude-case line names a path under test/: <line>` for a path that does not start `test/`; `pub fn excludes_case(&self, path: &str) -> Option<&str>` and `pub fn excluded_cases(&self) -> impl Iterator<Item = (&str, &str)>` after `excluded_features` (the last method of the impl). The three tests above.
- `crates/test262/src/count.rs`: `plan` (line 228 on `ce8b09cb`): `|| rules.excludes_case(&loaded.case.path).is_some()` in the `excluded` expression, after the `excludes_include` operand; and in the function that makes the lines (the place that holds the loaded cases and the rules together), one problem line for each `excluded_cases` path that no loaded case has, in the form named above.
- No change of `taskfiles/test262.yml`: its awk reader of the block (`test262-moves-check`, lines 405 to 420 on `ce8b09cb`) counts a line of an unknown first word as a rule and leaves it, and the slice of a case is the same with the line; the unit checks that `slot task -d . -t taskfiles/test262.yml test262-moves-check` still exits 0 over a copy of the design that holds one `exclude-case` line.
- For the coordinator, in `for-coordinator.md` of the unit's scratch directory, the text for `docs/design/engine.md` section 12: the grammar paragraph of the block gets "`exclude-case <path> <reason>`: one case, excluded; it stays counted in its slice and prints in the `excluded` column", with the sentence that the line is for a case that no feature line reaches and that contradicts a decision or the pinned draft, each with its reason word. No acceptance reads this text.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: 5 (3 in `slices.rs`, 2 in `runner.rs`; the two of `runner.rs` use the small fixture tree; each under 1.5 CPU seconds alone; the report gives each time).

## Requirements

No host requirement; none is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/test262/src/slices.rs` (the struct field, the kind, its arm, two methods and three tests), `crates/test262/src/count.rs` (`plan` and the problem line), `crates/test262/tests/runner.rs` (two tests), `crates/test262/tests/fixtures/` (one design copy and, if the fixture tree lacks one, a case file). Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget`, `story:a-script-of-millions-of-statements-fits-the-memory-budget`), with no edge between them and no shared file (`story:string-length-limit-before-the-memory-budget` writes `crates/test262/src/run.rs` and `crates/test262/tests/run.rs`). Not written: `docs/design/engine.md`, `conformance/test262/` (the close's, which writes the three lines and the counts), `taskfiles/test262.yml`, every engine crate.

## Acceptance

`cargo nextest run --locked -p swell-test262` exits 0 and lists the 5 new tests (none on the base). `slot task clippy` and `slot task forbid-unsafe-check` exit 0. The unit's report quotes `slot task -d . -t taskfiles/test262.yml test262-moves-check` over a copy of the design with one `exclude-case` line (exit 0) and over the design as it stands (exit 0, unchanged count). No full run: this story changes no case's outcome on the design as it stands (`slot --timeout 30m task test262-check` is the coordinator's, on the join).

## Out of scope

The three lines themselves, the rows of the table and `expected.txt` (`story:slice-19-conformance-close`); building any of the three behaviours (option B of the open question); a line that excludes a directory or a pattern of cases; any change of the features list `conformance/test262/features.txt`.
