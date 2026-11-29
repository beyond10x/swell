---
format: aep.planning-md/3
id: story:slice-18-conformance-close
kind: story
status: draft
title: 'Every run of slice 18 passes: the case that needs binary data moves, passing cases of later slices come in'
summary: one case moves to slice 13 with evidence, section 12 and expected.txt, the omit line of sections.txt goes; order 4
relations:
- decomposes: epic:slice-18-annex-b
- depends_on: story:annexb-html-like-comments
- depends_on: story:annexb-for-in-initializer-and-call-targets
- depends_on: story:annexb-if-and-labelled-functions
- depends_on: story:annexb-string-and-escape-functions
- depends_on: story:annexb-date-methods
- depends_on: story:annexb-regexp-compile
- depends_on: story:annexb-object-proto-and-accessors
- depends_on: story:annexb-function-caller
- depends_on: story:annexb-html-dda
- depends_on: story:annexb-function-code-hoisting
- depends_on: story:annexb-global-code-hoisting
- depends_on: story:annexb-eval-code-hoisting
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
  path: docs/plan/slice-18/close-into-18.tsv
- confidence: inferred
  path: docs/plan/slice-18/close-later.tsv
revision: 3
---
## Context

The epic asks every run of slice 18 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md` of the repository, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12), as the closes of the slices before it do. This story makes that move for slice 18 once every other story of the slice has landed, owns the block, its paragraph and its table for these lines, and writes no engine file. It also removes the one recorded omission that slice 18 ends: `conformance/test262/sections.txt` line 102, `omit sec-block-level-function-declarations-web-legacy-compatibility-semantics var-binding-of-block-functions section-12-slice-18`, whose three `path` lines above it stay (the section's cases are now run, not omitted).

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 18 1138 1459 0 0 1138 172 966 0`, the line of `conformance/test262/expected.txt`; `docs/plan/slice-18/scan.tsv` holds the assignment of each of the 1,138 cases to a story): 1,137 cases are on the lists of the twelve other stories of the slice, and one is on `docs/plan/slice-18/close-later.tsv`: `test/annexB/built-ins/TypedArrayConstructors/from/iterator-method-emulates-undefined.js`, which needs binary data (slice 13): it moves to slice 13 with the evidence token the later-parts file holds for it (the first of `ArrayBuffer`, `Uint8Array` and the like that the case or a harness file it includes names). The estimate stands until the run after the wave measures it; a case of a story list that still fails goes back to its story, and this story waits for the fix.

Cases of slices delivered after 18 come in by the rule of section 12, "A case that comes into a slice from one delivered later": a case that failed in the start run and passes in every run on the code of slice 18, whose `feature` and `flag` lines name no slice delivered after 18, gets a rule line `dir <file> 18` (or `dir <directory>/ 18` when every case of the directory is one) and no line of `moves.tsv`; one whose `feature` or `flag` line names a later slice stays counted, passed, in its slice. A case counted in a slice delivered before 18 gets no line. The likeliest are cases of `test/built-ins/Object/prototype/` and `test/built-ins/String/prototype/` that call a method this slice adds as an incidental step. Which cases those are is read from the full run after the wave, not estimated here.

## What later slices reuse

Nothing of the engine. The counts of slice 13 in the table move by the one case this close gives it, and those of every slice that loses a case to 18 by that case.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 18` with failed runs is the failing state; the story ends when it reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 18 was merged onto, `.out/test262-base/runs.tsv` of the wave before this change, both made by the coordinator and copied into the worktree, and `.out/test262/runs.tsv` after it, made by the unit in parts (`slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh <list> <guard>`, one part for each directory of the checkout that holds cases of the slice, each started once, in the background; the union of the parts' run lines is the unit's `.out/test262/runs.tsv`; the unit does not start the whole-slice run as one job over 10 minutes). From the failed runs of slice 18 in the base runs, each failing case is read with its first failure and its text: a case that needs a later slice moves with a token of that slice found in the case or a harness file it includes; a case that fails on a part of slice 18 goes back to its story.
- `conformance/test262/later-parts.tsv`: the tokens the moves need and the file lacks, if any.
- `conformance/test262/moves.tsv`: one line (path, from 18, to 13, kind `part`, the token), sorted by path, for the case above, and one line for any other case the run shows needs a later slice (with its evidence; none is expected).
- `conformance/test262/sections.txt`: the `omit` line named in Context is removed (and no other line changes).
- `docs/design/engine.md`, section 12 (the only part of the design file this story writes): the rule lines of the block for the case that moves and for `close-into-18.tsv`; a paragraph "Slice 18's cases that need a later slice" with the group by target slice, its count and its reason, the counts summing to the lines this story adds to `moves.tsv`, and the lines that take cases into slice 18 with their count by directory and the slice each case leaves, and the sentence that these have no line of `moves.tsv`; the rows of slice 18, of slice 13 and of every slice that loses a case to 18 in the table and in the block after "Its output on this document", the lines summing to the totals they had before the change; the sentence on slice 18 under the table with the command that measured it. The other text of the design file (decision 3, the `Object.prototype` paragraph and the rest that the stories of the slice name in their sections "Documentation text") is the coordinator's, from `for-coordinator.md`.
- `docs/plan/slice-18/close-into-18.tsv` (new): path, the slice it leaves and the line that takes it, one per case that comes in by a line of the block.
- `conformance/test262/expected.txt` and `conformance/test262/expected.digest`: the lines of the run, in the same change, and the digest of its sources beside them, both written by `task test262-expected`, which `test262-check` compares.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` by `task site-data`; `18` in `conformance/slices-delivered.txt`; the epic's counts; `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers; the text of the other stories in `for-coordinator.md`; the line of `docs/plan/waves.md` for the slice.
- Time: this story adds no test. The full runs are the slow lane, made in parts, each part started once, in the background; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (30 minutes at most), and a script that measures or waits runs without the `slot` prefix. The unit never runs `slot task check`: the coordinator runs the whole gate once on the wave branch. No Python in any command; intermediate files in the scratch directory.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv`, `conformance/test262/sections.txt` (the one line), `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `docs/plan/slice-18/close-into-18.tsv` (new), `docs/plan/slice-18/close-later.tsv` (the line of the case it moves is settled, as the header of `docs/plan/slice-18/lists.sh` says). The close writes the two files of `docs/plan/slice-18/` and the files of `conformance/test262/` and section 12 of `docs/design/engine.md` itself, an exception to the rule below that lists them with the coordinator's. The only story of its order. It depends on every other story of the slice (their lists are what it checks), and, when slices 11 and 12 are merged first, it builds on what their closes leave in section 12 and the five files above (the coordinator sets that edge when the plan branches meet).

## Requirements

No host requirement is pending for slice 18 once `story:annexb-html-dda` has landed (HOST-115 is its line; HOST-320 is new in the range of slice 18): `grep -c 'pending slice 18$' conformance/host/requirements.txt` prints 0, which `host-requirements-check` with slice 18 delivered verifies (Acceptance). The close takes no number.

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 18 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 18 run and passed; `<c>` is 1,138 minus the cases that move plus the cases that come in, `<r>` its runs, the exact numbers those the run measures and the design table states). With the three sets of run lines (S start, B base, N after): (1) `awk -F'\t' '$2 == "18" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0`; over the base run before the stories it prints 966 or more (the failing runs of the slice); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "18" && $2 != "18" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 18 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "18" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-18/close-into-18.tsv .out/test262/runs.tsv` exits 0; (5) the lists still partition the slice on the base run: `sh docs/plan/slice-18/lists.sh .out/test262-base/runs.tsv` exits 0 and prints `slice 1138 lists 1138 incoming 0` (or the counts of the base run if the base differs, with the incoming lines of `close-into-18.tsv`); `slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0 and its count of moved cases equals the lines of `conformance/test262/moves.tsv`; and after `{ cat conformance/slices-delivered.txt; echo 18; } > .out/slices-delivered-18.txt`, `slot task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-18.txt` exits 0. The report quotes the output of each check.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of slice 18 goes back to its owner); binary data (slice 13), `Proxy` and `Reflect`, classes and the other slices; the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12; the statics of `legacy-regexp`, which `conformance/test262/features.txt` keeps excluded.


## Rules every story carries

- No `unsafe` (every crate forbids it), no third-party crate, no panic in library code (no `unwrap`, `expect`, unchecked index or arithmetic that can overflow; an error is a completion or a `Result`). The engine crates are `#![no_std]` with `extern crate alloc`: `core::` and `alloc::` paths, float functions from `swell_num`, `task libm-check` holds this.
- The failing test is written first and its red output kept for the report. A test of the story's own is added only for what test262 does not hold (a host requirement, a limit or budget, a charge of steps or bytes, a fault the engine must not raise); each is under 1.5 CPU seconds alone, one over 5 s is named with its time in the report, and the story says how many it adds.
- Time: a test runs at most 60 s, the gate's test steps end within 120 s, a pool job ends within 10 minutes unless it names its time with `slot --timeout` (30 minutes at most; `SLOT_TIMEOUT=30m cargo ...` for a call the shim wraps). A job that ended with exit 124 is not started again unchanged. A `timeout` wrapped around a command extends nothing.
- No Python in anything committed (Rust, POSIX sh, awk). A script that only measures, probes, watches or waits starts without the `slot` prefix; a build or a test takes it (`slot task check`, `cargo` through the shim).
- One integration-test binary per crate: a new test file goes under `crates/<crate>/tests/` and `sh taskfiles/test-main.sh write` regenerates `tests/main.rs`, which a unit that meets a conflict in it regenerates, taking either side. No debug info in test builds. An expensive product is made once, never per test.
- No person's name, login, employer name, home path or private host name, no decision number of a session, no time estimate and no effort size in any file of the repository or in a commit message.
- Public names of the host interface (`conformance/host/surface.txt`, compared by the gate) change only where the story says so. The files that are the coordinator's are not edited: `CHANGELOG.md`, `AGENTS.md`, `README.md`, `Cargo.lock`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/slices-delivered.txt`, `website/data/status.json`, `docs/plan/waves.md`, `docs/plan/slice-18/` and everything under `.engineering/`; the text a story would put there goes into `<scratch>/for-coordinator.md` and the report says so.
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`; a conflict in that file is resolved by running the task again, taking either side first.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.
