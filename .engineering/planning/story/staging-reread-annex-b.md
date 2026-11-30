---
format: aep.planning-md/3
id: story:staging-reread-annex-b
kind: story
status: active
title: The 77 staging cases that read Annex B pass after the closes of slices 13, 15 and 18
summary: List later-18 (77 cases, 127 runs) run after the slice-13, slice-15 and slice-18 closes; reread-18.tsv groups a to d; order 2.
relations:
- decomposes: epic:slice-19-staging
- depends_on: story:optional-chain-evaluation-defect
- depends_on: story:function-declaration-named-like-a-destructured-parameter
- depends_on: story:string-length-limit-before-the-memory-budget
- depends_on: story:a-script-of-millions-of-statements-fits-the-memory-budget
- depends_on: story:exclude-case-rule-line
- depends_on: story:slice-13-conformance-close
- depends_on: story:slice-18-conformance-close
scope:
- confidence: inferred
  path: docs/plan/slice-19/guard-reread-18.cases.txt
- confidence: cited
  path: docs/plan/slice-19/later-18.cases.txt
- confidence: inferred
  path: docs/plan/slice-19/reread-18.tsv
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:50Z", actor: "human:operator", revision: 4, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:50Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass. 77 cases of the slice (127 runs that do not pass on `ce8b09cb`) fail there only because an Annex B rule of slice 18 is missing: they sit on the list `docs/plan/slice-19/later-18.cases.txt`. This story reads them once the closes named in "Waits for" are merged, and settles what still fails.

Waits for: `story:slice-13-conformance-close`, `story:slice-15-conformance-close` and `story:slice-18-conformance-close` (the coordinator records these edges on the wave branch; the ids are those of the plans of those slices, not of this branch).

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`; after the close of slice 12 took 9 passing cases out of the slice, 1,063 cases and 1,977 runs, 608 passing; the list below is unchanged by that): the scan `docs/plan/slice-19/scan.awk` (its head gives the commands; its assignment is `docs/plan/slice-19/scan.tsv`) reads the text of each failing case with comments taken out, its `features` and the harness files it includes, finds the tokens of each later slice (`parts`), and puts the case on the list of the last of its parts in the order of delivery. This list: 77 cases, 127 non-passing runs in the base run (the pre-state; the count of non-passing runs the unit's part run starts from is read the same way). What the cases read: Annex B (the `__proto__` accessor, `__defineGetter__`, `escape`, `substr`, a function's `caller`, a function declaration as an `if` clause, `<!--` comments, `RegExp.prototype.compile` and the others the scan lists): `sm/regress` 16, `sm/extensions` 11, `sm/lexical-environment` 10, `sm/RegExp` 8, `sm/Function` 6, `sm/Iterator` 4, `sm/TypedArray` 3, `sm/expressions` 3 and others; 66 read slice 18 only, 7 read slices 13 and 18, 4 read slices 15 and 18. A case with an Annex B name that the scan could not place by token is on `docs/plan/slice-19/annexb-by-hand.tsv`.

The scan is a reading of tokens, not a proof that the case passes once the slice is in. Some cases will fail on something else once the first failure (the missing feature) is gone; that is what this story finds. The lists are disjoint from each other, from the lists of the stories of defects and budgets and from the close's (`docs/plan/slice-19/lists.sh`).

## Domain relations

- None new.

## Change

This story starts when the closes in "Waits for" are merged. A test written first makes no sense here: the failing state is the list on the join.

- Measure: the coordinator makes the full run of the join in parts and copies its run lines to `.out/test262-base/runs.tsv`; the unit makes one part run of its list (`sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part-18 docs/plan/slice-19/later-18.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part-18 --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part-18/runs.tsv > .out/test262-part-18/lines.txt`, one pool job, started once; a list whose job does not end within its time is split by halves of the list) and reads `sh docs/plan/slice-19/check.sh docs/plan/slice-19/later-18.cases.txt .out/test262-base/runs.tsv .out/test262-part-18/runs.tsv`, which prints each run that still fails with its first failure.
- For each case that still fails, the unit reads its first failure and its text and puts it in one of four groups in `docs/plan/slice-19/reread-18.tsv` (new; four tab-separated fields: path, group, first failure, reason). `a`: one defect in one place (one builtin, one parser rule, one compiler arm): the unit fixes it in this story, the failing case being the test, with a language script under `crates/swell/tests/language/` only where test262 does not hold the behaviour. `b`: a defect of a feature of a slice 13 to 18 that its own cases do not reach: the unit fixes it too if it is one place, and names it in the report with the slice. Rows `a` and `b` are fixed, so the case passes and the row is not left in the file at the end. `c`: a failure that needs a design decision or more than one place: the unit stops on it, leaves its row and reports its first failure; the coordinator drafts a story for it. `d`: a case that contradicts a decision of the design or the pinned draft and cannot pass: the unit leaves its row with the clause named and reports it. The unit writes no story id and no `exclude-case` line; the rows `c` and `d` go back to the coordinator in the report, and `story:slice-19-conformance-close` settles them.
- Guard: from the directory of each builtin or rule the unit changes, the unit lists the cases outside slice 19 whose every run passes in the base run (`awk` over `.out/test262-base/runs.tsv`, written to `docs/plan/slice-19/guard-reread-18.cases.txt`), adds them to the part (`part.sh` takes the directories as further arguments) and runs `check.sh` over that list too; a guard case that passed and fails is this story's to fix.
- A fix goes where the failing code is, in a file the unit names; the files that the other stories of slices 13 to 18 wrote are on the join, so the unit reads them as they are on its base. The unit does not move a case by a rule line and does not edit `docs/design/` (a text it needs goes into `for-coordinator.md` in its scratch directory).
- A case that now passes needs nothing from this story. A case of the list that a later slice's close takes into its own slice by a rule line `dir <file> <slice>` (a passing case of slice 19 comes in to a slice delivered before 19 by section 12, "A case that comes into a slice from one delivered later") leaves slice 19: the close of slice 19 puts it on `docs/plan/slice-19/left.tsv`.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: as few as the fixes need, only for what test262 does not hold, each under 1.5 CPU seconds alone, the count stated in the report (0 if every case passes by the slices alone).

## Requirements

No host requirement is pending for slice 19. If a fix needs a new requirement the unit takes the next free number from 340 to 349 and names it.

Writes: `docs/plan/slice-19/reread-18.tsv` (new), `docs/plan/slice-19/guard-reread-18.cases.txt` (new), and the engine files the fixes of groups `a` and `b` need, each named in the report; expected in `crates/syntax/src/` (the lexer's HTML-like comments, the parser's Annex B productions), `crates/compiler/src/` (the function-in-block rules of B.3.3) and `crates/swell/src/builtins/` (`global.rs`, `string/`, `date.rs`, `regexp/`, `function.rs`, `object/`). The insertion point in each shared file is after the last variant, arm or function of the same kind, as the other units of the wave add. Order 2: it starts after the closes in "Waits for" and after the stories of order 1 are merged, and it is the only story of its wave that writes the files no other story names, so a file it creates is its own; the four other re-read stories of the wave write the directories of their own lists. Not written: `conformance/test262/`, `docs/`, `crates/test262`, the lists and scripts of `docs/plan/slice-19/` other than its own two files.

Needs of other slices (also in the report): slice 18, Annex B (the accessor `__proto__`, `__defineGetter__` and the others, `caller` and `arguments` of functions, `escape`/`unescape`, `substr`, the HTML methods of `String.prototype`, `trimLeft`/`trimRight`, `getYear`/`setYear`/`toGMTString`, `RegExp.prototype.compile`, `$262.IsHTMLDDA`, HTML-like comments, a function declaration as an `if` clause, a labelled function declaration, an initializer in a `for-in` head, the function-in-block rules of B.3.3); slice 13 and slice 15 for the eleven cases that read them as well.

## Acceptance

With the full run of the join (the coordinator's) at `.out/test262-base/runs.tsv` and the unit's part run of its list after its fixes, the paths of the non-passing runs of the part run that are not paths in `docs/plan/slice-19/reread-18.tsv` count 0:

`awk -F'\t' 'NR == FNR { known[$1] = 1; next } $5 != "Passed" && !($3 in known) { print $3 }' docs/plan/slice-19/reread-18.tsv .out/test262-part-18/runs.tsv | sort -u | wc -l` prints `0`. At the end the file holds rows of groups `c` and `d` only: `awk -F'\t' '$2 != "c" && $2 != "d"' docs/plan/slice-19/reread-18.tsv | wc -l` prints `0` (over the base, the pre-state, 127 runs of the list do not pass); `sh docs/plan/slice-19/check.sh docs/plan/slice-19/guard-reread-18.cases.txt .out/test262-base/runs.tsv .out/test262-part-18/runs.tsv` exits 0; `awk -F'\t' '$5 == "Budget"' .out/test262-part-18/runs.tsv | wc -l` prints `0`. The report gives the counts of the four groups, for each row `c` and `d` the path and its first failure, the wall seconds of the part run, and every case over 5 s among the unit's new tests.

## Out of scope

The features themselves (slices 13 to 18); the four defects and budgets of order 1; the three cases of `docs/plan/slice-19/close-decided.cases.txt`; moving a case by a rule line; writing an `exclude-case` line or a story id; the 608 passing cases (the close's); the cases of the other four lists.
