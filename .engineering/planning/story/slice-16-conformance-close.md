---
format: aep.planning-md/3
id: story:slice-16-conformance-close
kind: story
status: draft
title: 'Close slice 16: the joint cases, the typed-array cases, determinism and the design''s counts'
summary: 'The close of slice 16: 4 joint cases checked, 2 cases that need slice 13 settled, the determinism corpus, section 12 and the gate line; order 2.'
relations:
- decomposes: epic:slice-16-weak-references
- depends_on: story:weak-ref-and-kept-objects
- depends_on: story:finalization-registry-and-cleanup-jobs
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
  path: crates/swell/tests/determinism.rs
- confidence: cited
  path: docs/design/engine.md
- confidence: inferred
  path: docs/plan/slice-16/close-into-16.tsv
- confidence: cited
  path: docs/plan/slice-16/close-later.tsv
- confidence: inferred
  path: docs/plan/slice-16/incoming.tsv
revision: 10
---
## Context

The epic asks every run of slice 16 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12), as `story:slice-11-conformance-close` does. This story is the close of slice 16: it checks the cases that name both `WeakRef` and `FinalizationRegistry` (which pass only when `story:weak-ref-and-kept-objects` and `story:finalization-registry-and-cleanup-jobs` are both in), settles the two cases that need typed arrays, adds the determinism check of the epic's acceptance 5, takes in the cases of later slices that now pass, owns section 12 of the design for these lines, and writes no engine file.

Measured by the decomposition on the base run (the last full run on `ce8b09cb`; `test262-slice 16 82 164 0 0 82 0 82 0` in `conformance/test262/expected.txt`): the 82 cases (164 runs) of slice 16 are on the lists of `docs/plan/slice-16/` (`sh docs/plan/slice-16/lists.sh .out/test262-base/runs.tsv` prints `slice 82 lists 82 incoming 0` and exits 0): 31, 45 and 4 cases on `story-weak-ref.cases.txt`, `story-registry.cases.txt` and `story-close.cases.txt`, and 2 on `close-slice-13.cases.txt`; `close-later.tsv` is empty. The 4 cases of this story's list name both globals (`built-ins/WeakRef/prototype/deref/this-does-not-have-internal-target-throws.js`, `built-ins/FinalizationRegistry/target-not-callable-throws.js`, `built-ins/FinalizationRegistry/prototype/register/this-does-not-have-internal-target-throws.js`, `built-ins/FinalizationRegistry/prototype/unregister/this-does-not-have-internal-cells-throws.js`): each calls a method of one with an instance of the other as `this`, 8 runs, all failing on the base. The 2 cases of `close-slice-13.cases.txt`, `built-ins/Map/valid-keys.js` and `built-ins/Set/valid-values.js`, build `Int32Array`, `Uint32Array`, `BigInt64Array` and `BigUint64Array` (4 runs, all failing on `Int32Array is not defined`) and then a `WeakRef` as a key: they are slice 16's by the feature `WeakRef` and need slice 13 (needs of slice 13: the four constructors, each given an array of Numbers or BigInts). The 15 cases with the feature `host-gc-required` are all `test/staging/` cases counted in slice 19; their first failure on the base is `$262.gc` missing (`TypeError: the value is not a function`, 10 of them) or `ArrayBuffer` or `Uint8Array` missing (5).

No entry of `docs/plan/waves.md`, "What later slices take over", names slice 16. A search of the tree for `WeakRef`, `FinalizationRegistry`, `ClearKeptObjects` and `slice 16` finds the epics of slices 9 and 10 that leave `WeakRef`, `FinalizationRegistry`, `$262.gc` and the cleanup jobs to this slice, the `bigint` stories' fault-table rows for `new WeakRef(1n)`, the comment in `crates/swell/src/host/jobs.rs` that `story:weak-ref-and-kept-objects` replaces, and the five pending requirements; the stories hold each.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 16` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 16 was merged onto and `.out/test262-base/runs.tsv` of the join after the last wave (before this story), both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit (`slot --timeout 30m task test262-expected`, or its parts, each part one pool job). The 4 cases of `story-close.cases.txt` are checked by `sh docs/plan/slice-16/check.sh docs/plan/slice-16/story-close.cases.txt .out/test262-base/runs.tsv .out/test262/runs.tsv`. A case that fails on a part of `WeakRef` or `FinalizationRegistry` goes back to the story whose list holds it (the coordinator takes it off that list into `close-later.tsv` only when it moves). The 2 cases of `close-slice-13.cases.txt` are checked once slice 13 is on the base of this story; if slice 13 is not, the coordinator moves them to slice 13 by a rule line `dir test/built-ins/Map/valid-keys.js 13` and `dir test/built-ins/Set/valid-values.js 13`, a line each in `moves.tsv` and `later-parts.tsv` with the token `Int32Array`, and a line each in `close-later.tsv` (design question 7 of the report). From the runs of slices delivered after 16, each case that failed at the start and passes in every run and whose `feature` and `flag` lines name no slice delivered after 16 (the cases with the feature `host-gc-required` are the likely ones) is sorted by the rule of section 12, "A case that comes into a slice from one delivered later", into `docs/plan/slice-16/close-into-16.tsv` (path, the slice it leaves, the line that takes it) and `docs/plan/slice-16/incoming.tsv` (path), or no line.
- `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv` (the two lines of slice 16, lines 349 and 350 on `ce8b09cb`, stay), `docs/design/engine.md` section 12 (the rule lines, a paragraph "Slice 16's cases that need a later slice" with each group, its count and its reason, or the sentence that there is none; the lines of `close-into-16.tsv` with their counts; the rows of slice 16 and of every slice that loses or gains a case in the table and in the block after "Its output on this document"), `conformance/test262/expected.txt` and `conformance/test262/expected.digest` (written by `task test262-expected`, which `test262-check` compares).
- Determinism, the epic's acceptance 5: `crates/swell/tests/determinism.rs`, the `CORPUS` of scripts gets two scripts, one that makes objects and Symbols, holds them with `WeakRef`, registers them in a `FinalizationRegistry` with held values and unregister tokens, drops them and reads `deref()` after a `collect()` of the corpus's calls, and one whose registry cell is emptied and whose job the test host runs with `run_job`; the test that runs the corpus in two agents of one process and in two processes, in both collection modes, compares the transcripts, hook calls and held values of every cleanup job included. No new test: the existing ones read the longer corpus.
- `conformance/host/requirements.txt` is read, not written: after the two stories `grep -c 'pending slice 16' conformance/host/requirements.txt` prints `0` (5 on `ce8b09cb`: HOST-87, HOST-89, HOST-130, HOST-131, HOST-134), and `task host-requirements-check` exits 0.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` (`slot --local task site-data`), `16` added to `conformance/slices-delivered.txt`, the epic's counts, `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers, and the entry of `docs/plan/waves.md` for slice 16.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test; a single test is still terminated at 60 s and the gate's test steps still end within 120 s. The full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m` (a pool job ends after 10 minutes unless it names its time, at most 30 minutes), and a script that measures or waits runs without the `slot` prefix. The unit never runs the gate (`slot --timeout 30m task check`): the whole gate runs once on the wave branch. No Python in any command or committed file; no `unsafe`, no third-party crate and no panic are touched by a corpus entry, a table and a design text. Intermediate files in the scratch directory. Report: the wall seconds of each part of the full run.

## Parallel work

Order 2: the only story of it. It depends on both stories of order 1. Nothing else of the slice writes section 12 of `docs/design/engine.md`, `conformance/test262/` or `crates/swell/tests/determinism.rs`. The text of sections 11 and 18 of the design that the stories need is written before order 1 (the report). The close of slice 16 and the closes of the other slices of the same wave all write section 12 and the files of the gate line; the coordinator orders them when the plan branches meet.

Needs of other slices: slice 13 (the four typed array constructors for the 2 cases of `close-slice-13.cases.txt`); slice 19 (the 15 `host-gc-required` cases it counts stay its own unless this story takes them in).

## Requirements

No host requirement of its own; it checks that none is pending for slice 16.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/{moves,later-parts}.tsv`, `conformance/test262/expected.{txt,digest}`, `docs/plan/slice-16/close-into-16.tsv` and `docs/plan/slice-16/incoming.tsv` (new, when a case comes in), `docs/plan/slice-16/close-later.tsv` (a line per case this story moves, which the coordinator edits in the same commit that takes it off its list), `crates/swell/tests/determinism.rs` (the two corpus entries). Not written: every other source file, `conformance/test262/sections.txt` (no line expected to change; if the run shows one, the unit reports it before it writes), `website/data/status.json`, `conformance/slices-delivered.txt`, `docs/plan/waves.md`, the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` (the coordinator).

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 16 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 16 run and passed; 82 cases and 164 runs before any case moves or comes in, the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (start, base, after): (1) `awk -F'\t' '$2 == "16" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (`164` over the base run of `ce8b09cb`: every run of the slice fails there); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "16" && $2 != "16" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 16 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "16" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-16/incoming.tsv .out/test262/runs.tsv` exits 0 (an absent `incoming.tsv` is an empty file); (5) `sh docs/plan/slice-16/lists.sh .out/test262-base/runs.tsv` exits 0 and prints `slice 82 lists 82 incoming 0` before any case moves, and over the run after the change with the moves and the incoming lines the sum of the lists equals the count of the line `test262-slice 16`. The determinism corpus holds the two entries and is read by the existing tests in both modes: `cargo nextest run --locked -p swell --test main -E 'test(/^determinism::/)'` and the same with `--features collect-every-safe-point` exit 0, and `git diff --stat "$BASE"..HEAD -- crates/swell/tests/determinism.rs` shows only added lines of the corpus (`BASE` the commit the unit's branch was cut at). `grep -c 'pending slice 16' conformance/host/requirements.txt` prints `0` and `slot task host-requirements-check` exits 0. `sh taskfiles/test-main.sh check` exits 0. The report names the cases that came in and the cases that moved, each with its line.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of `WeakRef` or `FinalizationRegistry` goes back to its owner); the typed array constructors (slice 13); the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/plan/waves.md`, `website/data/status.json` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12.
