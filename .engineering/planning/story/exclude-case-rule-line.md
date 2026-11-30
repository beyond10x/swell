---
format: aep.planning-md/3
id: story:exclude-case-rule-line
kind: story
status: active
title: 'The swell-slices block can exclude one case: the line exclude-case <path> <reason>'
summary: slices.rs and count.rs read and count the new line kind; 4 tests; the close writes the lines and the section 12 paragraph; order 1; builds for 3 cases.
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
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:48Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:49Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass, and a case that cannot pass is "moved to a later slice or excluded, recorded where the gate reads it, never left implicit" (epic, Constraints and acceptance 4; `AGENTS.md`, "A case that cannot pass in its slice"). The `swell-slices` block of `docs/design/engine.md` (section 12) can exclude a feature (`exclude <feature> <reason>`), a slice (`exclude-slice`) and a harness file (`exclude-include`), and can put a case into a slice (`dir <file> <slice>`, `feature`, `flag`); it has no line that excludes one case. Three cases of slice 19 need one: they carry no `feature` that is excluded, and each contradicts a decision of the design or the pinned draft, so no story builds what they ask (decided: the three are excluded by name, each with its reason; no design change is needed):

- `test/staging/sm/Date/non-iso.js` (2 runs): `Date.parse` of forms outside the three of decision 6, which fixes exactly three forms and no fallback (`crates/swell/src/builtins/date.rs`, `time_value_of_text`); reason word `date-parse-forms`.
- `test/staging/sm/statements/regress-642975.js` (2 runs): the legacy static properties of `RegExp` (`RegExp.lastMatch`, decision 7; the feature `legacy-regexp` is excluded as stage 3 but this case does not name it in its front matter, so the feature line does not reach it); reason word `legacy-regexp`.
- `test/staging/sm/fields/await-identifier-script.js` (2 runs): `await` as an identifier in a field initializer inside an async function; the pinned draft reads an AwaitExpression there (`?Await`), which the parser's stated difference keeps (`crates/syntax/src/parser/class.rs`, `AWAIT_IN_FIELD`); reason word `await-in-field`.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): the three are on `docs/plan/slice-19/close-decided.cases.txt` (key `close-decided` of `docs/plan/slice-19/scan.tsv`, 6 runs, all failing); the story builds the line kind, and the close of the slice (`story:slice-19-conformance-close`) writes the three lines in the block, the paragraph on the line kind in section 12 and the rows of the table that count them, because section 12 and `conformance/test262/` are written by the close alone.

## Domain relations

- None new.

## Change

Decision carried by this story (decided; no design commit comes first): a fourth family of exclusion, one case by path. The line is `exclude-case <path> <reason>`: three words, the path as `dir` lines write a file (starting `test/`, the whole path of one `.js` file), the reason one word. A case named by it is counted in the slice its other lines give it (its row of the table and the `exist` column keep it), takes the plan `Plan::Excluded` (the `excluded` column of its directory line and of its slice line) and runs in no mode. A line that names no case of the checkout changes nothing and has no check of its own: the `excluded` column of `conformance/test262/expected.txt` is the check, and a stale line shows there as a changed count of the gate's own comparison.

Failing tests first. Three are inline in `crates/test262/src/slices.rs` and one in `crates/test262/tests/runner.rs`, which exists; no test file is added and the generated `crates/test262/tests/main.rs` is not written:

- `crates/test262/src/slices.rs`: `an_exclude_case_line_is_read_with_its_reason` (the block of one `exclude-case` line is read with no problem and `Rules::excludes_case` answers its reason for that path and `None` for another path and for a prefix of it); `an_exclude_case_line_needs_three_words_and_a_path_under_test` (two words, four words and a path that does not start `test/` are each a problem of `read`); `an_exclude_case_line_leaves_the_slice_of_the_case_alone` (`slice_of` answers the same slice with and without the line). They fail on the base (`unknown kind exclude-case`).
- `crates/test262/tests/runner.rs` (a module of the existing binary): `a_case_named_by_an_exclude_case_line_is_counted_excluded` over the fixtures `crates/test262/tests/fixtures/` (a design copy with one `exclude-case` line for a case of the fixture tree: its directory line and its slice line print it in `exclude`, not in `run`, and no run line of it is made). It fails on the base.

- `crates/test262/src/slices.rs`: `Rules.exclude_cases: BTreeMap<String, String>` after `exclude_includes` (line 54 on `ce8b09cb`); `"exclude-case"` in the list of known kinds (line 95) and its arm in the `match kind` after the arm of `"exclude-include"` (line 136): `rules.exclude_cases.insert(first, second)`, with the problem `swell-slices: an exclude-case line names a path under test/: <line>` for a path that does not start `test/`; `pub fn excludes_case(&self, path: &str) -> Option<&str>` and `pub fn excluded_cases(&self) -> impl Iterator<Item = (&str, &str)>` after `excluded_features` (the last method of the impl). The three tests above.
- `crates/test262/src/count.rs`: `plan` (line 228 on `ce8b09cb`): `|| rules.excludes_case(&loaded.case.path).is_some()` in the `excluded` expression, after the `excludes_include` operand; nothing else.
- No change of `taskfiles/test262.yml`: its awk reader of the block (`test262-moves-check`, lines 405 to 420 on `ce8b09cb`) counts a line of an unknown first word as a rule and leaves it, and the slice of a case is the same with the line; the unit checks that `slot task -d . -t taskfiles/test262.yml test262-moves-check` still exits 0 over a copy of the design that holds one `exclude-case` line.
- Section 12 is not written by this story: the close of slice 19 writes the paragraph on the line kind itself ("`exclude-case <path> <reason>`: one case, excluded; it stays counted in its slice and prints in the `excluded` column"; the line is for a case that no feature line reaches and that contradicts a decision or the pinned draft, each with its reason word).

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: 4 (3 in `slices.rs`, 1 in `runner.rs`; the one of `runner.rs` uses the small fixture tree; each under 1.5 CPU seconds alone; the report gives each time).

## Requirements

No host requirement; none is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/test262/src/slices.rs` (the struct field, the kind, its arm, two methods and three tests), `crates/test262/src/count.rs` (`plan`), `crates/test262/tests/runner.rs` (one test), `crates/test262/tests/fixtures/` (one design copy and, if the fixture tree lacks one, a case file). Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget`, `story:a-script-of-millions-of-statements-fits-the-memory-budget`), with no edge between them and no shared file (`story:string-length-limit-before-the-memory-budget` writes `crates/test262/src/run.rs` and `crates/test262/tests/run.rs`). Not written: `docs/design/engine.md`, `conformance/test262/` (the close's, which writes the three lines and the counts), `taskfiles/test262.yml`, every engine crate.

## Acceptance

`cargo nextest run --locked -p swell-test262` exits 0 and lists the 4 new tests (none on the base). `slot task clippy` and `slot task forbid-unsafe-check` exit 0. The unit's report quotes `slot task -d . -t taskfiles/test262.yml test262-moves-check` over a copy of the design with one `exclude-case` line (exit 0) and over the design as it stands (exit 0, unchanged count). No full run: this story changes no case's outcome on the design as it stands (`slot --timeout 30m task test262-check` is the coordinator's, on the join).

## Out of scope

The three lines themselves, the rows of the table and `expected.txt` (`story:slice-19-conformance-close`); building any of the three behaviours; a check that a line names an existing case; a line that excludes a directory or a pattern of cases; any change of the features list `conformance/test262/features.txt`.

## As delivered

Delivered on 2026-11-29 by the unit `exclcase` (`impl/exclcase`, commits `fe6ed09a` and
`16123fe3` on the base `db0886e9`), read by one adversary pass and by the coordinator.

- The block reads `exclude-case <path> <reason>`. The path is the whole path of one `.js`
  file under `test/`: it starts `test/`, ends `.js`, and holds no empty segment, no `.` or
  `..` segment and no trailing slash. Any other path is the problem line `swell-slices: an
  exclude-case line names the whole path of one .js file under test/: <line>`.
- A named case keeps its slice, prints in the `excluded` column of its directory, its
  slice and the total, stays in the `cases` of its section, and gets no run line. A case
  that cannot be read stays failed. A line that names a path in no checkout changes
  nothing and is no problem.
- Tests: three in `slices.rs`, five in `crates/test262/tests/runner.rs`
  (`a_case_named_by_an_exclude_case_line_is_counted_excluded` and four that came from the
  adversary's cases), with the fixture `design-exclude-case.md`, a copy of `design.md`
  with one line. `design.md` itself is unchanged. The lane reads 95 tests (87 before).
- The runner test reads the run lines through `--runs <file>` under the test's own
  directory of the target; `tests/main.rs` is not touched.
- Not in this unit: the three lines of the block for the staging cases, the paragraph of
  section 12 and the regenerated expected file (the close of the slice and the join).
- Left for the close: `docs/plan/slice-19/check.sh` prints `missing` for a listed case
  that is excluded; the moves check does not read the kind.
