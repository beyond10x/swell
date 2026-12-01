---
format: aep.planning-md/3
id: story:slice-12-conformance-close
kind: story
status: implemented
title: 'Every run of slice 12 passes: slice 11 cases checked, moves by rule lines, later cases come in'
summary: close-slice-11.cases.txt (4 cases) checked, close-later.tsv settled, close-into-12.tsv, section 12 and expected.txt; order 5.
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:swell-num-bigint-core
- depends_on: story:swell-num-bigint-powers-shifts-and-bits
- depends_on: story:bigint-values-and-literals
- depends_on: story:bigint-comparison-and-loose-equality
- depends_on: story:bigint-arithmetic-and-bitwise-operators
- depends_on: story:bigint-constructor-and-prototype
- depends_on: story:bigint-json-number-and-joined-cases
- depends_on: story:slice-08-conformance-close
- depends_on: story:slice-11-conformance-close
scope:
- confidence: cited
  path: conformance/test262/expected.digest
- confidence: cited
  path: conformance/test262/expected.txt
- confidence: cited
  path: conformance/test262/later-parts.tsv
- confidence: cited
  path: conformance/test262/moves.tsv
- confidence: cited
  path: conformance/test262/sections.txt
- confidence: cited
  path: docs/design/engine.md
- confidence: inferred
  path: docs/plan/slice-12/close-into-12.tsv
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:10Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:11Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-29T22:10:48Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":1,"review_outcome":2,"verification":1}}, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 12 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12; the epic's acceptance 1 to 4), as `story:slice-09-conformance-close` and `story:slice-08-conformance-close` do for slices 9 and 8. This story makes that move for slice 12 once every other story of the slice has landed, checks the cases that need slice 11, takes in the passing cases of slices delivered later, owns the block, its paragraph and its table for these lines, and writes no engine file.

Measured by the decomposition on `f962c324` with the full run of that commit (its line `test262-slice 12 381 760 0 0 381 39 342 0` equals `conformance/test262/expected.txt` there; row 12 of the table of section 12, line 3676, states 381 and 760; the 381 include the 64 cases that `conformance/test262/moves.tsv` moves into slice 12 from earlier slices: 22 from 9, 20 from 10, 16 from 6, 3 from 3, 2 from 2 and 1 from 4): of the 342 failing cases, the scan `docs/plan/slice-12/scan.awk` (its head gives the commands; its assignment is `docs/plan/slice-12/scan.tsv`) puts 338 on the lists of the other stories (`bigint-values-and-literals` 107 failing of 146, `bigint-comparison-and-loose-equality` 42, `bigint-arithmetic-and-bitwise-operators` 46, `bigint-constructor-and-prototype` 100, `bigint-json-number-and-joined-cases` 43), and 4 on `docs/plan/slice-12/close-slice-11.cases.txt`: the cases of `test/language/expressions/dynamic-import/import-attributes/` (`2nd-param-non-object.js`, `2nd-param-with-non-object.js`, `2nd-param-with-undefined.js`, `2nd-param-with-value-non-string.js`, 8 runs) that give `import()` a BigInt and fail today on "dynamic import is not supported before slice 11". Slice 11 is delivered before 12 (the order `1,2,3,6,5,7,10,4,9,8,11,12,...`), so these cases stay in slice 12 and pass once slice 11 and `story:bigint-values-and-literals` are both in; this story checks them, and one that still fails goes to slice 11's owner, not to a move. `docs/plan/slice-12/close-later.tsv` is empty: no case of the slice needs a later slice by the scan; the coordinator adds to it, in the same commit, each case it takes off a story list during the wave, with the slice or the story that takes it and one reason. No case is on no list and none on two: `sh docs/plan/slice-12/lists.sh <the run's runs.tsv>` prints `slice 381 lists 381 incoming 0`, exit 0, over that run.

Cases of slices delivered after 12: section 12, "A case that comes into a slice from one delivered later", decides which of them change slice: a case that failed in the start runs and passes in every run on the code of slice 12 and whose `feature` and `flag` lines name no slice delivered after 12 gets a rule line `dir <file> 12`, or `dir <directory>/ 12` when every case of the directory is one, and no line of `moves.tsv`. The scan names 20 cases of slice 19 that hold a BigInt token, most under `test/staging/sm/BigInt/`; which of them come in is read from the full run after the stories, not estimated here.

The epic's counts (316 cases, 632 runs) are stale against the table (381 and 760 on `f962c324`, after the moves of slice 9's close); the coordinator rewrites them (the decomposition's report). The check of `docs/plan/waves.md`, "What later slices take over" ("Each slice: the slice number in a refusal message of `swell-syntax` ... check it against the design when the slice is decomposed"): the one refusal that names slice 12, `crates/syntax/src/lexer.rs` line 570 (`self.refused("BigInt literal", 12)`), agrees with the design (BigInt is row 12 of section 12) and goes with `story:bigint-values-and-literals`; this story checks that nothing in the sources names slice 12 as a future (Acceptance). `conformance/host/requirements.txt` has three lines pending for slice 12 on `f962c324` (HOST-23, HOST-24, HOST-219); none is pending once `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-values-and-literals` have landed, which `host-requirements-check` with slice 12 delivered verifies (Acceptance).

Design it builds on: section 12 of `docs/design/engine.md` and its block as the close of slice 11 leaves them ("the longest matching prefix wins"; "a case is counted in the slice delivered last among the slices of its lines"; "A case that comes into a slice from one delivered later", its rules 1 to 4); the table of slices (row 12 at line 3676 on `f962c324`) and the block after "Its output on this document:".

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 12` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 12 was merged onto, and `.out/test262-base/runs.tsv` of the wave branch after the last other story of the slice and after the close of slice 11, both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit in parts, each part one pool job (`slot --timeout 30m ... task test262-expected` or its parts as the coordinator makes them). From the failed runs of slice 12 in the base runs, each failing case is read with its first failure and its text: a case that needs a later slice moves to that slice with a token of that slice found in the case or a harness file it includes; a case that fails on a part of slice 12 goes back to the story that owns that part (the list it is on), and a case of `close-slice-11.cases.txt` that fails goes to the owner of slice 11's part; this story waits for their fixes. From the runs of slices delivered after 12, each case that failed in the start runs and passes in every run is sorted by the rule of section 12 named in Context into `docs/plan/slice-12/close-into-12.tsv` (path, the slice it leaves, the line that takes it) or no line.
- `conformance/test262/later-parts.tsv`: the tokens the moves need and the file lacks (for a move to slice 13, `BigInt64Array` and `BigUint64Array` if a case needs them).
- `conformance/test262/moves.tsv`: one line per case whose slice the change moves to a later slice (as many as `close-later.tsv` holds at the end of the wave, 0 by the scan; kind `part`, the token its evidence), five fields, sorted by path.
- `docs/design/engine.md`, section 12: the rule lines of the block for the moves and the lines of `close-into-12.tsv`; a paragraph "Slice 12's cases that need a later slice" with each group by target slice, its count and its reason (or the sentence that none moved), and, by the rule named in Context, the lines that take cases into slice 12 with their count by directory and the slice each case leaves, and the sentence that these have no line of `moves.tsv`; the rows of slice 12, of every slice that gains a case from 12 and of every slice that loses a case to 12 in the table and in the block after "Its output on this document", the lines summing to the totals they had before the change; the sentence on slice 12 under the table with the command that measured it.
- `conformance/test262/sections.txt`: the omission of the BigInt limit, a deviation of swell's own (`docs/design/host-interface.md`: "The draft words no allowance for these outcomes ... The depth, string and BigInt `RangeError`s ... are deviations of swell's own, to be listed as omissions of the sections they touch"; the epic's constraint "A deliberate omission is recorded where the gate reads it"), in the form of the `string-length-limit` lines (`omit sec-applystringornumericbinaryoperator string-length-limit decision-3`, line 95 on `f962c324`; the token `decision-3` is decision 3 of `docs/design/host-interface.md`, section 2, "Creating an agent, and its limits", whose table of limits holds `bigint_bits` at line 181 and which finds no allowance for its outcomes in the draft (line 215), the decision the `string-length-limit` and `parser-nesting-limit` lines already name): `omit sec-bigint-objects bigint-bits-limit decision-3` after the line `path sec-bigint-objects test/built-ins/BigInt/`, and `omit sec-applystringornumericbinaryoperator bigint-bits-limit decision-3` after the line of `string-length-limit` of that section. If `story:swell-num-bigint-core` reports a clause of ECMA-262 that allows the limit, the coordinator takes this item out before the close starts. The file is a source of `expected.digest`, so the lines are written in the same change as `expected.txt`, whose `test262-section` lines of the two sections then count one omission more.
- `conformance/test262/expected.txt` and `conformance/test262/expected.digest`: the lines of the run, in the same change, and the digest of its sources beside them, both written by `task test262-expected`, which `test262-check` compares.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json`, written again by `task site-data`; `12` added to `conformance/slices-delivered.txt`; the epic's counts (316 and 632 to the measured ones), its "32-bit limbs" to the 64-bit limbs of `docs/design/engine.md` decision 6, and its Out of scope line "`Number` and `Math`: slice 4" to "`Number` and `Math`: slice 4, except the BigInt arm of `Number()`" (`story:bigint-json-number-and-joined-cases` writes that arm for the case `built-ins/Number/bigint-conversion.js`); `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test. The three full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m`; a pool job ends after 10 minutes unless it names its time (at most 30 minutes), a single test is terminated at 60 s, the gate's test steps end within 120 s, and a script that measures or waits runs without the `slot` prefix. The unit never runs `slot task check`: the whole gate runs once on the wave branch. No `unsafe`, no third-party crate and no panic are at stake (no engine file is written). No Python in any command; intermediate files in the scratch directory.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/sections.txt` (the two `omit` lines), `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `docs/plan/slice-12/close-into-12.tsv` (new). Order 5, the only story of its order. It depends on every other story of the slice (their lists are what it checks) and on `story:slice-08-conformance-close`, the last close delivered, which wrote the same five files; `story:slice-11-conformance-close` (on the branch of slice 11's plan, not on this one) writes them too and is delivered before this one: the coordinator adds the edge to it when the two branches meet, before this story is ready. `story:swell-num-bigint-core` also writes `docs/design/engine.md`, in decision 6 and "Not checked", not in section 12. Line numbers in this body are those of `f962c324`; every anchor is found by its name. Not written: `conformance/test262/features.txt` (`run BigInt` is there, line 12), `website/data/status.json` (the coordinator's), every source file, `docs/plan/slice-12/` but `close-into-12.tsv`.

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 12 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 12 run and passed; 381 − m cases and 760 − r(m) runs before the cases that come in, with m the cases moved and r(m) their runs; the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (S start, B base, N after): (1) `awk -F'\t' '$2 == "12" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (over `.out/test262-base/runs.tsv` it prints the runs of the cases that move, which the report quotes; over the decomposition's run it printed 682); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "12" && $2 != "12" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing (the 39 cases of `language/literals/bigint` that pass at the start, on the refusal, are among them); (4) every case that comes into slice 12 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "12" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-12/close-into-12.tsv .out/test262/runs.tsv` exits 0; (5) the 4 cases of slice 11's part are counted in slice 12 and pass: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) { n++; if ($2 != "12" || $5 != "Passed") { print $3, $2, $5; bad = 1 } } END { print n; exit bad }' docs/plan/slice-12/close-slice-11.cases.txt .out/test262/runs.tsv` prints `8` and exits 0; (6) `sh docs/plan/slice-12/lists.sh .out/test262-base/runs.tsv` exits 0, and every line of `close-later.tsv` is settled (field 2 a slice number, or a story, `story:<name>`): its case passes in every run after this change, or has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { c[$1] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in c) && $5 != "Passed" && !($3 in m) { print $3, c[$3]; bad = 1 } END { exit bad }' docs/plan/slice-12/close-later.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0. `slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0 and its count of moved cases equals the lines of `conformance/test262/moves.tsv`; after `{ cat conformance/slices-delivered.txt; echo 12; } > .out/slices-delivered-12.txt`, `slot task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-12.txt` exits 0; `git grep -n 'before slice 12' -- crates` prints nothing (16 lines on `f962c324`, each owned by a story of the slice); `git grep -n 'refused("BigInt literal"' -- crates` prints nothing. The omission lines: `grep -cx 'omit sec-bigint-objects bigint-bits-limit decision-3' conformance/test262/sections.txt` and `grep -cx 'omit sec-applystringornumericbinaryoperator bigint-bits-limit decision-3' conformance/test262/sections.txt` each print `1` (`0` on `f962c324`). No pass count of an earlier slice or of a directory line of `conformance/test262/expected.txt` is lower than on the base: after `git show "$BASE:conformance/test262/expected.txt" > .out/expected-base.txt`, `awk 'FILENAME == ARGV[1] { if ($1 == "test262") d[$2] = $7; if ($1 == "test262-slice") s[$2] = $8; next } FILENAME == ARGV[2] { if ($2 != "") gone[$2 + 0] = 1; next } $1 == "test262" && ($2 in d) && $7 < d[$2] { print } $1 == "test262-slice" && ($2 in s) && !(($2 + 0) in gone) && $8 < s[$2] { print }' .out/expected-base.txt docs/plan/slice-12/close-into-12.tsv conformance/test262/expected.txt` prints nothing (field 7 is the passed count of a directory line, field 8 that of a slice line; `close-into-12.tsv` is made even when it stays empty; a slice that gives cases to slice 12 by `close-into-12.tsv`, field 2, is a slice delivered later and loses their passes by rule, so its line is left out; over `f962c324` against itself it prints nothing, and over a copy with one directory's passed count lowered by one it prints that line). The report quotes the output of each check and the features of slice 12's cases that have no `feature` line.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of slice 12 goes back to its owner); the typed arrays of BigInts (slice 13); the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml` (the moves check as it stands); the design text outside section 12.

## As delivered

Delivered on 2026-11-29 by the unit `close12` (`impl/close12`, one commit `ffa8c44e` on the
base `ce8b09cb`), read by one adversary pass and by the coordinator.

- No case of slice 12 needs a later slice: all 381 pass in all 760 runs on the base;
  `moves.tsv`, `later-parts.tsv` and `docs/plan/slice-12/close-later.tsv` gain no line.
- 10 cases (19 runs) come into the slice, listed in `docs/plan/slice-12/close-into-12.tsv`:
  1 from slice 15 (`built-ins/Iterator/prototype/Symbol.iterator/return-val.js`) and 9 from
  slice 19 (the 5 of `staging/sm/BigInt/` by one directory line, and 4 by a line each). The
  slice reads `test262-slice 12 391 779 0 0 391 391 0 0`.
- Two candidates stay in their slice by a `feature` line of slice 15:
  `staging/sm/Iterator/prototype/take-drop-throw-eagerly-on-non-integer.js` and
  `language/statements/for-of/head-await-using-bound-names-in-stmt.js`.
- `conformance/test262/sections.txt` gains two `omit` lines (`sec-bigint-objects` and
  `sec-applystringornumericbinaryoperator`, reason `bigint-bits-limit`), so both sections
  read `incomplete` with every case passing.
- The five tokens of slice 12 in `later-parts.tsv` stay: they are the evidence of 56 of
  the 64 cases earlier closes moved into the slice.
- The slice lines of 15 and 19 change with the cases that leave them: `1093 2168 0 0 1093
  86 1007 0` and `1063 1977 0 0 1063 608 453 2`. The total line does not change.
- The story's own full run: one pool job, 357 s.
