---
format: aep.planning-md/3
id: story:slice-18-conformance-close
kind: story
status: active
title: 'Every run of slice 18 passes: the typed-array case is checked after slice 13, passing cases of later slices come in'
summary: checks every run of slice 18, section 12, the omit line; the TypedArray case stays and waits for slice 13; order 5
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
  path: conformance/test262/sections.txt
- confidence: cited
  path: docs/design/engine.md
- confidence: inferred
  path: docs/plan/slice-18/close-into-18.tsv
- confidence: inferred
  path: docs/plan/slice-18/close-later.tsv
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:18Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:18Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 18 to pass. This story is the check that it does, once every other story of the slice has landed: it measures the slice, brings in the cases of later slices that now pass, removes the one recorded omission that slice 18 ends, writes section 12 of the design for these lines, and writes no engine file. The omission is `conformance/test262/sections.txt` line 102, `omit sec-block-level-function-declarations-web-legacy-compatibility-semantics var-binding-of-block-functions section-12-slice-18`, whose three `path` lines above it stay (the section's cases are now run, not omitted).

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 18 1138 1459 0 0 1138 172 966 0`, the line of `conformance/test262/expected.txt`; `docs/plan/slice-18/scan.tsv` holds the assignment of each of the 1,138 cases to a story): 1,137 cases are on the lists of the twelve other stories of the slice, and one is on `docs/plan/slice-18/close-later.tsv`: `test/annexB/built-ins/TypedArrayConstructors/from/iterator-method-emulates-undefined.js`. It needs two things, `$262.IsHTMLDDA` of `story:annexb-html-dda` and the typed arrays of slice 13 (the base run: "Float64Array is not defined"). It stays in slice 18: no line of `moves.tsv` moves it (`test262-moves-check` refuses a move to a slice delivered before the one it leaves, and slice 13 is delivered before 18: `docs/design/engine.md` section 12, the order of delivery). `close-later.tsv` is the list of cases that this close checks and no story builds; once slice 13 is on the branch the case passes in both modes, and the close counts it passing. The 966 of the line above are failing cases (172 pass); the failing runs are 1,263 of the 1,459. The 1,138 cases are not the 1,155 of the epic: the 17 went by the closes of earlier slices, from the paragraphs of section 12 and `conformance/test262/moves.tsv`: 18 cases (36 runs) that test the pattern grammar of B.1.2 alone went to slice 5 (the lines `dir test/annexB/language/literals/regexp/ 5`, `dir test/annexB/built-ins/RegExp/named-groups/ 5` and eight `dir <file> 5`; slice 5's close), 2 cases (`RegExp-control-escape-russian-letter.js` and `RegExp-invalid-control-escape-character-class.js`, which use generator functions) went to slice 7 by its close, and 1 (`eval-code/direct/var-env-lower-lex-catch-non-strict.js`) to slice 10 by its close; and 4 cases came in from slice 8 (`private-getter-is-not-a-own-property.js` and `private-setter-is-not-a-own-property.js`, in `expressions/class/elements/` and `statements/class/elements/`, lines of `moves.tsv` with `__lookupGetter__` and `__lookupSetter__`), so 1,155 - 18 - 2 - 1 + 4 = 1,138 cases and 1,492 - 33 = 1,459 runs. The corrected counts of the epic go into `for-coordinator.md`.

Cases of slices delivered after 18 come in by the rule of section 12, "A case that comes into a slice from one delivered later": a case that failed in the start run and passes in every run on the code of slice 18, whose `feature` and `flag` lines name no slice delivered after 18, gets a rule line `dir <file> 18` (or `dir <directory>/ 18` when every case of the directory is one) and no line of `moves.tsv`; one whose `feature` or `flag` line names a later slice stays counted, passed, in its slice. A case counted in a slice delivered before 18 gets no line. The likeliest are cases of `test/built-ins/Object/prototype/` and `test/built-ins/String/prototype/` that call a method this slice adds as an incidental step. Which cases those are is read from the full run after the wave, not estimated here.

## Waits for

`story:slice-13-conformance-close` (the typed arrays the TypedArray case of `close-later.tsv` needs): the close runs on a branch that holds slice 13, and the coordinator sets the edge when the plan branches meet. When slices 11 and 12 are merged first, the close builds on what their closes leave in section 12 and the files it writes (the same edge, set by the coordinator).

## What later slices reuse

Nothing of the engine. The counts of every slice that loses a case to 18 move by that case, and slice 13's do not move.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 18` with failed runs is the failing state; the story ends when it reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 18 was merged onto, `.out/test262-base/runs.tsv` of the wave before this change, both made by the coordinator and copied into the worktree, and `.out/test262/runs.tsv` after it, made by the unit in parts (`slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh <list> <guard>`, one part for each directory of the checkout that holds cases of the slice, each started once, in the background; the union of the parts' run lines is the unit's `.out/test262/runs.tsv`; the unit does not start the whole-slice run as one job over 10 minutes). From the failed runs of slice 18 in the base runs, each failing case is read with its first failure and its text: a case that fails on a part of slice 18 goes back to its story; a case that needs a part of a slice delivered after 18 moves with a token of that slice found in the case or a harness file it includes (none is expected).
- `conformance/test262/later-parts.tsv` and `conformance/test262/moves.tsv`: a line for a case that the run shows needs a part of a slice delivered after 18, with its evidence, if there is one; none is expected, and no line is written for the TypedArray case.
- `conformance/test262/sections.txt`: the `omit` line named in Context is removed (and no other line changes).
- `docs/design/engine.md`, section 12 (the only part of the design file this story writes): the rule lines of the block for `close-into-18.tsv`; a paragraph "Slice 18's cases that come in from later slices" with the lines that take cases into slice 18, their count by directory and the slice each case leaves, and the sentence that these have no line of `moves.tsv`; a sentence that the TypedArray case counts in slice 18 and is checked after slice 13; a sentence that a real `caller` is not built (`f.caller` answers `undefined`) and that 13 cases of slice 19 need one (`staging/sm/extensions/{censor-strict-caller,function-caller-skips-eval-frames,function-properties,arguments-property-access-in-function}`, `Function/function-caller-restrictions`, `regress/{577648-1,577648-2,584355,586482-1..5}`), which stay slice 19's; the rows of slice 18 and of every slice that loses a case to 18 in the table and in the block after "Its output on this document", the lines summing to the totals they had before the change; the sentence on slice 18 under the table with the command that measured it. The other text of the design file (decision 3, the `Object.prototype` paragraph and the rest that the stories of the slice name in their sections "Documentation text") is the coordinator's, from `for-coordinator.md`.
- `docs/plan/slice-18/close-into-18.tsv` (new): path, the slice it leaves and the line that takes it, one per case that comes in by a line of the block.
- `conformance/test262/expected.txt` and `conformance/test262/expected.digest`: the lines of the run, in the same change, and the digest of its sources beside them, both written by `task test262-expected`, which `test262-check` compares.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` by `task site-data`; `18` in `conformance/slices-delivered.txt`; the epic's counts; `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers; the text of the other stories in `for-coordinator.md`; the line of `docs/plan/waves.md` for the slice.
- Time: this story adds no test. The full runs are the slow lane, made in parts, each part started once, in the background; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (30 minutes at most), and a script that measures or waits runs without the `slot` prefix. The unit never runs `slot task check`: the coordinator runs the whole gate once on the wave branch. No Python in any command; intermediate files in the scratch directory.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/sections.txt` (the one line), `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/test262/moves.tsv` and `conformance/test262/later-parts.tsv` (only if the run shows a case that needs a later slice), `docs/plan/slice-18/close-into-18.tsv` (new), `docs/plan/slice-18/close-later.tsv` (unchanged unless a case on it passes before slice 13: the line stays, as a list). The close writes the file of `docs/plan/slice-18/` and the files of `conformance/test262/` and section 12 of `docs/design/engine.md` itself, an exception to the rule below that lists them with the coordinator's. The only story of its order. It depends on every other story of the slice (their lists are what it checks).

## Requirements

No host requirement is pending for slice 18 once `story:annexb-html-dda` has landed (HOST-115 is its line; HOST-320 is new in the range of slice 18): `grep -c 'pending slice 18$' conformance/host/requirements.txt` prints 0, which `host-requirements-check` with slice 18 delivered verifies (Acceptance). The close takes no number.

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 18 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 18 run and passed; `<c>` is 1,138 plus the cases that come in, `<r>` its runs: 1,459 plus the runs of the cases that come in, the exact numbers those the run measures and the design table states). With the three sets of run lines (S start, B base, N after): (1) `awk -F'\t' '$2 == "18" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0`; over the base run before the stories it prints 1,263 (the failing runs of the slice; 966 failing cases); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "18" && $2 != "18" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0, and no case of slice 18 moves; (3) no run that passed at the start fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 18 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "18" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-18/close-into-18.tsv .out/test262/runs.tsv` exits 0; (5) the lists still partition the slice on the base run: `sh docs/plan/slice-18/lists.sh .out/test262-base/runs.tsv` exits 0 and prints `slice 1138 lists 1138 incoming 0` (or the counts of the base run if the base differs, with the incoming lines of `close-into-18.tsv`); `slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0 and its count of moved cases equals the lines of `conformance/test262/moves.tsv`; and after `{ cat conformance/slices-delivered.txt; echo 18; } > .out/slices-delivered-18.txt`, `slot task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-18.txt` exits 0; (6) the TypedArray case of `close-later.tsv` is counted in slice 18 and passes in both modes with slice 13 on the branch: `awk -F'\t' '$3 == "test/annexB/built-ins/TypedArrayConstructors/from/iterator-method-emulates-undefined.js" { n++; if ($2 != "18" || $5 != "Passed") bad = 1 } END { exit (n == 2 && !bad) ? 0 : 1 }' .out/test262/runs.tsv` exits 0. The report quotes the output of each check.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of slice 18 goes back to its owner); a real `caller` and the 13 cases of slice 19 that need one; the typed arrays (slice 13); `Proxy` and `Reflect`, classes and the other slices; the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12; the statics of `legacy-regexp`, which `conformance/test262/features.txt` keeps excluded.


## Rules every story carries

- No `unsafe` (every crate forbids it), no third-party crate, no panic in library code (no `unwrap`, `expect`, unchecked index or arithmetic that can overflow; an error is a completion or a `Result`). The engine crates are `#![no_std]` with `extern crate alloc`: `core::` and `alloc::` paths, float functions from `swell_num`, `task libm-check` holds this.
- The failing test is written first and its red output kept for the report. A test of the story's own is added only for what test262 does not hold (a host requirement, a limit or budget, a charge of steps or bytes, a fault the engine must not raise); each is under 1.5 CPU seconds alone, one over 5 s is named with its time in the report, and the story says how many it adds.
- Time: a test runs at most 60 s, the gate's test steps end within 120 s, a pool job ends within 10 minutes unless it names its time with `slot --timeout` (30 minutes at most; `SLOT_TIMEOUT=30m cargo ...` for a call the shim wraps). A job that ended with exit 124 is not started again unchanged. A `timeout` wrapped around a command extends nothing.
- No Python in anything committed (Rust, POSIX sh, awk). A script that only measures, probes, watches or waits starts without the `slot` prefix; a build or a test takes it (`slot task check`, `cargo` through the shim).
- One integration-test binary per crate: a new test file goes under `crates/<crate>/tests/` and `sh taskfiles/test-main.sh write` regenerates `tests/main.rs`, which a unit that meets a conflict in it regenerates, taking either side. No debug info in test builds. An expensive product is made once, never per test.
- No person's name, login, employer name, home path or private host name, no decision number of a session, no time estimate and no effort size in any file of the repository or in a commit message.
- Public names of the host interface (`conformance/host/surface.txt`, compared by the gate) change only where the story says so. The files that are the coordinator's are not edited: `CHANGELOG.md`, `AGENTS.md`, `README.md`, `Cargo.lock`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/slices-delivered.txt`, `website/data/status.json`, `docs/plan/waves.md`, `docs/plan/slice-18/` and everything under `.engineering/`; the text a story would put there goes into `<scratch>/for-coordinator.md` and the report says so.
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`. The generated fixtures (`realm_places.txt`, the sizes line of `crates/swell/tests/builtins_symbol_values.rs`, `crates/swell/tests/main.rs`) are regenerated at a merge and never picked by text: `task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, then `sh taskfiles/test-main.sh write`.
- The shared lists of the library (the `BuiltinId` enum, the dispatch line of `run_builtin`, the fault lists of its parts, `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` of `crates/swell/src/object/array.rs`) are written by units of other slices at the same time: a story that adds to one adds after the last entry of its group on its base, lists the file in its writes, and says "the same line" where two stories of the slice edit one line. The parts of `run_builtin` hold nine groups at most: a story that adds a group to a part counts the groups of the part on its base. The stories of this slice that add no `BuiltinId`, no arm of `run_builtin` and no part say so in their insertion points.
- `docs/plan/slice-18/check.sh` counts `passed`, `bound`, `B`, `F` and `R` over the cases of the story's list only, never over a guard case, and prints a line `regressed` for a guard case or a case of the list whose run passed before and does not pass after; the acceptance line of each story is what it prints over the part run of the story's list and its guard list. The script is the decomposition's and a unit does not change it.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.

## As delivered

Delivered on 2026-11-30 by the unit `close18` (`impl/close18`: `c4cc0abf`, on the base
`6781c115`), read by the coordinator.

- Every case of the slice passes in every run: `test262-slice 18 1201 1571 0 0 1201 1201 0
  0`. Before the cases that come in the line read `1138 1459 0 0 1138 1138 0 0`.
- 63 cases (112 runs) of `test/staging/sm/` come in from slice 19, each by a file line of
  the block; `docs/plan/slice-18/close-into-18.tsv` lists them. By the part of slice 18
  they use: `__proto__` 26, an Annex B method 17, a block function, `if` or label 14,
  `IsHTMLDDA` 6. Slice 19 counts 860 cases and 1,592 runs after it.
- No case moves to a later slice: `moves.tsv`, `later-parts.tsv` and `close-later.tsv` are
  unchanged. The case of `close-later.tsv` counts in slice 18 and passes since slice 13 is
  delivered.
- `sections.txt`: `var-binding-of-block-functions` is removed; one omission is new,
  `arguments-named-block-function-in-arrow-function` (`decision-3`), under
  `sec-block-level-function-declarations-web-legacy-compatibility-semantics`.
- A real `caller` is not built. 12 cases of slice 19 need one and stay there; the
  thirteenth of the story's list, `regress/regress-586482-5`, passes with `undefined` and
  came in.
- 2 more cases of `later-18.cases.txt` fail and stay in slice 19 (a block function named
  `arguments`): `lexical-environment/block-scoped-functions-annex-b-arguments` and
  `regress/regress-602621`.
- `docs/plan/slice-18/lists.sh` counts the close's file as a list (the coordinator's edit
  after the merge) and prints `slice 1201 lists 1201 incoming 0`.
- No host requirement is pending for slice 18.
