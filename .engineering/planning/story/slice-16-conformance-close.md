---
format: aep.planning-md/3
id: story:slice-16-conformance-close
kind: story
status: active
title: 'Close slice 16: the joint cases, the typed-array cases, determinism and the design''s counts'
summary: 'The close of slice 16: 4 joint cases checked, 2 cases that need slice 13 settled, the determinism corpus, section 12 and the gate line; order 2.'
relations:
- decomposes: epic:slice-16-weak-references
- depends_on: story:weak-ref-and-kept-objects
- depends_on: story:finalization-registry-and-cleanup-jobs
- depends_on: story:slice-13-conformance-close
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
- confidence: cited
  path: docs/plan/slice-16/story-close.cases.txt
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:00:42Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:00:42Z", actor: "human:operator", revision: 13, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 16 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12), as `story:slice-11-conformance-close` does. This story is the close of slice 16: it checks the cases that name both `WeakRef` and `FinalizationRegistry` (which pass only when `story:weak-ref-and-kept-objects` and `story:finalization-registry-and-cleanup-jobs` are both in), settles the two cases that need typed arrays, adds the determinism check of the epic's acceptance 5, takes in the cases of later slices that now pass, owns section 12 of the design for these lines, and writes no engine file.

Measured by the decomposition on the base run (the last full run on `ce8b09cb`; `test262-slice 16 82 164 0 0 82 0 82 0` in `conformance/test262/expected.txt`): the 82 cases (164 runs) of slice 16 are on the lists of `docs/plan/slice-16/` (`sh docs/plan/slice-16/lists.sh .out/test262-base/runs.tsv` prints `slice 82 lists 82 incoming 0` and exits 0): 31, 45 and 4 cases on `story-weak-ref.cases.txt`, `story-registry.cases.txt` and `story-close.cases.txt`, and 2 on `close-slice-13.cases.txt`; `close-later.tsv` is empty. The 4 cases of this story's list name both globals (`built-ins/WeakRef/prototype/deref/this-does-not-have-internal-target-throws.js`, `built-ins/FinalizationRegistry/target-not-callable-throws.js`, `built-ins/FinalizationRegistry/prototype/register/this-does-not-have-internal-target-throws.js`, `built-ins/FinalizationRegistry/prototype/unregister/this-does-not-have-internal-cells-throws.js`): each calls a method of one with an instance of the other as `this`, 8 runs, all failing on the base. The 2 cases of `close-slice-13.cases.txt`, `built-ins/Map/valid-keys.js` and `built-ins/Set/valid-values.js`, build `Int32Array`, `Uint32Array`, `BigInt64Array` and `BigUint64Array` (4 runs, all failing on `Int32Array is not defined`) and then a `WeakRef` as a key: they are slice 16's by the feature `WeakRef` and need slice 13 (needs of slice 13: the four constructors, each given an array of Numbers or BigInts). The 15 cases with the feature `host-gc-required` are all `test/staging/` cases counted in slice 19; their first failure on the base is `$262.gc` missing (`TypeError: the value is not a function`, 10 of them) or `ArrayBuffer` or `Uint8Array` missing (5).

No entry of `docs/plan/waves.md`, "What later slices take over", names slice 16. A search of the tree for `WeakRef`, `FinalizationRegistry`, `ClearKeptObjects` and `slice 16` finds the epics of slices 9 and 10 that leave `WeakRef`, `FinalizationRegistry`, `$262.gc` and the cleanup jobs to this slice, the `bigint` stories' fault-table rows for `new WeakRef(1n)`, the comment in `crates/swell/src/host/jobs.rs` that `story:weak-ref-and-kept-objects` replaces, and the five pending requirements; the stories hold each.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 16` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 16 was merged onto and `.out/test262-base/runs.tsv` of the join after the last wave (before this story), both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit (`slot --timeout 30m task test262-expected`, or its parts, each part one pool job). The 4 cases of `story-close.cases.txt` are checked by `sh docs/plan/slice-16/check.sh docs/plan/slice-16/story-close.cases.txt .out/test262-base/runs.tsv .out/test262/runs.tsv`. A case that fails on a part of `WeakRef` or `FinalizationRegistry` goes back to the story whose list holds it (the coordinator takes it off that list into `close-later.tsv` only when it moves). The 2 cases of `close-slice-13.cases.txt` are checked with the rest: the typed array constructors of slice 13 are on this story's base (a precondition, under Acceptance; the coordinator starts the close only then), and the two cases stay in slice 16 (design question 7 of the report, option A). From the runs of slices delivered after 16, each case that failed at the start and passes in every run and whose `feature` and `flag` lines name no slice delivered after 16 is sorted by the rule of section 12, "A case that comes into a slice from one delivered later". A case that comes in is a line of `docs/plan/slice-16/close-into-16.tsv` (path, the slice it leaves, the line that takes it; the one file for cases that come in, as `close-into-11.tsv` and `close-into-12.tsv` are for slices 11 and 12) and a line of `docs/plan/slice-16/story-close.cases.txt`, in the same commit. The 15 cases with the feature `host-gc-required` (all `test/staging/sm/`, counted in slice 19; first failure on the base `$262.gc` missing for 10, `ArrayBuffer` or `Uint8Array` missing for 5) are each named in the report as in (a line of `close-into-16.tsv`) or out, with its first failure in the run after this change; a case that passes in every run and names no later slice's feature is in.
- `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv` (the two lines of slice 16, lines 349 and 350 on `ce8b09cb`, stay), `docs/design/engine.md` section 12 (the rule lines, a paragraph "Slice 16's cases that need a later slice" with each group, its count and its reason, or the sentence that there is none; the lines of `close-into-16.tsv` with their counts; the rows of slice 16 and of every slice that loses or gains a case in the table and in the block after "Its output on this document"), `conformance/test262/expected.txt` and `conformance/test262/expected.digest` (written by `task test262-expected`, which `test262-check` compares).
- Determinism, the epic's acceptance 5: `crates/swell/tests/determinism.rs` gets a change of its test host and its driver, and two corpus entries; the epic's `$262.gc` script is held by the runner's test `a_script_with_262_gc_prints_the_same_bytes_in_two_runs` of `story:weak-ref-and-kept-objects`, and the corpus holds the rest through `collect()` and `run_job`. (1) The host: `host_enqueue_finalization_registry_cleanup_job` (line 238 on `ce8b09cb`, which writes `job.kind()` and drops the `Job`) keeps the `Job` in the host's state (`Transcript` or a field beside it, in the order given) and writes its line with the job's number. (2) The driver: `run_item` (line 1054 on `ce8b09cb`), after the entry and its `collect()`, calls `run_job` on every kept job in order and writes a transcript line per job (`run_job normal`, `run_job throw <text>` or `run_job terminated <reason>`); the held values show in the transcript through the registry callbacks of the two scripts, which call `print(held)`. (3) The entries, appended after the last item of `CORPUS`, so that the probe of `corpus_setup`, which runs the scripts before the keeping loop (`var h = []; while (true) h.push(...)`), measures the same budget and `FREE_OBJECT_SLOTS` and `LEAST_ROOM` stay valid: one script that makes objects and Symbols, holds them with `WeakRef`, registers them in a `FinalizationRegistry` with held values and unregister tokens, drops them, calls `unregister` for one token and reads `deref()` after the `collect()` the driver makes; one whose registry cell is emptied by that collection, so that the driver's `run_job` calls the callback. Each script takes its loop size from a constant per mode, as `SQUARES` does (50 and 5): its objects are 50 in the default mode and 5 with `collect-every-safe-point`. The comment of `corpus_setup` that counts the scripts ("19 of the 27") is updated to the new count (19 of 29: the new ones come after the loop). The tests that run the corpus in two agents of one process and in two processes, in both collection modes, compare the transcripts, hook calls and held values of every cleanup job; the unit reads the file for an assertion on the length of `CORPUS` and updates it. No new test function: the existing ones read the longer corpus. CPU bound: the test that takes 6.1 to 6.9 CPU seconds in the collect mode (the comment of `corpus_setup`) stays under 8 CPU seconds alone in that mode and the default-mode test under 4; the unit measures both before and after its change in a pool job and names the readings in its report.
- `conformance/host/requirements.txt` is read, not written: after the two stories `grep -c 'pending slice 16' conformance/host/requirements.txt` prints `0` (5 on `ce8b09cb`: HOST-87, HOST-89, HOST-130, HOST-131, HOST-134), and `task host-requirements-check` exits 0.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` (`slot --local task site-data`), `16` added to `conformance/slices-delivered.txt`, the epic's counts, `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers, and the entry of `docs/plan/waves.md` for slice 16.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test; a single test is still terminated at 60 s and the gate's test steps still end within 120 s. The full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m` (a pool job ends after 10 minutes unless it names its time, at most 30 minutes), and a script that measures or waits runs without the `slot` prefix. The unit never runs the gate (`slot --timeout 30m task check`): the whole gate runs once on the wave branch. No Python in any command or committed file; no `unsafe`, no third-party crate and no panic are touched by a corpus entry, a table and a design text. Intermediate files in the scratch directory. Report: the wall seconds of each part of the full run.

## Parallel work

Order 2: the only story of it. It depends on both stories of order 1. Nothing else of the slice writes section 12 of `docs/design/engine.md`, `conformance/test262/` or `crates/swell/tests/determinism.rs`. The decisions the stories need (the order inside a collection, `Job` with its work enum and `run_job`, `Cx::request_collection`, the kept list) are carried by the stories' own Change sections, and the paragraphs for `docs/design/` are in the units' `for-coordinator.md`, which the coordinator puts in at the merge; this story writes only section 12. The close of slice 16 and the closes of the other slices of the same wave all write section 12 and the files of the gate line; the coordinator orders them when the plan branches meet. The collision of `host-gc-required` cases with slice 19 is the coordinator's to order: a case the close takes in must not stay on slice 19's lists.

Needs of other slices: slice 13 (the four typed array constructors for the 2 cases of `close-slice-13.cases.txt`; a precondition of this story); slice 19 (the 15 `host-gc-required` cases it counts stay its own unless this story takes them in, each named in the report).

## Requirements

No host requirement of its own; it checks that none is pending for slice 16.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/{moves,later-parts}.tsv`, `conformance/test262/expected.{txt,digest}`, `docs/plan/slice-16/close-into-16.tsv` (new, when a case comes in) and `docs/plan/slice-16/story-close.cases.txt` (a line per case that comes in), `docs/plan/slice-16/close-later.tsv` (a line per case this story moves, which the coordinator edits in the same commit that takes it off its list), `crates/swell/tests/determinism.rs` (the test host's cleanup hook, `run_item`, the two corpus entries and the comment of `corpus_setup`, as the determinism bullet lists them). Not written: every other source file, `conformance/test262/sections.txt` (no line expected to change; if the run shows one, the unit reports it before it writes), `website/data/status.json`, `conformance/slices-delivered.txt`, `docs/plan/waves.md`, the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` (the coordinator).

## Acceptance

Precondition: the typed array constructors of slice 13 (`Int32Array`, `Uint32Array`, `BigInt64Array`, `BigUint64Array`) are on this story's base; the coordinator starts the close only then. `slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 16 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 16 run and passed; 82 cases and 164 runs before any case moves or comes in, the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (start, base, after): (1) `awk -F'\t' '$2 == "16" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (`164` over the base run of `ce8b09cb`: every run of the slice fails there); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "16" && $2 != "16" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 16 by a line of `close-into-16.tsv` is counted there and passes in every run: `f=docs/plan/slice-16/close-into-16.tsv; [ -f "$f" ] || f=/dev/null; awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "16" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' "$f" .out/test262/runs.tsv` exits 0; (5) `sh docs/plan/slice-16/lists.sh .out/test262-base/runs.tsv` exits 0 and prints `slice 82 lists 82 incoming 0` before any case moves or comes in; after the change, `sh docs/plan/slice-16/lists.sh .out/test262/runs.tsv` exits 0 and prints `slice <c> lists <c> incoming 0`, with `<c>` the cases of the line `test262-slice 16` (82 − the cases that moved out + the cases that came in; each case that came in is on `story-close.cases.txt` and `close-into-16.tsv`, each case that moved out is off its list and off `close-later.tsv`), so that the sum of the lists equals the count of the line. The determinism corpus holds the two entries and is read by the existing tests in both modes: `cargo nextest run --locked -p swell --test main -E 'test(/^determinism::/)'` and the same with `--features collect-every-safe-point` exit 0 and each stays within the CPU bound of the determinism bullet; `grep -c 'new FinalizationRegistry' crates/swell/tests/determinism.rs` prints `2` and `grep -c 'run_job' crates/swell/tests/determinism.rs` prints at least `1`; `git diff --numstat "$BASE"..HEAD -- crates/swell/tests/determinism.rs` shows the lines of the hook, `run_item`, the two entries and the comment, and the unit lists the removed lines in its report (`BASE` the commit the unit's branch was cut at). With both order-1 stories joined: `grep -c . crates/swell/tests/fixtures/realm_places.txt` prints `360` on the join of the two stories (355 on `ce8b09cb`, 2 and 3 places added; other slices of the wave move it again, and the coordinator then reads the count of the joined stories), and `sh taskfiles/test-main.sh check` exits 0. `grep -c 'pending slice 16' conformance/host/requirements.txt` prints `0` and `slot task host-requirements-check` exits 0. The report names the cases that came in and the cases that moved, each with its line, and each of the 15 `host-gc-required` cases as in or out with its first failure.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of `WeakRef` or `FinalizationRegistry` goes back to its owner); the typed array constructors (slice 13); the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/plan/waves.md`, `website/data/status.json` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12.

## As delivered

Delivered on 2026-12-01 by the unit `close16` (`impl/close16`: `30a913fe`, `47dd95f9` and
the correction `054075e8`, with the wave branch taken at `32234d50`), read by one adversary
pass and by the coordinator.

- Every case of the slice passes in every run: `test262-slice 16 97 192 0 0 97 97 0 0`.
  Before the cases that come in the line read `82 164 0 0 82 82 0 0`.
- 15 cases (28 runs) of `test/staging/sm/` come in from slice 19, each by a file line of
  the block; `docs/plan/slice-16/close-into-16.tsv` lists them. Each calls `$262.gc`; five
  of them failed first on a name of slice 13 (`ArrayBuffer`, `Uint8Array`). Two are
  `noStrict` and count one run.
- No case moves to a later slice: `moves.tsv`, `later-parts.tsv` and `close-later.tsv` are
  unchanged.
- After this close and the close of slice 15 the line of slice 19 reads `634 1143 0 0 634
  612 22 0`. Its 22 failing cases are the same before and after; none calls `gc()` or
  names `WeakRef` or `FinalizationRegistry`.
- `docs/plan/slice-16/lists.sh` is unchanged and prints `slice 97 lists 97 incoming 0`.
- No host requirement is pending for slice 16.
- The determinism corpus (`crates/swell/tests/determinism.rs`) holds 30 items. Item 27
  drops the host's pins; items 28 and 29 are the entries about `WeakRef` and
  `FinalizationRegistry`: held values, `deref()` after a collection for a dropped and a
  kept target, an object and a Symbol, a live Symbol as a target and as a cell,
  `unregister` for a registered token, an unknown one and on a registry with no cell, and
  two cleanup jobs kept in one item. The hook keeps each job; the driver runs it and
  writes a `run_job` line.
- The first entry makes 50 objects in the default mode and 2 with a collection at every
  safe point (the story says 5): an entry has 300 steps there, and the entries spend 219
  and 210.
- A microtask checkpoint runs between the entry and the driver's collection for the two
  entries only. The transcript of items 0 to 26 is byte-equal to the one before.
- The room of the entries is read by a probe (`entries_fit`), not fitted to a size of the
  realm: the test is green in both modes at 20 sizes from 1 to 1,024 functions.
- The callbacks of each cleanup job are asserted whole and in registration order. The
  order of the jobs of one collection is stated by no design text and is not asserted.
- The story's acceptance names 360 places of the realm; the file holds 519 on the unit's
  base and the unit changes none.
