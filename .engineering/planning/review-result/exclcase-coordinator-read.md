---
format: aep.planning-md/3
id: review-result:exclcase-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit exclcase after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:exclude-case-rule-line
revision: 1
---
Coordinator's read of the unit `exclcase` (`story:exclude-case-rule-line`, wave big-4, slice
19) after one adversary pass and one correction, 2026-11-29. Verdict: ready to merge into
the wave branch.

What the unit is. A new line kind of the `swell-slices` block, `exclude-case <path>
<reason>`: the named case keeps its slice, is planned excluded, prints in the `excluded`
column and gets no run line. Two commits on the base `db0886e9`, `fe6ed09a` and the
correction `16123fe3`: 4 files, 391 lines added and 3 removed (`crates/test262/src/
slices.rs`, `crates/test262/src/count.rs`, `crates/test262/tests/runner.rs` and the fixture
`crates/test262/tests/fixtures/design-exclude-case.md`). The lane of `swell-test262` goes
from 87 to 95 tests.

Pass 1 (on `fe6ed09a`): red, with two findings the unit introduced, one note on the module
documentation and two findings on older scripts.

- The reader took any path that starts `test/`: a directory, a path with `..`, a path
  with no `.js`. Corrected: the reader takes only the whole path of one `.js` file under
  `test/` (no empty segment, no `.` or `..` segment, no trailing slash); every other path
  is a problem line, and one test holds eight such paths.
- Three mutants passed the unit's four tests (the operand of `plan` before the unreadable
  case, the lookup by prefix, the reader's test without the slash). Corrected: the
  adversary's cases are the unit's now, as four tests; the adversary showed each mutant
  red against them. The unit did not plant them again after the rename.
- The module documentation names the new kind. Corrected.
- `docs/plan/slice-19/check.sh` prints `missing` for a listed case that is excluded,
  because an excluded case has no run line. Not this unit's: the close of slice 19 writes
  the three lines and does not run `check.sh` over the list of the three cases after
  that; its brief says so.
- The moves check does not read the kind, as it does not read `exclude-slice` and
  `exclude-include`. Older than the unit; none of the three cases is on `moves.tsv`.

Read by the coordinator on `16123fe3`: the diff of both commits; the path test accepts
`test/a/b.js` and refuses the eight paths of the test. Not run by the coordinator: the
gate. The digest of the expected file is stale on this head because the runner's sources
changed; the join regenerates the expected file, and no case changes its outcome by this
unit (no line of the kind is in the block yet).
