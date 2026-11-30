# Wave big-4: slices 13 to 19

One wave of [the wave plan](waves.md), "After slice 4: bigger waves". Opened on 2026-11-29
on the operator's typed order of that evening: "we have a lot compute atm - lets use many
cheaper agents to move fast - lets get 100% coverage tonight". The coordinating session
reads it so: every case of test262 that the runner runs passes, which is slices 13 to 19
delivered (slices 20, 21 and the stage-3 proposals stay excluded from the run); and the
stories of a slice start as soon as its plan has passed the plan critics, with no further
round of acceptance (`approval-record:wave-big-4-slice-13` to `-slice-19`, one per slice).
Skill version 0.26.0 of `aep:implementing`.

The wave runs on the wave branch of wave big-3, `wave/big-3`, and travels in the same pull
request: the organization's forge takes one integration branch per repository. On the base
of the wave (`ce8b09cb`, the join of slice 12) the full run reads `test262 total 53801 8982
7 44812 38722 6088 2`: 38,722 of the 44,812 run cases pass, and 6,087 of the 6,088 that
fail are counted in slices 13 to 19.

## The plans

Each of the seven epics was decomposed on 2026-11-29 on the code of `ce8b09cb`, in its own
worktree, all seven at the same time. The four plan critics read each slice once; the
decomposer revised on their findings and the coordinating session read the revision in
place of a second round (one `review-result:slice-<n>-round-1-panel` per slice holds the
four reviews and that read). Ten rulings of the coordinating session hold for every slice
and are carried by the stories: a range of new host requirement numbers per slice; design
text, the changelog and the planning files are written by the coordinator from a unit's
notes; a design decision is carried by the story that builds the part; compiler goldens
that another unit adds are regenerated on the join; no call is in tail position while a
disposal of `using` is pending; every story names its insertion point in a shared engine
file; a story's guard is its part run and the join's full run guards the rest; the close
of slice 12 took 10 cases out of slices 15 and 19; a story adds few tests of its own; a
test of an earlier slice that a change turns red is named by the story that changes it.

The case lists, guards and counting scripts of a slice are in `docs/plan/slice-<n>/`; the
orders inside a slice are in [the wave plan](waves.md), one section per slice.

## The units

Each unit has a managed worktree `swell-impl-<unit>`, a branch `impl/<unit>`, and its work
files in the directory `wave4/<unit>` of the coordinating session's scratch directory. The
stage is kept current by the coordinator.

| slice | unit | story | stage |
|---|---|---|---|
| 19 | exclcase | `story:exclude-case-rule-line` | `impl/exclcase`, cut at `db0886e9`; adversary pass 1 red: the reader took any path that starts with `test/`, and three mutants passed the unit's tests; correction 1 is `16123fe3` (a line names the whole path of one `.js` file under `test/` with no empty, `.` or `..` segment; four tests from the adversary's cases); merged into `wave/big-3` as `545fb213` on 2026-11-29, 23:44 CET; the three `exclude-case` lines are written by the close of slice 19; the gate and the full run are read on the next join |
| 19 | strlimit | `story:string-length-limit-before-the-memory-budget` | `impl/strlimit`, cut at `db0886e9`; the test262 runner's String limit is 2^26 units at a memory budget of 512 MiB, the ratio of HOST-20; adversary pass 1: no case fails by the lower limit, a test of the behaviour was missing; correction 1 is `f896343d` (two tests with the fixture `string-limit`); merged into `wave/big-3` as `88830940` on 2026-11-29, 23:50 CET; the pass left two backlog drafts, `story:replace-all-refuses-a-result-over-the-string-limit-before-it-lists-the-matches` and `story:the-shell-default-limits-keep-a-string-error-before-the-memory-budget`; the gate and the full run are read on the next join |
| 19 | fnparam | `story:function-declaration-named-like-a-destructured-parameter` | `impl/fnparam`, cut at `db0886e9`; head `0859ef8d`, 2 files and 20 added lines: the store of the function declarations in `compile_function` takes a lexical binding, `resolve.rs` is untouched; adversary pass 1 found nothing (43 scripts, 15 of them red on the base; two mutants fail the unit's own script); part run `passed 669 bound 669 B 668 F 1 R 0`; merged into `wave/big-3` as `22ccd3a7` on 2026-11-29, 23:58 CET; the gate and the full run are read on the next join |
| 19 | optchain | `story:optional-chain-evaluation-defect` | `impl/optchain`, cut at `db0886e9`; head `2f068cc2`: one arm in `callee()` of the compiler for a call of a call inside an open optional chain; adversary pass 1: no defect, the guard of the arm had no test; correction 1 adds a golden source; merged `e96e0f94` |
| 19 | millions | `story:a-script-of-millions-of-statements-fits-the-memory-budget` | `impl/millions`, cut at `db0886e9`; adversary pass 1: the flat list held in every attack; a list nested in a block or a body still holds one entry per statement, as on the base (a story of the backlog); correction 1 is `04e5f0f3` (the cases of the pass are the unit's); the unit took the wave branch (`9d57361c`: the for-in head with an initializer changes the same matches) and moved one step pin (`f38ca09c`); merged into `wave/big-3` as `f3b1e246` on 2026-11-30 |
| 17 | tailcalls | `story:tail-calls-replace-the-frame` | `impl/tailcalls`, cut at `88b4acdf`; adversary pass 1: no defect, two missing tests, one stale doc line, one dead guard; correction 1 is `27f093f8`; merged into `wave/big-3` as `88bf5f98` on 2026-11-30; the full run after it passes the 35 cases of slice 17 |
| 16 | weakref | `story:weak-ref-and-kept-objects` | `impl/weakref`, cut at `88b4acdf`; adversary pass 1: a checkpoint made by a host function inside a running script cleared the kept list, four mutants passed the tests; correction 1 is `aff8d5b8`; merged into `wave/big-3` as `3efb58d3` on 2026-11-30 |
| 16 | registry | `story:finalization-registry-and-cleanup-jobs` | `impl/registry`, cut at `88b4acdf`; adversary pass 1: three defects (the step budget did not cover a cleanup job among them), one room that does not come back, three mutants passed the tests; correction 1 is `49d74a63`, and the unit took the wave branch (`cbef53e0`: its clearing pass is a kind of the list the pass after marking serves); with the adversary, pass 2 |
| 15 | iterground | `story:iterator-constructor-helper-objects-and-from` | `impl/iterground`, cut at `45981326`; adversary pass 1: no defect, four mutants passed the tests, one redundant keep; correction 1 is `33a00cc2`; merged into `wave/big-3` as `85dd6f71` on 2026-11-30 |
| 15 | dispcore | `story:resources-symbols-suppressed-error-and-disposal-core` | `impl/dispcore`, cut at `45981326`; adversary pass 1: three defects in `ops/disposal.rs` (values not held across a call of the async disposal, a kept reserve one short, a termination handed in not honoured), five mutants passed the tests; correction 1 is `e0a63b20`; merged into `wave/big-3` as `144269bd` on 2026-11-30; correction 2 is `792e8a8a` (two tests of the library started a thread, which the source scan of HOST-1 refuses), merged as `2077eaaa` |
| 15 | usingsyn | `story:using-declarations-syntax-and-early-errors` | `impl/usingsyn`, cut at `45981326`; adversary pass 1: no defect, four mutants passed the tests, one dead field; correction 1 is `1a01c837`; merged into `wave/big-3` as `a4c06c0c` on 2026-11-30 |
| 13 | arraybuf | `story:array-buffer` | `impl/arraybuf`, cut at `46146a3f`; adversary pass 1: two red cases (the room of a resizable buffer, a resize cut by the step budget) and five mutants; correction 1 is `cb167e36`; merged into `wave/big-3` as `c9f6ae73` on 2026-11-30 |
| 13 | float16 | `story:float16-and-element-codecs` | `impl/float16`, cut at `46146a3f`; adversary pass 1: no defect, two notes, three mutants that only the pass's cases fail; correction 1 is `b4d2bfca`; merged into `wave/big-3` as `715be40c` on 2026-11-30 |
| 18 | htmlcomm | `story:annexb-html-like-comments` | `impl/htmlcomm`, cut at `c4a79e4a`; adversary pass 1: one blocker (a test of the conformance target still expected the refusal), two mutants passed the tests; correction 1 is `a618e4d9`; merged into `wave/big-3` as `5b3b114f` on 2026-11-30 |
| 18 | forin | `story:annexb-for-in-initializer-and-call-targets` | `impl/forin`, cut at `c4a79e4a`; adversary pass 1: no defect, one mutant passed the tests; correction 1 is `14eaa726`; merged into `wave/big-3` as `281c98e1` on 2026-11-30 |
| 18 | strescape | `story:annexb-string-and-escape-functions` | `impl/strescape`, cut at `c4a79e4a`; adversary pass 1: no wrong case; 15 of 16 mutants passed the tests (the text the functions answer was pinned only by test262); correction 1 is `8b6746c3`; merged into `wave/big-3` as `5fc98141` on 2026-11-30; correction 2 is `d9aafa90`: two older tests that the full gate on `887c437a` showed red through the new properties (the last own names of the global object, the steps of a for-in over a String object), merged as `58404788` on 2026-11-30 |
| 18 | datemeth | `story:annexb-date-methods` | `impl/datemeth`, cut at `c4a79e4a`; adversary pass 1: five mutants passed the tests; correction 1 is `cbac2fd7`, correction 2 is `08c4fdda` (`setYear` keeps the order of the pinned draft: the local time before the conversion of the year); merged into `wave/big-3` as `edc4ae6c` on 2026-11-30 |
| 18 | recompile | `story:annexb-regexp-compile` | `impl/recompile`, cut at `c4a79e4a`; adversary pass 1: no wrong answer, one mutant passed the tests (the owned bytes of a replaced program), one trace not needed (a RegExp kept its realm alive); correction 1 is `de4319e9`; merged into `wave/big-3` as `786ba81e` on 2026-11-30 |
| 18 | objproto | `story:annexb-object-proto-and-accessors` | `impl/objproto`, cut at `c4a79e4a`; adversary pass 1: one blocker (the walk of `__lookupGetter__` and `__lookupSetter__` did not hold its level across a Proxy trap), seven mutants passed the tests; correction 1 is `7d39d61c`; merged into `wave/big-3` as `906be0e8` on 2026-11-30 |
| 18 | fncaller | `story:annexb-function-caller` | `impl/fncaller`, cut at `c4a79e4a`; adversary pass 1: no defect in the engine, three weak tests; correction 1 is `9762b9f3`; merged into `wave/big-3` as `802c1b50` on 2026-11-30 |
| 18 | htmldda | `story:annexb-html-dda` | `impl/htmldda`, cut at `c4a79e4a`; adversary pass 1: no wrong case; `??` and `?.` cost 9 instructions where the base cost 4, one dead arm, mutants that only a golden fails; correction 1 is `db186ebf`; merged into `wave/big-3` as `1849b961` on 2026-11-30 |
| 12 | realmjson | `story:bigint-json-number-and-joined-cases` | `impl/realmjson`, cut at `a8247f02`; a correction: `builtins_bigint_json_and_number::json_stringify_at_the_memory_budget` ends on the memory budget in the lane `slow` at realm size 200 with a collection at every safe point; in work |
| 18 | iflabel | `story:annexb-if-and-labelled-functions` | `impl/iflabel`, cut at `3efb58d3`; adversary pass 1: the parser answers held; three behaviours had no test that fails when they break (the credit of a dropped label, the count of refusals, the refused run of the runner); correction 1 is `ed86a7b4`; merged into `wave/big-3` as `e0d1542a` on 2026-11-30 |
| 13 | typedground | `story:typed-array-ground` | `impl/typedground`, cut at `da7eb749` (the wave head `b85ae4d1` with `impl/arraybuf` at `e4a47b63`); with the implementor |
| 13 | dataview | `story:data-view-ground` | `impl/dataview`, cut at `74d2511e` (the wave head `b85ae4d1` with `impl/arraybuf` at `e4a47b63`); adversary pass 1: no defect, and no test of the unit (19 mutants passed the gate); correction 1 is `182f0e93` (the cases of the pass are the unit's, the trace sites of DataView and ArrayBuffer in the collector's layout test), the unit took the wave branch (`1297208a`), head `3f1b7c87`; merged into `wave/big-3` as `e2af2119` on 2026-11-30 |
| 15 | iterlazy | `story:iterator-lazy-helpers` | `impl/iterlazy`, cut at `3672227b` (the wave head `b85ae4d1` with `impl/iterground` at `52984ad9`); head `55e2eb5f`; with the adversary, pass 1 |
| 15 | itercons | `story:iterator-consumers` | `impl/itercons`, cut at `22d28595` (the wave head `b85ae4d1` with `impl/iterground` at `52984ad9`); with the implementor |
| 15 | iterzip | `story:iterator-concat-zip-chunks-and-windows` | `impl/iterzip`, cut at `2c23fbee` (the wave head `b85ae4d1` with `impl/iterground` at `52984ad9`); head `1f138825`; with the adversary, pass 1 |
| 15 | usingrun | `story:using-declarations-run` | `impl/usingrun`, cut at `ae6c7cda` (the wave head `b85ae4d1` with `impl/dispcore` at `3d729192`); head `ff86eef5`; with the adversary, pass 1 |
| 15 | dispstack | `story:disposable-stack` | `impl/dispstack`, cut at `5c5f393c` (the wave head `b85ae4d1` with `impl/dispcore` at `3d729192`); head `06ea22ab`; with the adversary, pass 1 |
| - | gateroom | `story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge` | `impl/gateroom`; the gate compares a digest of the sources of the planted scripts and the lane `slow` runs the scripts; one adversary pass and two extensions, head `80e69404`; merged into `wave/big-3` as `bcff0e8e` on 2026-11-30 |
| - | benchswell | `story:swell-in-the-benchmarks` | `impl/benchswell`, on `26f99619`, the head of the branch of the benchmark harness, which the merge brings with it; the release 0.12.0 and the commit `edc4ae6c` measured on the benchmark node; adversary pass 1: six red cases; correction 1 is `6c6c902f`; two extensions (the compare page takes the second configuration; the rule that cuts a home path), head `aa81b33a`; merged into `wave/big-3` as `1f9d900a` and `eeaea36e` on 2026-11-30 |
| 18 | fnhoist | `story:annexb-function-code-hoisting` | `impl/fnhoist`, cut at `6b4c1cbd`; head `95223f46`; with the adversary, pass 1 |
| 15 | asyncstack | `story:async-disposable-stack` | `impl/asyncstack`, cut at `6b4c1cbd`; head `fdbbcf6c`; with the adversary, pass 1 |
| 17 | close17 | `story:slice-17-conformance-close` | `impl/close17`, cut at `887c437a`; adversary pass 1: no defect of the engine or the runner, six wrong or loose sentences in the design text of the section, nine cases written; correction 1 is `16ad5652` (the sentences set right against the pinned draft, 29 tests of tail calls where there were 14), the unit took the wave branch (`867fb92c`), head `a030f04e`; merged into `wave/big-3` as `a300222e` on 2026-11-30: all 35 cases of slice 17 pass in all 35 runs |
| 14 | jobtokens | `story:host-job-tokens-and-run-job` | `impl/jobtokens`, cut at `cbef53e0` (the head of `impl/registry`, which holds the wave head `c35ac049`); head `b7add7ec`; with the adversary, pass 1 |
| 18 | glhoist | `story:annexb-global-code-hoisting` | `impl/glhoist`, cut at `95223f46` (the head of `impl/fnhoist`); with the implementor |
| 18 | evhoist | `story:annexb-eval-code-hoisting` | `impl/evhoist`, cut at `95223f46` (the head of `impl/fnhoist`); with the implementor |
| - | gatetime | `story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node` | `impl/gatetime`, cut at `1a5c7be2`; ordered before the next feature unit, since the test steps of the gate read 145.4 s of 120 on the loaded build node; with the implementor |
