---
format: aep.planning-md/3
id: story:slice-15-conformance-close
kind: story
status: active
title: 'Every run of slice 15 passes: moves by rule lines, later cases come in'
summary: Settles close-later.tsv, moves, incoming cases, section 12 and expected.txt for slice 15; order 4.
relations:
- decomposes: epic:slice-15-iterator-helpers-and-resources
- depends_on: story:iterator-constructor-helper-objects-and-from
- depends_on: story:resources-symbols-suppressed-error-and-disposal-core
- depends_on: story:using-declarations-syntax-and-early-errors
- depends_on: story:iterator-lazy-helpers
- depends_on: story:iterator-consumers
- depends_on: story:iterator-concat-zip-chunks-and-windows
- depends_on: story:disposable-stack
- depends_on: story:async-disposable-stack
- depends_on: story:using-declarations-run
- depends_on: story:await-using-declarations-run
- depends_on: story:slice-12-conformance-close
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
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:34:57Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:34:57Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 15 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12), as `story:slice-12-conformance-close` does for slice 12. This story makes that move for slice 15 once every other story of the slice has landed, takes in the passing cases of slices delivered later, owns the block, its paragraph and its table for these lines, and writes no engine file.

Measured by the decomposition (the coordinator's figures) on `ce8b09cb` with the full run of that commit (its line `test262-slice 15 1094 2170 0 0 1094 87 1007 0` equals `conformance/test262/expected.txt` there; row 15 of the table of section 12 states 1,094 and 2,170): of the 1,007 failing cases, `docs/plan/slice-15/scan.awk` (its head gives the commands; its assignment is `docs/plan/slice-15/scan.tsv`) puts 996 of them on the list of one of the ten other stories and 11 on no story list: they are the lines of `docs/plan/slice-15/close-later.tsv` (field 2 `story:slice-15-conformance-close`), the joint cases that need the methods of two stories (`built-ins/Iterator/concat/result-is-iterator-helper.js`, which needs `concat` and `map`, and the ten `this-does-not-have-internal-*state-*.js` cases of the two stacks, each of which constructs the other stack; 22 runs, all failing on the base). No case needs a later slice by the scan. The lists and their cases: `iterator-constructor-helper-objects-and-from` 40, `resources-symbols-suppressed-error-and-disposal-core` 43, `using-declarations-syntax-and-early-errors` 61, `iterator-lazy-helpers` 195, `iterator-consumers` 224, `iterator-concat-zip-chunks-and-windows` 203, `disposable-stack` 88, `async-disposable-stack` 99, `using-declarations-run` 55, `await-using-declarations-run` 74: 1,082 cases, plus the 11 joint cases and one case that the lists do not hold (below): 1,094.

The close of slice 12 took one case out of slice 15 after the decomposition was cut: `test/built-ins/Iterator/prototype/Symbol.iterator/return-val.js` (`docs/plan/slice-15/gone.tsv`). Slice 15 counts 1,094 cases and 2,170 runs over a run made before that close (the base run of the decomposition) and 1,093 cases and 2,168 runs over a run made after it; `sh docs/plan/slice-15/lists.sh <runs>` prints `slice 1094 lists 1094 incoming 0` over the first and `slice 1093 lists 1093 incoming 0` over the second, exit 0 over both, with a line `gone` that says which. Both counts are stated in this story and in the table of section 12 only as the run it measures gives them.

Cases of slices delivered after 15: section 12, "A case that comes into a slice from one delivered later", decides which of them change slice: a case that failed in the start runs and passes in every run on the code of slice 15 and whose `feature` and `flag` lines name no slice delivered after 15 gets a rule line `dir <file> 15`, or `dir <directory>/ 15` when every case of the directory is one, and no line of `moves.tsv`. Which of them come in is read from the full run after the stories, not estimated here; the decomposition's scan names none (`docs/plan/slice-15/incoming.tsv` does not exist, and the close creates `docs/plan/slice-15/close-into-15.tsv` for what the run shows).

The epic's counts (1,094 cases, 2,170 runs) are those of the table before the close of slice 12; the coordinator rewrites them. The epic's open item on features is settled by this story's report, which is the place the epic's text points to: the report lists each feature of the cases of slice 15 that has no line of their own in the `swell-slices` block, by name, from the `features:` lines of the cases of the lists (the coordinator copies that list into the epic and closes the item); and the report says that `Iterator.prototype.join` stays excluded (`conformance/test262/features.txt`, `exclude Iterator.prototype.join stage3 decision-1`; no case of it is counted). The check of `docs/plan/waves.md`, "What later slices take over" ("the slice number in a refusal message of `swell-syntax` ... check it against the design"): the two refusals that name slice 15 (`using declaration` and `await using declaration` of `HOLDS` in `crates/syntax/src/parser/mod.rs`, added by `story:using-declarations-syntax-and-early-errors`) are lifted by `story:using-declarations-run` and `story:await-using-declarations-run`; this story checks that nothing in the sources names slice 15 as a future (Acceptance, check 6; the one known place on `ce8b09cb` is the last lines of the module comment of `crates/swell/src/builtins/async_iteration.rs` ("`[%Symbol.asyncDispose%]` of `%AsyncIteratorPrototype%` ... is slice 15"), which `story:resources-symbols-suppressed-error-and-disposal-core` removes when it defines that method). The 11 joint cases of `close-later.tsv` are checked here, once every story has landed: each of their 22 runs passes in the run after this change (check 5). `conformance/host/requirements.txt` has no line pending for slice 15 on `ce8b09cb`; the four lines HOST-280 to HOST-283 are `test` lines added by `story:iterator-lazy-helpers`, `story:disposable-stack`, `story:async-disposable-stack` and `story:using-declarations-run`, which `host-requirements-check` with slice 15 delivered verifies (Acceptance).

Design it builds on: section 12 of `docs/design/engine.md` and its block as the close of slice 12 leaves them ("the longest matching prefix wins"; "a case is counted in the slice delivered last among the slices of its lines"; "A case that comes into a slice from one delivered later", its rules 1 to 4); the table of slices (row 15) and the block after "Its output on this document:".

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 15` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 15 was merged onto, and `.out/test262-base/runs.tsv` of the wave branch after the last other story of the slice and after the close of slice 12, both made by the coordinator and copied into the worktree (with the decomposition's own run, `.out/test262-decomposition/runs.tsv`, which checks (1) and (8) read and nothing else does); and `.out/test262/runs.tsv` after this change, made by the unit in parts, each part one pool job (`slot --timeout 30m ... task test262-expected` or its parts as the coordinator makes them). From the failed runs of slice 15 in the base runs, each failing case is read with its first failure and its text: a case that needs a later slice moves to that slice with a token of that slice found in the case or a harness file it includes; a case that fails on a part of slice 15 goes back to the story whose list it is on; this story waits for their fixes. A run outside slice 15 that passed in the start runs and fails in the base runs goes back to the story whose merge the join added (the full run of the join is the guard of the runs outside a story's part), never to a move. From the runs of slices delivered after 15, each case that failed in the start runs and passes in every run is sorted by the rule of section 12 named in Context into `docs/plan/slice-15/close-into-15.tsv` (path, the slice it leaves, the line that takes it) or no line.
- `conformance/test262/later-parts.tsv`: the tokens the moves need and the file lacks.
- `conformance/test262/moves.tsv`: one line per case whose slice the change moves to a later slice (as many as `close-later.tsv` holds at the end of the wave, 0 by the scan; kind `part`, the token its evidence), five fields, sorted by path.
- `docs/design/engine.md`, section 12: the rule lines of the block for the moves and the lines of `close-into-15.tsv`; a paragraph "Slice 15's cases that need a later slice" with each group by target slice, its count and its reason (or the sentence that none moved), and, by the rule named in Context, the lines that take cases into slice 15 with their count by directory and the slice each case leaves, and the sentence that these have no line of `moves.tsv`; the rows of slice 15, of every slice that gains a case from 15 and of every slice that loses a case to 15 in the table and in the block after "Its output on this document", the lines summing to the totals they had before the change; the sentence on slice 15 under the table with the command that measured it.
- `conformance/test262/sections.txt`: only if a story reports a limit of swell's own that an `omit` line must record (the form of the `string-length-limit` lines: `omit <section> <name> decision-3`, the token the decision that gives the limit); the helper and disposal loops are charged to the step budget (decision 3) and no `omit` is known to be needed. The file is a source of `expected.digest`, so any line is written in the same change as `expected.txt`.
- `conformance/test262/expected.txt` and `conformance/test262/expected.digest`: the lines of the run, in the same change, and the digest of its sources beside them, both written by `task test262-expected`, which `test262-check` compares.
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json`, written again by `task site-data`; `15` added to `conformance/slices-delivered.txt`; the epic's counts and its open items; `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers; and the design text that the units of the slice wrote into their `for-coordinator.md`.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test. The three full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m`; a pool job ends after 10 minutes unless it names its time (at most 30 minutes), a single test is terminated at 60 s, the gate's test steps end within 120 s, and a script that measures or waits runs without the `slot` prefix. The unit never runs `slot task check`: the whole gate runs once on the wave branch. No engine file is written, so `unsafe`, third-party crates and panics are not at stake. No Python in any command; intermediate files in the scratch directory.

## Requirements

No host requirement closed here. No public name of the host interface changes.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/sections.txt` (only the `omit` lines a report calls for), `conformance/test262/moves.tsv`, `conformance/test262/later-parts.tsv`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `docs/plan/slice-15/close-into-15.tsv` (new). Order 4, the only story of its order. It depends on every other story of the slice (their lists are what it checks) and on `story:slice-12-conformance-close`, the last close delivered before it on this branch, which wrote the same files; the closes of slices 13 and 14 (on other branches) write them too and are delivered before this one: the coordinator adds the edges to them when the branches meet, before this story is ready. Line numbers are those of `ce8b09cb`; every anchor is found by its name. Not written: `conformance/test262/features.txt`, `conformance/slices-delivered.txt` and `website/data/status.json` (the coordinator's), every source file, `docs/plan/slice-15/` but `close-into-15.tsv`.

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 15 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 15 run and passed: 1,093 − m cases and 2,168 − r(m) runs before the cases that come in, with m the cases moved and r(m) their runs; the exact `<c>` and `<r>` are those the run measures and the design table states). With the three sets of run lines (S start, B base, N after): (1) `awk -F'\t' '$2 == "15" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (over `.out/test262-base/runs.tsv` it prints the runs of the cases that move, which the report quotes; over the decomposition's run, which the coordinator copies to `.out/test262-decomposition/runs.tsv`, it prints 2,003, the runs of the 1,007 failing cases); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "15" && $2 != "15" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing (the 86 cases of slice 15 that pass at the start of a base after the close of slice 12 are among them, 87 in the decomposition's run before `return-val.js` left; the 7 lookahead cases of `await-using` and `using` are among them); (4) every case that comes into slice 15 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "15" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-15/close-into-15.tsv .out/test262/runs.tsv` exits 0; (5) `sh docs/plan/slice-15/lists.sh .out/test262/runs.tsv` exits 0 and prints `slice 1093 lists 1093 incoming 0` (or the numbers with the cases that move and the cases that come in, `incoming` counting the lines of `docs/plan/slice-15/incoming.tsv` the run does not count in slice 15 yet), and every line of `close-later.tsv` is settled (field 2 a slice number, or `story:<name>`): its case passes in every run after this change, or has a line of `moves.tsv`; (6) nothing in the sources names slice 15 as a future: `grep -rn 'slice 15' crates/syntax/src crates/compiler/src crates/swell/src | wc -l` prints `0` on a done tree (it prints 1 on `ce8b09cb`, the comment of `crates/swell/src/builtins/async_iteration.rs`, line 28 there, that `story:resources-symbols-suppressed-error-and-disposal-core` removes; a line that remains is reported with its file and goes back to the story that owns the file, this story writing no source); (7) `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` exits 0 with `15` added to `conformance/slices-delivered.txt` by the coordinator, and `grep -c '^HOST-28[0-3] test ' conformance/host/requirements.txt` prints `4`; (8) `slot task test262-check` exits 0 on the committed `expected.txt` and `expected.digest`, and `sh docs/plan/slice-15/lists.sh .out/test262-decomposition/runs.tsv` prints `slice 1094 lists 1094 incoming 0` with the line `gone 1 counted, 0 no longer counted` (the run of the decomposition has its own path; `.out/test262-base/runs.tsv` is the run after the close of slice 12 and prints `slice 1093 lists 1093 incoming 0`). The report names the part runs' wall seconds, the features of the cases of slice 15 that have no `swell-slices` line, and each case sorted into or out of the slice with its reason.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of a part of slice 15 goes back to its owner); `Iterator.prototype.join` (excluded as stage 3); the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `conformance/slices-delivered.txt` and `website/data/status.json` (the coordinator); `taskfiles/test262.yml` (the moves check as it stands); the design text outside section 12.


## Rules every story carries

- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run.
- Pool: builds and tests go through the pool (`cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`); a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate (`crates/swell/tests/main.rs` is generated: a new test file is a module that `sh taskfiles/test-main.sh write` lists, and a unit that meets a conflict in `main.rs` takes either side and writes it again).
- Code: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; a builtin's module and comments cite its clause; every loop the story adds is charged a step before each round and every allocation to the memory budget. No Python in any tool, test, script or command that stays in the repository (intermediate probes in the scratch directory only). Intermediate files go to the scratch directory, never `/tmp`.
- Case lists: the lists of `docs/plan/slice-15/` are the decomposition's; a unit reads them and does not change them. A case that the unit finds to need another story is reported with its first failing line, and the coordinator moves it by a commit that names the reason.
- Counting: `check.sh` prints `passed P bound B+F-R` over everything in the part run, the story's list and the guard's list together; an acceptance line `passed N bound N B x F y R 0` states those whole-run numbers, and a story that states numbers of its list alone changes the script and says so. Figures over the decomposition's base run (`ce8b09cb`, the line `test262-slice 15 1094 2170 0 0 1094 87 1007 0`) are the coordinator's measurements: the unit recounts on its own base before it quotes one.
- Shared lists (the `BuiltinId` enum, the `run_builtin` dispatch line and its fault lists, `realm/intrinsics.rs`, `realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` in `object/array.rs`): an addition goes after the last entry of its group on the base, each such file is in the story's writes, a clash keeps both sides, and the generated fixtures (`realm_places.txt`, the sizes line of `builtins_symbol_values.rs`, `main.rs`) are regenerated at a merge, never chosen by text. A part of `run_builtin` holds at most nine groups: an arm joins another as an or-pattern, else the part with the fewest groups takes it, else a part is added and the report says so.

## As delivered

Delivered on 2026-11-30 by the unit `close15` (`impl/close15`: `e38ba3fb`, on the base
`6781c115`), read by the coordinator.

- Every case of the slice passes in every run: `test262-slice 15 1304 2589 0 0 1304 1304 0
  0`. Before the cases that come in the line read `1093 2168 0 0 1093 1093 0 0`.
- 211 cases (421 runs) of `test/staging/` come in from slice 19, the cases of
  `docs/plan/slice-19/later-15.cases.txt`, by 152 lines of the block;
  `docs/plan/slice-15/close-into-15.tsv` lists them: 164 of `sm/Iterator/` and 47 of
  `explicit-resource-management/`.
- No case moves to a later slice. The 11 joint cases of `close-later.tsv` pass in their 22
  runs; the 122 held cases pass in their 233.
- 81 candidates stay in slice 19: 24 by a feature or flag of a later slice, 57 that fail
  at the start on a part of slice 13 or 18.
- `sections.txt` gains no line. `Iterator.prototype.join` stays excluded as stage 3.
- The features of the slice's cases with no line of the block: `globalThis` 13 (and 2 that
  come in) and `cross-realm` 8; each such case also carries `iterator-helpers` or
  `explicit-resource-management`.
- Seven source lines name slice 15, none as a future.
- `docs/plan/slice-15/lists.sh` counts the close's file as a list (the coordinator's edit
  after the merge).
- No host requirement is pending for slice 15.
- With the close of slice 18 on the same branch, slice 19 counts 649 cases and 1,171 runs.
