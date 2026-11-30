---
format: aep.planning-md/3
id: review-result:adversary-exclcase-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit exclcase: the reader takes a path that names no case, three mutants pass; corrected'
relations:
- reviews: story:exclude-case-rule-line
revision: 1
---
Adversary pass 1 on the unit exclcase of wave big-4, on impl/exclcase at fe6ed09a (before the correction 16123fe3), 2026-11-29.
The adversary's own report follows as it was given.

verdict: red

unit: exclcase (story exclude-case-rule-line), adversary pass 1
verdict: red
cases: executed 91→96, red 1
origin: introduced 2, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave4/exclcase/adversary-1 (logs, scripts, copies of the files I mutated)
needs-coordinator: yes

The count, the parts, the sections, the moves check and the digest are sound. The reader accepts a path that can name no case. The unit's four tests miss three planted mutants.

Findings:

1. **Reader accepts paths that can name no case.** `read` checks only `starts_with("test/")` (`crates/test262/src/slices.rs`, the `"exclude-case"` arm).
   - A path that can name no case is accepted with no problem line and does nothing: `test/a/` (a directory), `test/a/../b.js`, `test/a/b` (no `.js`), `test/`, `test//b.js`, `test/a/b.js/`.
   - My red case `adversary_exclude_case_line_reads_like_the_other_exclusions` (`crates/test262/tests/runner.rs:832`) lists exactly these six as accepted.
   - The story's Change section calls the path "the whole path of one `.js` file", but it also says a line naming no case has no check. A mistyped path leaves the case failing, so it shows up in a run.
   - Reached by: any `exclude-case` line in the block, including the three lines the close writes. Origin: introduced.
2. **Three mutants survive the unit's four tests and are killed by my cases.**
   - `plan` tests the `exclude-case` operand before `Unreadable`. An unreadable case is then counted `excluded` instead of failed; my `adversary_exclude_case_counts_a_case_once_where_another_exclusion_reaches_it` goes red.
   - `excludes_case` finds the line by `path.starts_with(key)`. `test/a/b.js.js` then matches a line for `test/a/b.js`; `adversary_exclude_case_names_exactly_one_path` goes red.
   - The reader tests `starts_with("test")` instead of `"test/"`. `testing/c.js` is then accepted; the same case goes red.
   - A fourth mutant, `plan` stripping `test/` before the lookup, is killed by the unit's own runner test.
   - Origin: introduced.
3. **`slice-19/check.sh` reports `missing` for a listed case that is excluded.** I took `.out/test262-base/runs.tsv`, removed the six run lines of the three `close-decided` cases, and ran `check.sh close-decided.cases.txt <base> <that>`. It printed `missing` for all three paths and exited 1. An excluded case has no run line.
   - `lists.sh` over the same file prints `outside` for the three and exits 1. With the three paths in `left.tsv` (`dir` copy, `19`, `exclude-case`) it prints `slice 1060 lists 1063 taken 0 left 3`.
   - Reached by: the close, if it runs `check.sh` over `close-decided.cases.txt` after the three lines exist. Origin: pre-existing script, new consequence of the line kind.
4. **The module documentation lacks `exclude-case`.** The `//!` header of `slices.rs` lists every line kind and says another kind is a problem, but does not list `exclude-case`. Its note that `slices.awk` ignores the exclusion kinds covers only two of them. Origin: introduced (note).
5. **The moves check ignores `exclude-case`, as it ignores `exclude-slice` and `exclude-include`.** I put `exclude-case test/built-ins/AggregateError/newtarget-proto-fallback.js why` in a design copy; that path is the first line of `moves.tsv`. `test262-moves-check` printed `test262-moves: 2031 case(s) moved ...` and exited 0, the same as with a line naming a path in no checkout. A case excluded by an `exclude` feature is refused there as slice `x-...`, so this differs from that kind. The three staging cases are not on `moves.tsv`, so nothing breaks today. Origin: the same as the two older kinds.

Compared with the other exclusion lines, with no difference found:
- A doubled path is silent and the last reason wins, as for `exclude`, `dir` and `feature`.
- A feature-excluded case counts once, in `x-<reason>`, with unchanged output.
- An unreadable case stays failed and counted in `test262-errors`.
- A `CanBlockIsTrue` case moves from not-applicable to excluded.

Other checks:
- Counts: directory, slice and total lines are right. `test262-section` keeps an excluded case in `cases` and not in `passed` (`sec-fixture-language incomplete 4 3 0`).
- Part runs: parts made under the exclude design, merged by `--from-parts`, print the bytes of the whole run and write the same run lines. Parts made before the line was written are refused, naming the case and "excluded".
- Digest: `test262-sources` hashes the whole first `swell-slices` block, so a new line changes the digest. The Rust `block()` reads every `swell-slices` block but the digest reads only the first (pre-existing). `docs/design/engine.md` has one block today.

Cases added, all in `crates/test262/tests/runner.rs`, uncommitted:
- `adversary_exclude_case_counts_a_case_once_where_another_exclusion_reaches_it`
- `adversary_exclude_case_keeps_the_case_in_its_section`
- `adversary_exclude_case_in_parts_prints_what_the_whole_run_prints`
- `adversary_exclude_case_names_exactly_one_path`
- `adversary_exclude_case_line_reads_like_the_other_exclusions` (the red one)

Every case ran in under 1.2 s, and the five together took about 2.9 s.

Commands, run from the worktree:
- `cargo nextest run --locked -p swell-test262 -E 'test(adversary_) | test(exclude_case)'`, no mutant. The last run gives `9 tests run: 8 passed, 1 failed, 87 skipped` (my 5 plus the unit's 4). The first run, before my last edits, gave `8 tests run: 7 passed, 1 failed`.
- The mutant runs, each followed by putting the file back:
  - Operand before `Unreadable`: `8 run: 6 passed, 2 failed`, with the unit's four green.
  - Lookup by prefix: `9 run: 7 passed, 2 failed`, with the unit's four green.
  - `starts_with("test")`: `9 run: 7 passed, 2 failed`, with the unit's four green.
  - `trim_start_matches("test/")` in `plan`: `9 run: 4 passed, 5 failed`, the unit's runner test among the red.
- `sh $W/moves.sh`: `exit 0`, `exit 0`.
- `check.sh` and `lists.sh` over `after.tsv` (the base run with the six lines removed): `check.sh` exit 1, `lists.sh` exit 1 without `left.tsv` and exit 0 with it.
- `git status --short` afterwards shows only `M crates/test262/tests/runner.rs`.

Not attacked:
- Run lines of a real engine pass. The sampled runs of the `--part` form that slice 19 uses were not repeated on the pinned checkout.
- Debug-info settings and clippy.
- `docs/plan/*/lists.sh` of slices other than 19.
- `task test262-sources` was read, not run.
- `expected.digest` goes stale because `crates/test262/src` changed. Regenerating it is the coordinator's.

```findings
- file: crates/test262/src/slices.rs
  line: 146
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The exclude-case arm accepts any path starting test/ (test/a/, test/a/../b.js, test/a/b, test/, test//b.js, test/a/b.js/) with no problem line although the story calls the path the whole path of one .js file; the line then does nothing.'
- file: crates/test262/src/slices.rs
  line: 266
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The four tests of the unit miss three mutants (the exclude-case operand of plan before Unreadable, lookup by path.starts_with(key), reader test starts_with("test")); adversary_exclude_case_names_exactly_one_path and adversary_exclude_case_counts_a_case_once_where_another_exclusion_reaches_it kill them.'
- file: docs/plan/slice-19/check.sh
  line: 38
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'check.sh over close-decided.cases.txt and a run made after the three exclude-case lines prints missing for each excluded case and exits 1, because an excluded case has no run line (lists.sh copes through left.tsv).'
- file: crates/test262/src/slices.rs
  line: 1
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The module documentation of slices.rs lists the line kinds and the kinds slices.awk ignores but does not name exclude-case.'
- file: taskfiles/test262.yml
  line: 411
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'test262-moves-check ignores exclude-case as it ignores exclude-slice and exclude-include, so a moved case that is also excluded by name passes (exit 0, same moved count) while a feature-excluded one is refused.'
```
