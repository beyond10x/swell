---
format: aep.planning-md/3
id: story:slice-17-conformance-close
kind: story
status: active
title: 'Every run of slice 17 passes: section 15.10 recorded, cases of later slices come in'
summary: Checks the 35-case list, sections.txt entry for sec-tail-position-calls, section 12 and expected.txt; order 2.
relations:
- decomposes: epic:slice-17-tail-calls
- depends_on: story:tail-calls-replace-the-frame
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
  path: docs/plan/slice-17/close-into-17.tsv
- confidence: inferred
  path: docs/plan/slice-17/close-later.tsv
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:00:17Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:00:17Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 17 to pass, and a case that needs a later slice is moved by a rule line of the `swell-slices` block with its reason, in the change that moves both slices' counts, each move with its evidence in `conformance/test262/moves.tsv` (`AGENTS.md`, "A case that cannot pass in its slice"; `docs/design/engine.md`, section 12; the epic's acceptance 1 to 4), as `story:slice-11-conformance-close` and `story:slice-12-conformance-close` do for their slices. This story makes that check for slice 17 once `story:tail-calls-replace-the-frame` has landed, records the section of ECMA-262 that the slice completes and its deliberate omissions where the gate reads them, takes in the passing cases of slices delivered later, owns the block, its paragraph and its table for these lines, and writes no engine file.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 17 35 35 0 0 35 1 34 0` in `conformance/test262/expected.txt`; row 17 of the table of section 12 states 35 and 35): the 35 cases of slice 17 are on the one list of `story:tail-calls-replace-the-frame` (`sh docs/plan/slice-17/lists.sh .out/test262-base/runs.tsv` prints `slice 35 lists 35 incoming 0` and exits 0). No case is on a list of this story and `docs/plan/slice-17/close-later.tsv` is empty: none of the 35 case files names a token of a slice delivered after 17 (BigInt, binary data, `Atomics`, iterator helpers, `using`, `WeakRef`, the Annex B accessors, `$262.agent`, `$262.gc`, `$262.IsHTMLDDA`; `grep` over the 35 files finds none), and every one passes on the engine's other parts but the frame stack. Cases of slices 18 and 19 that carry the feature or the harness file of this slice: none (`grep -rl tcoHelper` over the pinned checkout names exactly the 35 cases and `test/harness/tcoHelper.js`).

The check of `docs/plan/waves.md`, "What later slices take over" ("Each slice: the slice number in a refusal message of `swell-syntax` ... check it against the design when the slice is decomposed"): no refusal in `crates/syntax/src` or `crates/compiler/src` names slice 17 (`grep -rnE 'refuse[_a-z]*\("[^"]*", 17' crates/syntax/src crates/compiler/src` prints nothing on `ce8b09cb`). No other entry of that list names slice 17, and `grep -c 'pending slice 17$' conformance/host/requirements.txt` prints `0` on the base; the three requirements that `story:tail-calls-replace-the-frame` adds are `test` lines from the start.

The section of ECMA-262 the slice completes is `sec-tail-position-calls` (15.10), which `conformance/test262/sections.txt` does not list on the base. Its test262 cases are spread over directories that hold 5,000 other cases, so its `path` lines are prefixes that name only them: `test/language/expressions/call/tco-`, `test/language/expressions/coalesce/tco-`, `test/language/expressions/comma/tco-`, `test/language/expressions/conditional/tco-`, `test/language/expressions/logical-and/tco-`, `test/language/expressions/logical-or/tco-`, `test/language/expressions/tagged-template/tco-`, `test/language/expressions/tco-pos.js`, `test/language/statements/block/tco-`, `test/language/statements/do-while/tco-`, `test/language/statements/for/tco-`, `test/language/statements/if/tco-`, `test/language/statements/labeled/tco.js`, `test/language/statements/return/tco.js`, `test/language/statements/switch/tco-`, `test/language/statements/try/tco-`, `test/language/statements/while/tco-` and `test/built-ins/Proxy/revocable/tco-fn-realm.js` (18 lines, 35 cases; the checker refuses a path that matches no case). The omission of `frame-depth-limit` of `sec-ecmascript-function-objects-call-thisargument-argumentslist` (line 92) stays: a recursion not in tail position still ends in the `RangeError` of `frame_depth`; its text in `engine.md` says so.

The deliberate omissions of the section are those `story:tail-calls-replace-the-frame` leaves, as it delivered them (its "As delivered" and the paragraph "Tail calls" of section 3 are the source): on the defaults of the decomposition, a call in tail position of a frame made by [[Construct]] (a base or a derived constructor's body) is an ordinary call, and a call whose callee is not an ECMAScript function (`Function.prototype.call`, `apply`, `Reflect.apply`, a bound function, a Proxy `apply` trap, any builtin) is an ordinary call, so a recursion through either is bounded by `frame_depth` or `reentry_depth` and not eliminated. Each is one `omit sec-tail-position-calls <reason> decision-3` line (reasons `tail-call-in-construct-frame` and `tail-call-through-builtin-callee`); where the story delivered another answer to either question, the lines follow what it delivered, and a form it did eliminate has no line. A section with an omission is `incomplete` in `expected.txt` by the rule of the checker, and the report says so.

Cases of slices delivered after 17: section 12, "A case that comes into a slice from one delivered later", decides which of them change slice: a case that failed in the start runs and passes in every run on the code of slice 17 and whose `feature` and `flag` lines name no slice delivered after 17 gets a rule line `dir <file> 17` and no line of `moves.tsv`. Which cases those are is read from the full run after the story, not estimated here; deep recursion in `test/staging/` is the likeliest.

Design it builds on: section 12 of `docs/design/engine.md` and its block as the closes of slices 11 and 12 leave them ("the longest matching prefix wins"; "a case is counted in the slice delivered last among the slices of its lines"; the rules of "A case that comes into a slice from one delivered later"); the table of slices (row 17) and the block after "Its output on this document:". Needs of other slices of this wave: this close writes the same section 12, `expected.txt` and `expected.digest` as the closes of slices 13 to 16, 18 and 19; the coordinator orders the closes by edges when the plan branches meet and the close of the slice delivered last measures the totals.

## Domain relations

- None new.

## Change

Failing check first: the gate line `test262-slice 17` with failed runs is the failing state; the story ends when the line reads every run passed and the moves check passes.

- Measure with three sets of run lines: `.out/test262-start/runs.tsv` of the commit the first story of slice 17 was merged onto and `.out/test262-base/runs.tsv` of the wave branch after `story:tail-calls-replace-the-frame` (before this story), both made by the coordinator and copied into the worktree; and `.out/test262/runs.tsv` after this change, made by the unit (`slot --timeout 30m task test262-expected`, or its parts, each part one pool job). Each failing case of slice 17 in the base runs is read with its first failure: a case that fails on the frame stack, and any run outside slice 17 that passed at the start and fails now (acceptance 3), goes back to `story:tail-calls-replace-the-frame` (the story whose merge the join added), and this story waits for its fix; a case that needs a later slice moves to it with a token of that slice found in the case or a file it includes, a rule line, and a line of `moves.tsv`. From the runs of slices delivered after 17, each case that failed at the start and passes in every run is sorted by the rule named in Context into `docs/plan/slice-17/close-into-17.tsv` (path, the slice it leaves, the line that takes it) or no line.
- `conformance/test262/sections.txt`: the section `sec-tail-position-calls`, its 18 `path` lines and its `omit` lines, as Context states them, after the `omit` line of the `[[Call]]` section (the section is lines 90 to 92 of `sections.txt` on `ce8b09cb`: `section`, `path`, `omit`; the anchor is that line, which a join may move). `conformance/test262/moves.tsv` and `later-parts.tsv` change only for a case this story moves (none expected). `docs/design/engine.md` section 12: the rule lines for a case that comes in or moves, a paragraph "Slice 17's cases that need a later slice" with each group, its count and its reason, or the sentence that there is none; the rows of slice 17 and of every slice that loses or gains a case in the table and in the block after "Its output on this document". `conformance/test262/expected.txt` and `conformance/test262/expected.digest` (written by `task test262-expected`, which `test262-check` compares: the line `test262-slice 17 35 35 0 0 35 35 0 0`, one more `test262-section` line, the line of the `[[Call]]` section, `test262-section sec-ecmascript-function-objects-call-thisargument-argumentslist incomplete 92 86 1` on the base, whose passing count rises by the cases of `call/tco-` it holds (6 on the defaults, so `92 92 1`; the run writes the exact line), and the lines of the directories that gain a passing case).
- For the coordinator, in the change that closes the slice (this story does not write these files): `website/data/status.json` (`task site-data`), `17` added to `conformance/slices-delivered.txt`, `AGENTS.md`, `README.md` and `CHANGELOG.md` with the gate's numbers, and an entry of `docs/plan/waves.md`, "Slice 17, `tail-calls`", with the two orders as delivered. The epic's counts (35 cases, 35 runs) are correct on the base and need no rewrite; the epic's "Open" section is answered by `story:tail-calls-replace-the-frame` ("As delivered").
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): this story adds no test; a single test is still terminated at 60 s and the gate's test steps still end within 120 s. The full runs are the slow lane, made in parts, each part started once, in the background, with `slot --timeout 30m` (a pool job ends after 10 minutes unless it names its time, at most 30 minutes), and a script that measures or waits runs without the `slot` prefix. The unit never runs the gate (`slot --timeout 30m task check`): the whole gate runs once on the wave branch. No Python in any command or committed file; intermediate files in the scratch directory. No `unsafe`, no third-party crate and no panic are touched. Report: the wall seconds of each part of the full run.

Writes: `docs/design/engine.md` (section 12 as listed), `conformance/test262/sections.txt`, `conformance/test262/{moves,later-parts}.tsv` (only for a move), `conformance/test262/expected.{txt,digest}`, `docs/plan/slice-17/close-into-17.tsv` (new), `docs/plan/slice-17/close-later.tsv` (a line per case this story moves, with the story list it leaves, which the coordinator edits in the same commit). The only story of order 2. Not written: every source file, `website/data/status.json`, `conformance/slices-delivered.txt`, `docs/plan/waves.md`, the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md` (the coordinator).

It depends on `story:tail-calls-replace-the-frame`, whose list is what it checks. `story:tail-calls-replace-the-frame` writes section 3 of `engine.md` in order 1, long before; no other story of the slice writes `docs/design/`.

## Requirements

None pending: `grep -c 'pending slice 17$' conformance/host/requirements.txt` prints `0`.

## Acceptance

`slot --timeout 30m task test262` (or its parts, joined as the coordinator joins them) exits 0 and prints `test262: <n> slice lines equal the design` with no other complaint and one line `test262-slice 17 <c> <r> 0 0 <c> <c> 0 0` (every case of slice 17 run and passed; 35 cases and 35 runs before any case moves or comes in, the exact `<c>` and `<r>` those the run measures and the design table states). With the three sets of run lines (start, base, after): (1) `awk -F'\t' '$2 == "17" && $5 != "Passed"' .out/test262/runs.tsv | wc -l` prints `0` (`34` over the decomposition's base run); (2) every case whose slice moves to a later one has a line of `moves.tsv`: `awk -F'\t' 'FILENAME == ARGV[1] { b[$3] = $2; next } FILENAME == ARGV[2] { m[$1] = 1; next } ($3 in b) && b[$3] == "17" && $2 != "17" && !($3 in m) { print $3; bad = 1 } END { exit bad }' .out/test262-base/runs.tsv conformance/test262/moves.tsv .out/test262/runs.tsv` exits 0; (3) no run that passed at the start of the slice fails now: `awk -F'\t' 'NR == FNR { if ($5 == "Passed") p[$3 "\t" $4] = 1; next } (($3 "\t" $4) in p) && $5 != "Passed" { print $3, $4, $6 }' .out/test262-start/runs.tsv .out/test262/runs.tsv` prints nothing; (4) every case that comes into slice 17 by a line of the block is counted there and passes in every run: `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w) && ($2 != "17" || $5 != "Passed") { print $3, $2, $5; bad = 1 } END { exit bad }' docs/plan/slice-17/close-into-17.tsv .out/test262/runs.tsv` exits 0 (an empty file passes); (5) the lists partition the slice over the base run of the join before this story: `sh docs/plan/slice-17/lists.sh .out/test262-base/runs.tsv` exits 0 and its last line reads `slice 35 lists 35 incoming 0`; (6) `grep -c '^test262-section sec-tail-position-calls ' conformance/test262/expected.txt` prints `1` and the line reads `35 35` for its two counts and the number of the omission lines the section holds as its last field (`2` on the defaults); (7) `slot task -d . -t taskfiles/test262.yml test262-moves-check` exits 0. After `{ cat conformance/slices-delivered.txt; echo 17; } > .out/slices-delivered-17.txt`, `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check HOST_REQ_DELIVERED=.out/slices-delivered-17.txt` exits 0 (`grep -c 'pending slice 17$' conformance/host/requirements.txt` prints `0`). `grep -rnE 'refuse[_a-z]*\("[^"]*", 17' crates/syntax/src crates/compiler/src | wc -l` prints `0`. The report quotes the output of each check.

## Out of scope

Any engine, compiler, parser or runner source file (a failing case of the frame stack goes back to its owner); the paragraph "Tail calls" of section 3; the epic, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/plan/waves.md`, `website/data/status.json` and `conformance/slices-delivered.txt` (the coordinator); `taskfiles/test262.yml`; the design text outside section 12.

## As delivered

Delivered on 2026-11-30 by the unit `close17` (`impl/close17`: `5120c2f2`, the correction
`16ad5652`, the wave branch taken in `867fb92c`, and `a030f04e`, on the base `887c437a`),
read by one adversary pass and by the coordinator.

- All 35 cases of the slice pass in all 35 runs (`test262-slice 17 35 35 0 0 35 35 0 0`);
  the section line reads `test262-section sec-tail-position-calls incomplete 35 35 2`.
- No case comes into the slice: `docs/plan/slice-17/close-into-17.tsv` is an empty file.
  `close-later.tsv`, `moves.tsv` and `later-parts.tsv` are unchanged.
- The two omissions of the section are `tail-call-through-builtin-callee`
  (`Function.prototype.call`, `apply`, `Reflect.apply`, a bound function and a Proxy as
  the callee keep the caller's frame) and `tail-call-in-construct-frame` (a tail call in a
  frame made by `new` keeps the frame). A direct `eval` is not among them: by the pinned
  draft it is no tail call.
- The 251 cases that did not pass in every run at the start and pass on the base are 5 of
  slice 13, 31 of slice 16, 34 of slice 17, 142 of slice 18 and 39 of slice 19.
- `staging/sm/extensions/recursion.js` stays in slice 19 with no line: neither of its two
  recursions is a tail call.
- Tests: `crates/swell/tests/tail_calls.rs` holds 29 tests where it held 14 (the story
  names none; they are the adversary's cases, adopted in the correction, and one for a
  host function as the callee of a tail call).
- No host requirement is pending for slice 17 and no refusal in the parser or the
  compiler names it.
