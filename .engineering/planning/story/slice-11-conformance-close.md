---
format: aep.planning-md/3
id: story:slice-11-conformance-close
kind: story
status: implemented
title: 'Every run of slice 11 passes: the cases that need a later slice move by rule lines, and passing cases of later slices come in'
summary: 'The close of slice 11: the full run, the moves with evidence in moves.tsv, cases of later slices that pass come in by dir lines, the lists checked over the base run of the join; section 12 and expected.txt; the two stale slice-11 comments of Map and Set; the epic''s resolver bullet and the waves.md entry for the coordinator. Order 8.'
relations:
- decomposes: epic:slice-11-modules
- depends_on: story:dynamic-import
- depends_on: story:ess-target-module-commands
- depends_on: story:module-determinism-and-emulated-loading
- depends_on: story:cli-module-loader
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
  path: crates/swell/src/builtins/map/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/set/mod.rs
- confidence: cited
  path: docs/design/engine.md
- confidence: inferred
  path: docs/plan/slice-11/close-into-11.tsv
- confidence: cited
  path: docs/plan/slice-11/close-later.tsv
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:10Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:10Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-29T08:47:08Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":1,"review_outcome":2,"verification":1}}, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 11 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12), as `story:slice-10-conformance-close`, `story:slice-09-conformance-close` and `story:slice-08-conformance-close` do. This story makes that move for slice 11 once every other story of the slice has landed, owns the block, its paragraph and its table for these lines, and writes no engine file.

Measured by the decomposition on the base run (the last full run on `f962c324`; `test262-slice 11 1281 1833 0 0 1281 23 1258 0` in `conformance/test262/expected.txt`): the 1,281 cases (1,833 runs) of slice 11 are on the lists of nine stories under `docs/plan/slice-11/` (`sh docs/plan/slice-11/lists.sh .out/test262-base/runs.tsv` prints `slice 1281 lists 1281 incoming 0` and exits 0): 3 + 152 + 193 + 122 + 70 + 240 + 6 + 10 + 485 cases (6 + 291 + 193 + 122 + 70 + 240 + 6 + 10 + 895 runs) on the lists of `story:module-syntax-and-early-errors`, `story:import-call-and-import-meta-syntax`, `story:module-records-loading-and-module-runs`, `story:module-linking-and-evaluation`, `story:module-namespace-objects`, `story:top-level-await`, `story:import-meta`, `story:json-modules` and `story:dynamic-import`; `story:modules-design-text`, `story:module-code-compiles`, `story:ess-target-module-commands`, `story:module-determinism-and-emulated-loading` and `story:cli-module-loader` have none. No case is on a list of this story: the scan (`docs/plan/slice-11/scan.awk`) gives each case to the first story, in the order of the edges, whose closure holds every part it needs (`json-via-namespace.js`, which needs the namespace and the JSON parts, to `story:dynamic-import`), and a case that needs no part to `story:module-syntax-and-early-errors` (`new-await-script-code.js`, a Script that uses `await` as an identifier, passing on the base). `close-later.tsv` is empty: the scan finds no case of slice 11 with a token or a refusal of a slice delivered after 11 (BigInt, binary data, `Atomics`, iterator helpers, `WeakRef`, the Annex B accessors). The 4 cases moved into slice 11 by earlier closes (`moves.tsv`: `assignmenttargettype/direct-import.meta.js`, `parenthesized-import.meta.js`, `global-code/export.js` and `import.js`, from slice 2) are on the lists of orders 1 and 2.

The epic's open question "Which of the 39 features with no `swell-slices` line fall inside this slice" is answered by the block as it stands: a case is counted where its lines put it, and this story adds a `feature` line only if a case of the run needs one to be counted in slice 11. Of the features the slice's cases name, two have no `feature` line in `engine.md`: `globalThis` (11 cases) and `hashbang` (1 case); every one of those cases is counted in slice 11 by another line of the block already (its directory or another feature), so neither needs a line, and the report names both. Two entries of `docs/plan/waves.md`, "What later slices take over", reach this slice. "Slices 2, 9 and 11: a requirement for a stale or foreign handle returned by the host at the return sites of that slice" is `story:modules-design-text`'s and `story:import-meta`'s (HOST-224). "Each slice: the slice number in a refusal message of `swell-syntax` is the reading of the unit that wrote it; check it against the design when the slice is decomposed": checked on `f962c324`: the six refusals that name slice 11 (`crates/syntax/src/parser/expression.rs` lines 1227 and 1228, `statement.rs` lines 238, 245, 246 and 247) are constructs of slice 11 by the block's lines (`dir test/language/import/ 11`, `export/`, `feature dynamic-import 11`, `feature import.meta 11`); no refusal of another construct names 11; two module comments name slice 11 for a part of slice 9 (`crates/swell/src/builtins/map/mod.rs` line 1 and `crates/swell/src/builtins/set/mod.rs` line 1: "The Map objects of slice 11", "The Set objects of slice 11"; `Map` and `Set` are slice 9, `engine.md` section 12, item 9), which this story corrects. The epic's sentence "The command-line host and the runner provide their own loaders" is claimed by `story:cli-module-loader` and `story:module-records-loading-and-module-runs`; its bullet of "Out of scope" ("A real module resolver (URLs, the network, files): the host's; ...") would still exclude the file loader `story:cli-module-loader` builds, so the coordinator rewrites that bullet at the close (Change, "For the coordinator").

Cases of slices delivered after 11 (the order `1,2,3,6,5,7,10,4,9,8,11,12,...`): section 12, "A case that comes into a slice from one delivered later", decides which of them change slice: a case that failed in the start runs and passes in every run on the code of slice 11 and whose `feature` and `flag` lines name no slice delivered after 11 gets a rule line `dir <file> 11` (or `dir <directory>/ 11`), longer than the line that gave it its slice, and no line of `moves.tsv`. Which cases those are is read from the full run after the last wave, not estimated here; cases of slice 19 (`test/staging/`) with `import` or `export` are the likeliest.

The epic's counts (1,277 cases and 1,825 runs, its summary, "Counts" and acceptance 1) are older than the design table (row 11, line 3675 on the base: 1,281 and 1,833) and the gate line; the coordinator rewrites them (Change, "For the coordinator").

Line numbers in this story are those of `f962c324`; anchors are found by name.

## What later slices reuse

Nothing of the engine. The counts of the slices that lose a case to slice 11 or gain one from it move in the table.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 11` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 11 was merged onto and `.out/test262-base/runs.tsv` of the join after the last wave (before this story), both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit (`slot --timeout 30m task test262-expected`, or its parts, each part one pool job). Each failing case of slice 11 in the base runs is read with its first failure: a case that needs a later slice moves to it with a token of that slice found in the case or a file it includes or loads; a case that fails on a part of slice 11 goes back to the story whose list holds it, and this story waits for its fix (the coordinator takes it off that list into `close-later.tsv` only when it moves). From the runs of slices delivered after 11, each case that failed at the start and passes in every run is sorted by the rule named in Context into `docs/plan/slice-11/close-into-11.tsv` (path, the slice it leaves, the line that takes it) or no line.
- `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv` (a token the moves need and the file lacks; the three lines of slice 11, lines 324 to 326, stay: they name the evidence of the 4 cases moved into 11), `docs/design/engine.md` section 12 (the rule lines, a paragraph "Slice 11's cases that need a later slice" with each group, its count and its reason, or the sentence that there is none; the lines of `close-into-11.tsv` with their counts; the rows of slice 11 and of every slice that loses or gains a case in the table and in the block after "Its output on this document"), `conformance/test262/expected.txt` and `conformance/test262/expected.digest` (written by `task test262-expected`, which `test262-check` compares).
- `crates/swell/src/builtins/map/mod.rs` and `crates/swell/src/builtins/set/mod.rs`, line 1 each: "slice 11" becomes "slice 9" (a comment; no code).
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` (`slot --local task site-data`), `11` added to `conformance/slices-delivered.txt`, the epic's counts (1,281 cases and 1,833 runs on `f962c324`, and the numbers this close leaves), `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers, the bullet of the epic's "Out of scope" on a real module resolver, rewritten to read: "A real module resolver (URLs, the network, packages): the host's; the engine only calls the hook (decision 9). The runner and the command-line host provide their own loaders: the command-line host reads module files beside the referring file (`story:cli-module-loader`); `import()` and JSON modules in the command-line host are not in this slice."; and an entry of `docs/plan/waves.md`, "What later slices take over": "A later slice, decided at its decomposition: `import()` and JSON modules in the command-line host (`story:cli-module-loader` runs a module file and its static imports; a dynamic request and a request with the attribute `type` are kept pending by the shell)".
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test; a single test is still terminated at 60 s and the gate's test steps still end within 120 s. The full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m` (a pool job ends after 10 minutes unless it names its time, at most 30 minutes), and a script that measures or waits runs without the `slot` prefix. The unit never runs the gate (`slot --timeout 30m task check`): the whole gate runs once on the wave branch. No Python in any command or committed file; no `cd ... &&` with a write or a delete; intermediate files in the scratch directory. No `unsafe`, no third-party crate and no panic are touched by a comment change. Report: the wall seconds of each part of the full run.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/{moves,later-parts}.tsv`, `conformance/test262/expected.{txt,digest}`, `docs/plan/slice-11/close-into-11.tsv` (new), `docs/plan/slice-11/close-later.tsv` (a line per case this story moves, with the story list it leaves, which the coordinator edits in the same commit), `crates/swell/src/builtins/{map,set}/mod.rs` (line 1 each). The only story of order 8. Not written: every other source file, `conformance/test262/sections.txt` (no line expected to change; if the run shows one, the unit reports it before it writes), `website/data/status.json`, `conformance/slices-delivered.txt`, `docs/plan/waves.md`, the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` (the coordinator).

It depends on every other story of the slice (their lists are what it checks); directly on `story:dynamic-import`, `story:ess-target-module-commands`, `story:module-determinism-and-emulated-loading` and `story:cli-module-loader`, which depend on the rest. `story:modules-design-text` writes sections 3, 4 and 11 of `engine.md` in order 1, long before; no other story of the slice writes `docs/design/`, and no open story of an earlier slice writes section 12 (slices 1 to 10 are delivered: `conformance/slices-delivered.txt` on the base).

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 11 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 11 run and passed; 1,281 cases and 1,833 runs before any case moves or comes in, the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (start, base, after): (1) `awk -F'\t' '$2 == "11" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (`1789` over the base run of `f962c324`: 1,833 runs less the 44 runs of the 23 cases that pass); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "11" && $2 != "11" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 11 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "11" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-11/close-into-11.tsv .out/test262/runs.tsv` exits 0; (5) the lists partition the slice as the stories found it, over the base run of the join before this story, as the close of slice 9 ran it: `sh docs/plan/slice-11/lists.sh .out/test262-base/runs.tsv` exits 0 and its last line reads `slice 1281 lists 1281 incoming 0` (the cases this story moves out or brings in change the run after it, which (2) and (4) check, not the lists). `slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0. After `{ cat conformance/slices-delivered.txt; echo 11; } > .out/slices-delivered-11.txt`, `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-11.txt` exits 0 (`grep -c 'pending slice 11$' conformance/host/requirements.txt` prints `0`; `32` on the base, `33` once `story:modules-design-text` added HOST-224). `grep -rnE 'refuse[_a-z]*\("[^"]*", 11' crates/syntax/src crates/compiler/src | wc -l` prints `0` (`6` on the base) and `git grep -n 'slice 11' -- crates/swell/src/builtins` prints nothing (`2` lines on the base). The report quotes the output of each check.

## Out of scope

Any engine, compiler, parser or runner source file but the two comments (a failing case of a part of slice 11 goes back to its owner); BigInt (slice 12) and the 4 slice-12 cases that use `import()`; the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/plan/waves.md`, `website/data/status.json` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12.

## As delivered

Delivered on `impl/close11` at `466fa846` (base `5f09f906`; `428d2221` the work,
`466fa846` one correction), after one adversary pass
(`review-result:adversary-close11-pass-1`) and the coordinator's read
(`review-result:close11-coordinator-read`). Where the result differs from the text above,
the result holds:

- No case of slice 11 needs a later slice: all 1,281 cases pass in every run on the base
  of the close. `conformance/test262/moves.tsv`, `later-parts.tsv` and `close-later.tsv`
  are unchanged, and there is no file of cases moved out.
- 13 cases of `test/staging/` come in from slice 19, listed in
  `docs/plan/slice-11/close-into-11.tsv` (5 fields a line): the 5 cases of
  `sm/module/` by the line `dir test/staging/sm/module/ 11`, and 8 by a line each
  (`sm/async-functions/` 2, `sm/expressions/` 1, `sm/fields/` 3, `sm/misc/` 1,
  `top-level-await/` 1). 12 failed at the start because no module run was made before
  the slice; `sm/misc/future-reserved-words` failed on 8 refusals of slice 11.
- Two cases that fail at the start and pass now stay in their slice by a `feature` line:
  `language/statements/for-of/head-await-using-bound-names-in-stmt` (slice 15), which
  passes on another parse error than the one it is written for, and
  `language/expressions/dynamic-import/import-attributes/2nd-param-with-undefined`
  (slice 12).
- The numbers: `test262-slice 11 1294 1846 0 0 1294 1294 0 0`; `test262-slice 19 1072
  1994 0 0 1072 607 463 2`; `test262 total 53801 8982 7 44812 38370 6440 2`, as before
  the close. Section 12 of `docs/design/engine.md` holds them.
- The lines of `later-parts.tsv` that name `import.meta`, `import` and `export` stay:
  the moves check reads their first field in the case sources and never compares their
  third field with the parser. Section 12 says the three items name refusals the parser
  no longer makes.
- Added to the story by a ruling of the coordinator: three tests of the ESS conformance
  target (`conformance/ess/src/target.rs`). An `import()` request stays recorded and its
  promise pending while the await of a module load answers the module's own request;
  two `import()` requests around a module request both stay recorded; an `import()` of
  a module body is recorded with that module as its referrer and the await answers it
  as a stated load. The last holds what the target does; the model's comment says a
  script or a realm (`story:the-host-model-states-the-module-referrer-of-an-import-call`,
  a backlog draft).
- No check compares `close-into-11.tsv` with the block
  (`story:a-close-check-compares-the-incoming-lines-with-the-block`, a backlog draft).
- The coordinator's part on the join: `11` in `conformance/slices-delivered.txt`, the
  site's data, the epic's counts and its bullet on a module resolver, the entry of
  `docs/plan/waves.md`, the numbers of `AGENTS.md` and `README.md`, the changelog.
