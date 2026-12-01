---
format: aep.planning-md/3
id: story:slice-13-conformance-close
kind: story
status: active
title: 'Every run of slice 13 passes: the joint cases checked, moves by rule lines, section 12 and expected.txt'
summary: close-joint.cases.txt (14 cases) checked, close-later.tsv settled, close-into-13.tsv, section 12 and expected.txt; order 4.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:array-buffer
- depends_on: story:float16-and-element-codecs
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
- depends_on: story:data-view-get-and-set
- depends_on: story:typed-array-from-and-of
- depends_on: story:typed-array-search-and-join
- depends_on: story:typed-array-callback-methods
- depends_on: story:typed-array-find-methods
- depends_on: story:typed-array-map-and-filter
- depends_on: story:typed-array-slice-and-subarray
- depends_on: story:typed-array-set
- depends_on: story:typed-array-fill-copywithin-reverse
- depends_on: story:typed-array-sort-and-copies
- depends_on: story:uint8-array-base64-and-hex
- depends_on: story:typed-arrays-in-other-builtins
- depends_on: story:slice-12-conformance-close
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
- confidence: inferred
  path: crates/swell/src/builtins/array
- confidence: inferred
  path: crates/swell/src/builtins/array_buffer
- confidence: inferred
  path: crates/swell/src/builtins/data_view
- confidence: inferred
  path: crates/swell/src/builtins/function.rs
- confidence: inferred
  path: crates/swell/src/builtins/object
- confidence: inferred
  path: crates/swell/src/builtins/typed_array
- confidence: inferred
  path: crates/swell/src/interp
- confidence: inferred
  path: crates/swell/src/object/ordinary.rs
- confidence: inferred
  path: crates/swell/src/ops
- confidence: cited
  path: docs/design/engine.md
- confidence: inferred
  path: docs/plan/slice-13/close-into-13.tsv
- confidence: inferred
  path: docs/plan/slice-13/close-later.tsv
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:20Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:20Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 13 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12; the epic's acceptance), as the closes of slices 8, 9, 11 and 12 do. This story makes that check for slice 13 once every other story of the slice has landed, checks the 14 cases that read the parts of two stories, owns the block, its paragraph and its table for these lines, and writes no engine file.

Measured by the decomposition on `ce8b09cb`: the line `test262-slice 13 3066 6088 0 0 3066 0 3066 0` of `conformance/test262/expected.txt` (line 235) and row 13 of the table of section 12 (line 3905: 3,066 and 6,088) agree; every one of the 3,066 cases fails, since no `ArrayBuffer`, typed array or `DataView` can be made. The scan `docs/plan/slice-13/scan.awk` (its head gives the commands and the parts; its assignment is `docs/plan/slice-13/scan.tsv`) puts 3,052 cases on the lists of the 16 other stories (`story-<name>.cases.txt`) and 14 on `docs/plan/slice-13/close-joint.cases.txt`: the cases that call a method of one story and a method of another on a value that is a plain typed array (`toReversed`, `toSorted` and `with` `this-value-invalid` with a `forEach` call, 3; `setFromBase64` and `setFromHex` with `subarray` or `fill`, 3; `set` with `join`, 2; `slice` or `lastIndexOf` with `fill`, 2; `from` into itself with `set`, 2; `sort/stability` with `reverse`, 1; `Array.prototype.toLocaleString` over a resizable buffer with `join`, 1), so that no one story holds every part they read. A call whose receiver is a plain array of the file or of a harness list is not such a call: the scan skips it. They pass once the stories are in; this story checks them, and a case that still fails is a defect in the file of one story, fixed here in that file by the smallest change, with the story named in the commit message. `docs/plan/slice-13/close-later.tsv` is empty: no case of the slice needs a later slice by the scan (a mention of `SharedArrayBuffer`, `Atomics`, an Iterator helper, `DisposableStack`, `WeakRef`, `FinalizationRegistry` or `$262.gc` outside a `typeof` guard would put it there; none does); the coordinator adds to it, in the same commit, each case it takes off a story list during the wave, with the slice or the story that takes it and one reason, and `conformance/test262/moves.tsv` has no line for slice 13 then. No case is on no list and none on two: `sh docs/plan/slice-13/lists.sh <the run's runs.tsv>` prints `slice 3066 lists 3066 incoming 0`, exit 0, over the base run (the sum is 147 + 5 + 725 + 71 + 458 + 111 + 231 + 240 + 156 + 174 + 167 + 102 + 143 + 81 + 65 + 176 + 14).

The epic's open question, "Which of the 39 features with no `swell-slices` line fall inside this slice": the scan finds no case of slice 13 whose only link to the slice is such a feature; the cases of `test/built-ins/Uint8Array/` (65), `Math/f16round` (5) and the harness cases come in by a `dir` or a `feature` line that exists. The close reads `conformance/test262/features.txt` against the cases of slice 13 once more after the stories (the feature lines of the 3,066 cases that no `feature` line of the block names) and reports the list, or the sentence that there is none.

Cases of slices delivered after 13: section 12, "A case that comes into a slice from one delivered later", decides which of them change slice: a case that failed in the start runs and passes in every run on the code of slice 13 and whose `feature` and `flag` lines name no slice delivered after 13 gets a rule line `dir <file> 13`, or `dir <directory>/ 13` when every case of the directory is one, and no line of `moves.tsv`. Slices 14 and 15 to 19 hold cases that name a typed array or a buffer (the Atomics cases of 14 on `SharedArrayBuffer`, the staging cases of 19); which of them come in is read from the full run after the stories, not guessed here. `docs/plan/slice-13/close-into-13.tsv` (path, the slice it leaves, the line that takes it) holds them. The staging cases of slice 19 that read slice 13 only (the story `staging-reread-after-slices-13-to-18` of slice 19 holds them in its `later-13.cases.txt`) are among them when they pass: those that pass in every run on the code of slice 13 come into slice 13 through `close-into-13.tsv` and leave slice 19's list, and the story of slice 19 depends on this close and drops the cases this close moved; the edge between the two is the coordinator's.

Design it builds on: section 12 of `docs/design/engine.md` and its block as the close of slice 12 leaves them ("the longest matching prefix wins"; "a case is counted in the slice delivered last among the slices of its lines"; "A case that comes into a slice from one delivered later"); the table of slices (row 13 at line 3905 on `ce8b09cb`) and the block after "Its output on this document".

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 13` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 13 was merged onto, and `.out/test262-base/runs.tsv` of the wave branch after the last other story of the slice, both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit in parts, each part one pool job (`slot --timeout 30m ... task test262-expected` or its parts as the coordinator makes them). From the failed runs of slice 13 in the base runs, each failing case is read with its first failure and its text: a case of one of the 16 lists goes back to the story that owns it, the unit waits for its fix; a case of `close-joint.cases.txt` is fixed here, in the file where the defect is, by the smallest change, naming the story whose file it was (a helper that two stories each wrote in their own file as a free `fn` stands as each story wrote it: the close names a duplicate left between stories in its report and does not merge them; the byte copy and the byte pair are not duplicates, they are the one `copy_data_block_bytes` and the one `get_value_from_buffer` / `set_value_in_buffer`). A case that needs a later slice moves to that slice with a token of that slice found in the case or a harness file it includes.
- A run that passed before and fails on the join (a case outside the part runs of the stories, the four `guard-*.cases.txt` lists and the earlier slices' tests) goes back to the story whose merge the join added: the fix names that story in its commit message, and the close does not change that story's list. Each story's own acceptance holds the run of its part (its list and its guard list); the join holds every other run. A test of an earlier slice that the join turns red is named in the report with the change that keeps its subject, and its file is in this story's writes.
- The realm walk: `crates/swell/tests/builtins_symbol_values.rs` splits the walk over the realm into the parts of `WALK_PARTS`; the stories add about as many places as the realm held before slice 13 (the three constructors, `%TypedArray%`, twelve constructors of typed arrays with their prototypes, `DataView`, `ArrayBuffer` and some 200 functions). The number of parts is the one the comment above `WALK_PARTS` states: the smallest number from 2 to `MOST_PARTS` (8) for which the slowest part, measured alone, is at most four fifths of its bound in each of three cells, 1.2 CPU seconds in the default mode, 1.6 in the collect mode at its gate count and 2.0 there at its full count. The close measures the slowest part at the join in each cell (`cargo nextest` through `slot`, the ten slowest tests printed), raises `WALK_PARTS` and regenerates `crates/swell/tests/fixtures/realm_places.txt` and the sizes assert when a part is over, and reports the readings (reported figures: CPU seconds depend on the build node's load, so the check is not a number). Past 8 parts it reports and goes no further: the coordinator files a story for the walk.
- `conformance/test262/later-parts.tsv`: the tokens the moves need and the file lacks (none by the scan).
- `conformance/test262/moves.tsv`: one line per case whose slice the change moves to a later slice (as many as `close-later.tsv` holds at the end of the wave, 0 by the scan; kind `part`, the token its evidence), five fields, sorted by path.
- `docs/design/engine.md`, section 12: the rule lines of the block for the moves and the lines of `close-into-13.tsv`; a paragraph "Slice 13's cases that need a later slice" with each group by target slice, its count and its reason (or the sentence that none moved), and, by the rule named in Context, the lines that take cases into slice 13 with their count by directory and the slice each case leaves, and the sentence that these have no line of `moves.tsv`; the rows of slice 13, of every slice that gains a case from 13 and of every slice that loses a case to 13 in the table and in the block after "Its output on this document", the lines summing to the totals they had before the change; the sentence on slice 13 under the table with the command that measured it.
- `conformance/test262/sections.txt`: no new omission is decided by the decomposition. `story:array-buffer` records the `RangeError` of an over-budget resize and transfer as decision 4's reading, not a deviation; if a clause of ECMA-262 turns out not to allow an outcome the stories chose (the step budget of a typed array loop, a `RangeError` on `new Float64Array(2 ** 30)` that the draft allows as an implementation-defined `CreateByteDataBlock` failure), the close writes the `omit` line in the form of the `string-length-limit` lines with the token `decision-3`, in the same change as `expected.txt`.
- `conformance/test262/expected.txt` and `conformance/test262/expected.digest`: the lines of the run, in the same change, and the digest of its sources beside them, both written by `task test262-expected`, which `test262-check` compares.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json`, written again by `task site-data`; `13` added to `conformance/slices-delivered.txt`; the epic's counts (3,042 and 6,040) to the measured ones (3,066 and 6,088 on `ce8b09cb`, then those the table states after the moves); `docs/design/host-interface.md` (HOST-230 to HOST-232 from `for-coordinator.md`) and `docs/design/engine.md` outside section 12 (the binary-data design text, in `for-coordinator.md`); `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers; the "What later slices take over" entries of `docs/plan/waves.md` that name slice 13: none on `ce8b09cb`, and the four source places that name it (`crates/swell/src/builtins/iterator.rs`, the doc line of the `next` function "A typed array (step 8) is slice 13"; `crates/swell/src/ops/conversion.rs`, the `expect(dead_code, reason = "typed arrays: slice 13")` on `canonical_numeric_index_string`; the delivered stories on `Math.f16round`, `%TypedArray%.prototype.sort` and `detachArrayBuffer`) go with `story:typed-array-ground`, `story:array-buffer`, `story:float16-and-element-codecs` and `story:typed-array-sort-and-copies`; this story checks that no source names slice 13 as a future (Acceptance).
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test. The three full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m`; a pool job ends after 10 minutes unless it names its time (at most 30 minutes), a single test is terminated at 60 s, the gate's test steps end within 120 s, and a script that measures or waits runs without the `slot` prefix. The unit never runs `slot task check`: the whole gate runs once on the wave branch. A fix in the file of another story keeps that story's standing rules: no `unsafe`, no third-party crate, no panic, `core::` and `alloc::` paths, a step per element or per 64 bytes, a charge before an allocation. No Python in any command; intermediate files in the scratch directory.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv`, `conformance/test262/sections.txt` (only if an omission is decided), `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `docs/plan/slice-13/close-into-13.tsv` (new), `docs/plan/slice-13/close-later.tsv` (the coordinator's lines), and, only where a case of `close-joint.cases.txt` or a join failure shows a defect, the file where it is, as `crates/swell/src/builtins/typed_array/*.rs`, `crates/swell/src/builtins/data_view/*.rs` and `crates/swell/src/builtins/array_buffer/*.rs` (named in the commit message with the story that wrote it), `crates/swell/tests/builtins_symbol_values.rs` and `crates/swell/tests/fixtures/realm_places.txt` (`WALK_PARTS`, generated), and the files `story:typed-arrays-in-other-builtins` may write (`crates/swell/src/builtins/array/`, `builtins/object/`, `builtins/function.rs`, `ops/`, `interp/`, `object/ordinary.rs`) where a case of `close-joint.cases.txt` or a join failure shows a defect there, with the single-function rule of that story. Order 4, the only story of its order. It depends on every other story of the slice (their lists are what it checks) and on `story:slice-12-conformance-close`, the last close delivered before it, which wrote the same `conformance/test262/` files (the close of slice 11 is behind that one). Line numbers in this body are those of `ce8b09cb`; every anchor is found by its name. Not written: `conformance/test262/features.txt`, `website/data/status.json` (the coordinator's), every other source file, `docs/plan/slice-13/` but the two files named.

## Acceptance

The text of `docs/design/` that the coordinator puts in after the merge is not needed by any check here; the checks that read `docs/design/engine.md` read section 12, which this story writes.

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 13 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 13 run and passed; 3,066 − m cases and 6,088 − r(m) runs before the cases that come in, with m the cases moved and r(m) their runs, 0 and 0 by the scan; the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (S start, B base, N after): (1) `awk -F'\t' '$2 == "13" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (over `.out/test262-base/runs.tsv` it prints the runs of the cases that move, which the report quotes; over the decomposition's run it printed 6,088); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "13" && $2 != "13" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing (the four `guard-*.cases.txt` lists, 8,268 cases that pass on the base, are among them); (4) every case that comes into slice 13 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "13" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-13/close-into-13.tsv .out/test262/runs.tsv` exits 0; (5) the 14 cases of the joint list are counted in slice 13 and pass: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) { n++; if ($2 != "13" || $5 != "Passed") { print $3, $2, $5; bad = 1 } } END { print n; exit bad }' docs/plan/slice-13/close-joint.cases.txt .out/test262/runs.tsv` prints the number of their runs (28 if each runs in both modes; the exact count is printed and quoted) and exits 0; (6) `sh docs/plan/slice-13/lists.sh .out/test262-base/runs.tsv` exits 0 and prints `slice 3066 lists 3066 incoming 0`, and every line of `close-later.tsv` is settled (field 2 a slice number, or a story, `story:<name>`): its case passes in every run after this change, or has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { c[$1] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in c) && $5 != "Passed" && !($3 in m) { print $3, c[$3]; bad = 1 } END { exit bad }' docs/plan/slice-13/close-later.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0. Each story's own check holds on the join: for each `docs/plan/slice-13/story-<name>.cases.txt`, `sh docs/plan/slice-13/check.sh <list> .out/test262-start/runs.tsv .out/test262/runs.tsv` prints no line `failing`, `regressed` or `missing`.

`slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0 and its count of moved cases equals the lines of `conformance/test262/moves.tsv`; after `{ cat conformance/slices-delivered.txt; echo 12; echo 13; } > .out/slices-delivered-13.txt`, `slot task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-13.txt` exits 0 (HOST-11 and HOST-122, pending slice 13 on `ce8b09cb`, are delivered by `story:array-buffer`; HOST-230 and HOST-231 by `story:array-buffer`, HOST-232 by `story:typed-array-ground`, each in the file the coordinator wrote into `docs/design/host-interface.md` from `for-coordinator.md`: the coordinator runs this check after that text is in); `git grep -n 'before slice 13' -- crates` prints nothing (0 lines on `ce8b09cb`); `git grep -n 'slice 13' -- crates` prints no line that names slice 13 as a future (2 lines on `ce8b09cb`, in `builtins/iterator.rs` and `ops/conversion.rs`, each owned by a story of the slice). The sections: `grep -c '^omit .* decision-3$' conformance/test262/sections.txt` prints the same count as on the base plus the omissions the close decided and reported. No pass count of an earlier slice or of a directory line of `conformance/test262/expected.txt` is lower than on the base: after `git show "$BASE:conformance/test262/expected.txt" > .out/expected-base.txt`, `awk 'FILENAME == ARGV[1] { if ($1 == "test262") d[$2] = $7; if ($1 == "test262-slice") s[$2] = $8; next } FILENAME == ARGV[2] { if ($2 != "") gone[$2 + 0] = 1; next } $1 == "test262" && ($2 in d) && $7 < d[$2] { print } $1 == "test262-slice" && ($2 in s) && !(($2 + 0) in gone) && $8 < s[$2] { print }' .out/expected-base.txt docs/plan/slice-13/close-into-13.tsv conformance/test262/expected.txt` prints nothing (`close-into-13.tsv` is made even when it stays empty; a slice that gives cases to slice 13 by `close-into-13.tsv`, field 2, is a slice delivered later and loses their passes by rule, so its line is left out). The realm walk: the gate's tests of `builtins_symbol_values` pass at the committed `WALK_PARTS` (`slot task test` of `-p swell` reads the three cells of the comment above `WALK_PARTS`), and the report quotes the slowest part in each of the three cells (1.2, 1.6 and 2.0 CPU seconds are the bounds) as reported figures; with more than 8 parts needed the report says so and the coordinator files a story. The report quotes the output of each check, the features of slice 13's cases that have no `feature` line of the block, the duplicates left between stories, and the earlier-slice tests the join turned red with the story each went back to (or the sentence that none did).

## Out of scope

Any engine, compiler, parser or runner source file outside the defects that the 14 joint cases and the join show in a file of a story of this slice; the shared memory and `Atomics` (slice 14); the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `conformance/slices-delivered.txt` and `docs/design/` outside section 12 (the coordinator); `taskfiles/test262.yml` (the moves check as it stands).

## As delivered

Delivered on 2026-11-30 by the unit `close13` (`impl/close13`: `4d53363b`, on the base
`32c5b36a`), read by the coordinator.

- Every case of the slice passes in every run: `test262-slice 13 3206 6361 0 0 3206 3206 0
  0`. Before the cases that come in the line read `3066 6088 0 0 3066 3066 0 0`.
- 140 cases (273 runs) come in from slice 19, the cases of
  `docs/plan/slice-19/later-13.cases.txt`, by 134 lines of the block (two directory lines,
  `test/staging/sm/ArrayBuffer/` and `test/staging/sm/DataView/`, and 132 file lines);
  `docs/plan/slice-13/close-into-13.tsv` lists them. Slice 19 counts 923 cases and 1,704
  runs after it.
- No case moves to a later slice: `moves.tsv`, `later-parts.tsv` and `close-later.tsv` are
  unchanged. The 14 joint cases pass in their 28 runs.
- 14 candidates stay in their slice (2 of slice 16, 1 of slice 18, 11 of slice 15).
- `sections.txt` gains no line. The file has no section for the typed arrays.
- The walk of the realm stays at two parts (519 places, 267 and 252).
- `crates/swell/src/realm/intrinsics.rs`: the reason of the mark `expect(dead_code)` on
  `Intrinsic::TypedArray` and `TypedArrayPrototype` names no slice; nothing reads the two
  variants by name.
- The features of the slice's cases with no `feature` line of the block: `cross-realm` 22,
  `change-array-by-copy` 11, `Array.prototype.values` 3, `Array.prototype.flatMap` 2,
  `array-find-from-last` 2; none is the only link of a case to the slice.
- Duplicates left between stories: `index_of` of `set.rs` and `index_of_number` of
  `search.rs` (the same cast); `argument` of `base64.rs` and of `object/mod.rs`.
- Known limit, not built: the own keys of a typed array of 2^32 elements or more end in
  `Terminated(EngineFault)`.
