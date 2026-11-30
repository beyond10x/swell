---
format: aep.planning-md/3
id: review-result:iflabel-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit iflabel after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-if-and-labelled-functions
revision: 1
---
Coordinator's read of the unit `iflabel`
(`story:annexb-if-and-labelled-functions`, wave big-4, slice 18) after one adversary pass
and one correction, 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. The two Annex B forms of a function declaration outside a statement
list: the clause of an `if` in non-strict code (a block of that one declaration) and a
labelled function declaration (the declaration itself; the parser drops the label nodes
and keeps the duplicate-label check). With them the last refusal of the parser that is
not a hold of slice 15 goes, and the fixture tree `refused` of the runner with it. Two
commits on the base `3efb58d3`: `65201fc3` and `ed86a7b4` (the correction). 32 files,
1299 added lines, 336 removed.

Pass 1 (on `65201fc3`): the parser answered right for every source the pass tried, but
for the gap the unit had filed itself (a label `yield` in a generator body and a label
`await` in an async function body before a function declaration are accepted; a backlog
draft holds it). Three findings on the tests, each a mutant that stayed green:

- the credit of a dropped label's bytes (`m.release` in `label_drop`) could be removed;
- the rewritten test of HOST-164 no longer showed `refusals()` rising through
  `parse_script`, `eval` and `Function`, so `count_refusal` could be removed;
- with the refusal fixtures gone, no runner test failed when `Ran::refused` answered
  false: the refused run and the count `test262-refused` were untested.

Correction (`ed86a7b4`, 10 files, 885 added lines, 25 removed; tests and fixtures only):
the ledger case of the pass is the unit's (1 to 400 dropped labels hold the tree's
charged bytes, a failed parse and each refused charge leave nothing held); the test of
HOST-164 counts 1, 2, 3, 4 through `parse_script`, direct `eval`, `Function` and
indirect `eval` on a source that is still held (`await using` in an async function
body) and stays 4 for the sources that are errors now; a fixture tree `held` of the
runner has two cases and a test expects `test262-refused 2`; the test over the parts
reads that tree. The pass's other cases are the unit's, in a module
`labelled_functions` of the syntax tests and in `block_functions.rs`; the table of the
walk's label checks leaves the names `yield` and `await` to the backlog story. Three
mutants (the release, the count, the runner's answer) each fail a named test.

Results the unit reports on `ed86a7b4`: `swell-syntax` 194 passed; its filter of the
engine's tests 77 passed in the default mode and 77 with a collection at every safe
point; `swell-test262` 99 passed; `cargo fmt`, the check of the generated `main.rs`
and clippy exit 0. The slowest new test reads 0.98 s alone.

Not run on `ed86a7b4`: the part run of test262. The run on `65201fc3` read
`test262-slice 18 1 1 0 0 1 1 0 0` and `passed 1 bound 1 B 0 F 1 R 0`. The correction
changes tests and fixtures only; the next full run on the wave branch is the check.

Left for later stories: `count_refusal` in `throw_syntax_error` of the dispatch is
reached by no source today (the compiler emits no such instruction); the fixture tree
`held` and the test of HOST-164 are built on the hold of `await using` and need another
held construct, or a rewrite, when that story lifts the hold; `SyntaxError::refused`
goes dead with the last hold.

Read by the coordinator on `ed86a7b4`: the reports and the diff stat of the correction.
Not run by the coordinator: the gate and the full run. The prose of the task file on
the fixture tree and the text of the engine document are the coordinator's to write.
