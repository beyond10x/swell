# Wave big-3: slice 11, modules, and slice 12, BigInt

One wave of [the wave plan](waves.md), "After slice 4: bigger waves". Proposed on 2026-11-28 and
accepted
by the operator the same day (`approval-record:wave-big-3`). Skill version 0.26.0 of
`aep:implementing`. Of the 23 stories below, those the table of "The units" marks
implemented are implemented and the others are active; the units were dispatched after the
lane unit named under "Before the wave" was merged.

The two epics follow the design's order: `epic:slice-11-modules`, then
`epic:slice-12-bigint`, which depends on it (4 of its cases call `import()` with a second
argument). Both were decomposed on 2026-11-28 on the code of `f962c324`, each read by the
four plan critics in two rounds and, after the last revision, by the coordinator
(`review-result:slice-11-round-1-acceptance` to
`review-result:slice-11-revision-2-coordinator-read`, and the same nine for slice 12).

## Before the wave

`story:slow-lane-holds-its-bound-on-the-slower-runner`, the eighth unit of the lane of wave
big-2 (`approval-record:wave-big-2-lane-unit-8`), is built before any feature unit of this
wave: the lane `slow` read 1123.4 s of its 900 on one of the forge's runner models
([wave big-2](wave-big-2.md), the fourth part, "The forge"). The plan of this wave travels
with that unit's pull request. The wave branch `wave/big-3` is cut from `main` after that
pull request is merged.

That pull request, the fourth of wave big-2, was merged on 2026-11-28 (`16e5e396`). The
forge ran the lane on its head `a748cd54` on an AMD EPYC 7763, the slower of its runner
models, in its first run (run 46123152025, attempt 1): `slow-time lane 881.9 of 900, longest
part slow-test262 581.6 of 600`, against 1,123.4 s and 604.9 s on that model before the unit.
The lane is 18.1 s under its bound and its longest part 18.4 s under its own. The story is
implemented. `wave/big-3` was cut at `16e5e396`.

## The units

Each unit has a managed worktree `swell-impl-<unit>`, a branch `impl/<unit>`, and its work
files in the directory `wave3/<unit>` of the coordinating session's scratch directory. The
stage is kept current by the coordinator.

| order | unit | story | stage |
|---|---|---|---|
| 0 | (the design author) | `story:modules-design-text` | the text is commit `6e58fba1`, merged with the fourth pull request of wave big-2; its acceptance's 18 counts hold on `16e5e396`; implemented |
| 1 | modsyntax | `story:module-syntax-and-early-errors` | `impl/modsyntax`, cut at `191775ed`; head `e70216ea` after two adversary passes (both green; 26 cases and 7 mutants taken into the tests) and three corrections, one of which brought `crates/compiler/tests/compile.rs` into the unit's writes; part run `passed 988 bound 988 B 986 F 2 R 0`; merged into `wave/big-3` as `bc40b7ac` on 2026-11-28, 11:01 CET; on `a5388472` the gate exits 0 (`19 test binaries: 2610 passed, 0 failed, 1 ignored`, `gate-time test-steps 48.6 of 120`) and the full run reads `test262 total 53801 8982 7 44812 37100 7710 2` and `test262-slice 11 1281 1833 0 0 1281 25 1256 0`: three cases pass anew (`test/language/global-code/export.js` and `import.js`, `test/staging/sm/misc/future-reserved-words.js` in non-strict code) and no other run line changed; implemented |
| 1 | bigcore | `story:swell-num-bigint-core` | `impl/bigcore`, cut at `191775ed`; dispatched on 2026-11-28, 09:38 CET; the unit hands the design's lines of decision 6 to the coordinator, who writes them on the unit's branch (`5eef3603`); adversary pass 1 red with 10 findings and 2 failing cases (a cost function that recurses without a memo, a text charged by its length and not by its digits, no test on the scratch bound); correction 1 is `88a48da6` (the 10 findings taken, 9 mutants each failing a test), and the design's paragraph of decision 6 follows it (`0c65441a`, `e06733e3`); adversary pass 2 with 8 findings and 2 failing cases (a panic of `scanned_value` for a radix outside 2 to 36 in a scan written by hand, a text length that did not saturate, step bounds too wide to fail two mutants); correction 2 is `bf90e790` (7 findings taken, 8 mutants each failing a test by an assertion; the eighth finding, the full-count time of 13 older tests, is within the repository's bound), and the design's paragraph follows it (`c4561caf`); the story's filter runs 121 tests in both modes; merged into `wave/big-3` as `64def947` on 2026-11-28, 13:04 CET; on `5cd28296` the gate exits 0 on its first run (`19 test binaries: 2705 passed, 0 failed, 1 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 49.7 of 120`) and the full run reads `test262 total 53801 8982 7 44812 37230 7580 2`, its 85,556 run lines equal to those of the run before the merge: no engine code calls `swell_num::bigint` yet; implemented |
| 2 | importcall | `story:import-call-and-import-meta-syntax` | `impl/importcall`, cut at `05f2ea63`; dispatched on 2026-11-28, 11:15 CET; head `ba00e109` after two adversary passes (both green; 6 cases and 6 mutants taken into the tests) and three corrections, one of which brought `crates/syntax/tests/modules.rs` and `crates/syntax/tests/sources.rs` into the unit's writes; part run `passed 1137 bound 1137 B 1007 F 130 R 0`; merged into `wave/big-3` as `f2c4cd95` on 2026-11-28, 12:18 CET; the gate and the full run were read on the join with the unit `modcompile`, on `46286852` (below the table); implemented |
| 2 | modcompile | `story:module-code-compiles` | `impl/modcompile`, cut at `05f2ea63`; dispatched on 2026-11-28, 11:15 CET; its brief carries the three places where the module's scope is completed by the compiler; head `d8b43ad2` after two adversary passes (both green; 13 cases and 8 mutants taken into the tests) and two corrections; the design's sentence on the slot order of a module environment follows the code (`a94f6668`); the slot line of the disassembly prints the mark of its slot; each of the 19 loops of the module step fails a test without its visit; part run `passed 985 bound 985 B 985 F 0 R 0`; merged into `wave/big-3` as `22f1951f` on 2026-11-28, 12:40 CET; the gate and the full run were read on the join with the unit `importcall`, on `46286852` (below the table); implemented |
| 2 | bigpow | `story:swell-num-bigint-powers-shifts-and-bits` | `impl/bigpow`, cut at `64def947`; dispatched on 2026-11-28, 13:05 CET; its start facts carry what the core's two adversary passes changed: no panic for an argument a caller sets, a length past `u64` answers `u64::MAX`, a step bound per cost function, the peak held as a sum of buffers; adversary pass 1 green with 8 findings (no defect of the library; 9 mutants the unit's 11 tests missed, five of them in the shifts of values of two limbs or more); correction 1 is `f671282f` (the 7 cases taken, the reach tables keyed by operation, signs and order, five bounds of `bitwise_bits` tightened, the peak of each operation held as a sum); adversary pass 2 green with 6 findings (no pair of values of up to 9 bits passes a bound; a dropped `free` of the counter and two loosened bounds failed no test); correction 2 is `9c316258` (the 4 cases taken, 12 mutants each failing a test by an assertion), and the design's sentences of decision 6 follow it (`3fc50893`); `bigint_ops::` runs 25 tests, `swell-num --test main` 238; a power keeps its untrimmed operands by the coordinator's ruling, and what that costs a base near a power of two is the backlog draft `story:a-power-of-a-base-with-low-zero-bits-is-made-by-a-shift`; merged into `wave/big-3` as `3b2bda11` on 2026-11-28, 16:08 CET; the two units were joined in one run: on `80819c5d` the full run reads `test262 total 53801 8982 7 44812 37431 7379 2`, and against the run before the two merges 201 runs pass anew (193 of slice 11, 1 of slice 15, 7 of slice 19, each a module case) and none fails anew; on `4f56200b` the gate exits 0 (`19 test binaries: 2776 passed, 0 failed, 2 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 61.5 of 120, cpu 304.3, load 26.04 on 32 cores`), after a run on the same head whose only red line was `gate-time test-steps 120.9 of 120` at a load of 35.26 on 32 cores with every test passing; none of the 201 is a case of slice 12: no engine code calls `swell_num::bigint` yet; implemented |
| 3 | modrecords | `story:module-records-loading-and-module-runs` | `impl/modrecords`, cut at `2833261f`; dispatched on 2026-11-28, 12:59 CET; its start facts carry what the three stories of orders 1 and 2 left; adversary pass 1 red with 8 findings: 4 failing cases (the promise of a graph was made and settled through calls, which spend a step, count against the re-entry bound and can throw; the order of the hook calls at the nesting bound) and 5 mutants the 13 tests of the unit missed; correction 1 is `9522c871` (the promise made and settled with no call, the finishes at the bound kept in their order, sweeps of both budgets); adversary pass 2 red with 6 findings, one a blocker: a host that finishes several requests inside one hook call got other hook calls and another end of its graph at a small `reentry_depth` than at a large one; the coordinator's decision: a walk of the loader never nests, a finish made under a walk is taken by that walk when the host code returns, and HOST-59 says so; correction 2 is `4544e88d`; head `bff56cba` (71 files, 6,024 lines added against about 2,200 in the story; 37 tests of `modules::`); part run `passed 1178 bound 1178 B 985 F 193 R 0`; merged into `wave/big-3` as `17051c0c` on 2026-11-28, 19:37 CET; its read left a backlog draft, `story:the-scoped-lists-of-an-entry-are-charged`; the two units were joined in one run: on `80819c5d` the full run reads `test262 total 53801 8982 7 44812 37431 7379 2`, and against the run before the two merges 201 runs pass anew (193 of slice 11, 1 of slice 15, 7 of slice 19, each a module case) and none fails anew; on `4f56200b` the gate exits 0 (`19 test binaries: 2776 passed, 0 failed, 2 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 61.5 of 120, cpu 304.3, load 26.04 on 32 cores`), after a run on the same head whose only red line was `gate-time test-steps 120.9 of 120` at a load of 35.26 on 32 cores with every test passing; the join gate first failed on `80819c5d` because the changelog did not name `HOST-59` as changed, which `4f56200b` adds; implemented |
| 4 | modlink | `story:module-linking-and-evaluation` | `impl/modlink`, cut at `4f56200b`; dispatched on 2026-11-28, 20:01 CET; its first report was red by one case of 122, `test/language/module-code/instn-named-bndng-dflt-star.js`, which imports a namespace beside a default: the case moved to the list of `story:module-namespace-objects` (121 here, 71 there); adversary pass 1 red with 13 findings, one a blocker: an evaluation that a budget ended before its first module was marked left a pending promise on a `Linked` module, which every later `evaluate_module` answered without running a body; 12 mutants passed the unit's tests; correction 1 is `db45a743` (three states after a terminated evaluation and no pending promise, sweeps of both budgets, the two reads `module_terminated` and `module_evaluation_error` of the design, which no story owned); adversary pass 2 red with 8 findings, no blocker: an importer loaded after a termination could never be linked, and `link` of a linked chain of 100 cost 200 steps after a termination where it cost 1 before; the coordinator's ruling: `ModuleTerminated` is the answer of `evaluate_module` alone, `link` makes no walk for a marked module and an importer of one links, and HOST-74 says so; correction 2 is `aaeece29`; head `a1dcf26e` (57 files, 6,240 lines added against about 1,800 in the story; 92 tests of `modules::`); part run `passed 419 bound 419 B 298 F 121 R 0`; merged into `wave/big-3` as `28941e6c` on 2026-11-29, 00:35 CET; on `cb444f99` the full run reads `test262 total 53801 8982 7 44812 37557 7253 2` and `test262-slice 11 1281 1833 0 0 1281 472 809 0`, and against the run before the merge 126 runs pass anew and none fails anew: the 121 cases of the story's list, 2 cases of slice 19 (`test/staging/sm/`), and 3 cases of later lists, one of `story:import-meta` (a direct `eval` of `import.meta`, an early error) and two of `story:json-modules` with a `resolution` `SyntaxError`, which pass because the host of the runner supports no import attribute yet, so a graph with `type: "json"` is rejected with a `SyntaxError` before any file is loaded (HOST-58), and so prove nothing before that story; on `7732f4d7` the gate exits 0 on its first run (`19 test binaries: 2838 passed, 0 failed, 3 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 76.9 of 120, cpu 247.9, load 13.78 on 32 cores`); implemented |
| 5 | namespace | `story:module-namespace-objects` | `impl/namespace`, cut at `1c35ca30`; dispatched on 2026-11-29, 00:54 CET; its first report was red by two tests of `crates/syntax/tests/modules.rs` that expected the hold the story lifts: the test files of `crates/syntax/tests/` whose tests go red by the lift of a unit's own hold joined the writes of the three units that lift one, for the expectations of that hold only; adversary pass 1 green with 6 findings and 12 cases, none failing; of 32 mutants 5 passed the unit's tests, two of them gaps (the trace of [[Module]] in the namespace, the trace of [[Namespace]] in the record) and three arms no test can tell from the ordinary method ([[GetPrototypeOf]], [[PreventExtensions]], [[Get]]); correction 1 is `1775a65c` (the 12 cases taken, the trace of each resolution's module removed since the walk from [[Module]] reaches it, a comment on each of the three arms, the CPU seconds read as user and system time alone); no second pass, the coordinator read the correction's 22 library lines and the two mutants' logs in its place; head `1775a65c` (17 files, 2,020 lines added against about 900 in the story; 21 tests of `module_namespaces::`); part run `passed 844 bound 844 B 773 F 71 R 0`; merged into `wave/big-3` as `4eb60025` on 2026-11-29, 02:26 CET; on `7fa71511` the full run reads `test262 total 53801 8982 7 44812 37629 7181 2` and `test262-slice 11 1281 1833 0 0 1281 543 738 0`, and against the run before the merge 72 runs pass anew and none fails anew: the 71 cases of the story's list and one case of slice 19 (`test/staging/sm/module/bug1488117.js`); on `7fa71511` the gate exits 0 on its first run (`19 test binaries: 2865 passed, 0 failed, 3 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 43.4 of 120, cpu 324.8, load 8.29 on 32 cores`); implemented |
| 5 | importmeta | `story:import-meta` | `impl/importmeta`, cut at `1c35ca30`; dispatched on 2026-11-29, 00:54 CET; its first report was red by two tests of `crates/syntax/tests/import_call.rs` that expected the hold the story lifts (the ruling in the row of `namespace`); adversary pass 1 red with 3 findings and 9 cases, 1 failing: an interrupt set inside `host_finalize_import_meta` ended the run and the object was kept, where one set inside the properties hook kept none; two mutants passed the unit's tests (the check of a returned key, the `running()` read after the finalize hook); the ruling: a termination inside either hook keeps no object; correction 1 is `f18fbea4` (the interrupt read after both hooks, the 9 cases taken, the test of HOST-224 a loop over a stale and a foreign key and value at three positions, a list of 10,000 pairs against the memory budget, 11 mutants each failing a test); pass 2 red by one finding and no failing case: no test held the budget that ends at the step before the finalize hook, so a mutant that charges that step after the call passed; correction 2 is `b660d544` (the adversary's two cases, the test file only); the coordinator's read in place of a third pass; head `b660d544` (18 files, 1,413 lines added against about 450 in the story; 15 tests of `import_meta::`); part run `passed 6 bound 6 B 1 F 5 R 0`; merged into `wave/big-3` as `636fc379` on 2026-11-29, 03:04 CET, with five files resolved by the coordinator (a module record is 224 bytes with both units of the order, and two tests of the namespace unit expected the hold this unit lifts), the joined tree tested before the merge (167 tests of both units' filters in both collection modes); on `6cbab877` the full run reads `test262 total 53801 8982 7 44812 37634 7176 2` and `test262-slice 11 1281 1833 0 0 1281 548 733 0`, and against the run before the merge 5 runs pass anew and none fails anew: 5 cases of the story's list, whose sixth passed before; on `6cbab877` the gate exits 0 on its first run (`19 test binaries: 2883 passed, 0 failed, 3 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 45.6 of 120, cpu 331.9, load 12.22 on 32 cores`); implemented |
| 5 | tla | `story:top-level-await` | `impl/tla`, cut at `1c35ca30`; dispatched on 2026-11-29, 00:54 CET; adversary pass 1 red with 7 findings and 20 cases, 4 failing: a checkpoint that a host function makes inside a module body ran a settling job while modules of that evaluation were `Evaluating` (with an awaiting sibling the root's body never ran; inside a cycle the awaiting module stayed `EvaluatingAsync` for good), a termination in a settling job left a second graph waiting where the documentation named the cut module only, and a resumption refused at the re-entry bound had nothing asserted about what the host sees; one mutant of ten (the trace of `Slots::AsyncModule`) passed the unit's 7 tests; the rulings: a checkpoint inside `evaluate_module` takes no job (HOST-225, new, decision 10 of the host interface), the modules a cut settling job had gathered stay `EvaluatingAsync` whichever graph they belong to, a refused resumption stands as for an `async` function with its `RangeError` given to `host_clean_up_after_job`; correction 1 is `48df18a6` (6 library lines for the refusal, the 20 cases taken); pass 2 red by two findings and no failing case, 4 new cases: the changelog did not name HOST-225 (the coordinator's, written at the merge), and one test read 2.22 CPU seconds once under a bound of 2; correction 2 is `e35dc32a` (two test files: that test split into four that read 0.38 to 0.40 each, the 4 cases taken, the one over every end of an evaluation split into four); the coordinator's read in place of a third pass; head `e35dc32a` (28 files, 3,114 lines added against about 1,100 in the story; 36 tests of `top_level_await::`); part run `passed 538 bound 538 B 298 F 240 R 0`; merged into `wave/big-3` as `f6b3e9a5` on 2026-11-29, 03:21 CET, with nine files resolved by the coordinator (a module record is 280 bytes with three units of the order; the one hold left is `dynamic import`, and the tests of the holds, where each unit had taken another's hold, take it), the joined tree tested before the merge (268 tests of the three units' filters in both collection modes); on `cb3d6292` the full run reads `test262 total 53801 8982 7 44812 37875 6935 2` and `test262-slice 11 1281 1833 0 0 1281 789 492 0`, and against the run before the merge 241 runs pass anew and none fails anew: the 240 cases of the story's list and one case of the list of `story:dynamic-import` (`top-level-await/syntax/catch-parameter.js`); on `cb3d6292` the gate exits 0 on its first run (`19 test binaries: 2922 passed, 0 failed, 3 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 91.0 of 120, cpu 368.2, load 33.70 on 32 cores`); implemented |
| 5 | jsonmod | `story:json-modules` | `impl/jsonmod`, cut at `1c35ca30`; dispatched on 2026-11-29, 00:54 CET; adversary pass 1 red with 11 findings and 11 cases, 1 failing: a `link` that a step budget ended left the JSON module `Linked` while the rest of the graph went back to `Unlinked` (HOST-75), and `evaluate_module` of it then answered a fulfilled promise; three mutants passed the unit's tests (the UTF-8 copy made without its charge, the parser's charges not credited, a new environment at every link) and a fourth the runner's (every name of a JSON module resolving); the rulings: HOST-75 holds for a JSON module, which a terminated link sets back to `Unlinked` while it keeps its environment, and one linked before the call is not touched; the `SyntaxError` of a module text reads `JSON module: the text is not JSON at code unit N`; the runner's field `load_cause`, which nothing set, goes; the order of the charges and the new draws of the fuzz stand; correction 1 is `96b4b8f5` (38 library lines, the 11 cases taken); pass 2 red by one warning and four notes and no failing case, 7 new cases: with the status check of the first ruling removed all 16 tests of the unit passed, and three of the new cases read over a test's CPU bound alone (up to 2.89 CPU seconds under a bound of 2); correction 2 is `c5effc45` (three lines of documentation in `link.rs`, the 7 cases taken, each sweep of the memory budget split into three tests over the rooms from 0, 360 and 720, every test at most 0.61 CPU seconds in the default mode and 0.96 with a collection at every safe point; the status check removed fails three tests); the coordinator's read in place of a third pass; head `c5effc45` (55 files, 3,059 lines added; 37 tests of `json_modules::`, 39 of `run::`); part run `passed 87 bound 87 B 79 F 8 R 0`; merged into `wave/big-3` as `c715d7ad` on 2026-11-29, 03:50 CET, with two files resolved by the coordinator (a module record is 296 bytes with the four units of the order; the constructor of a JSON module's record takes the default of the three states the other units gave the record), the joined tree tested before the merge (338 tests of the four units' filters in both collection modes); on `fc325283` the full run reads `test262 total 53801 8982 7 44812 37884 6926 2` and `test262-slice 11 1281 1833 0 0 1281 798 483 0`, and against the run before the merge 9 runs pass anew and none fails anew: 8 cases of the story's list, whose other two passed before, and one case of the list of `story:dynamic-import` (`import-attributes/json-via-namespace.js`); on `fc325283` the gate exits 0 on its first run (`19 test binaries: 2963 passed, 0 failed, 3 ignored`, `gate-selftest: 119 passed, 0 failed`, `gate-time test-steps 44.2 of 120, cpu 333.3, load 8.10 on 32 cores`); implemented |

The join of the two units of order 2 of slice 11, on `46286852` (2026-11-28): the full run
reads `test262 total 53801 8982 7 44812 37230 7580 2` and `test262-slice 11 1281 1833 0 0
1281 155 1126 0`. Against the run before the two units, 130 cases pass anew in 249 runs,
all of the list of `story:import-call-and-import-meta-syntax`; 8 run lines of 4 cases fail
with another message (3 cases of `import()` with a second argument now stop at a BigInt
literal, and one case counts 4 refusals where it counted 8); no run that passed fails. The gate exits 0
on its second run (`19 test binaries: 2645 passed, 0 failed, 1 ignored`, `gate-selftest: 119
passed, 0 failed`, `gate-time test-steps 44.8 of 120`). Its first run on the same head ended
with exit 201: `gate-selftest: 118 passed, 1 failed`, the self-test
`slow-collect-a-lane-reads-only-its-own-build` of the lane `slow`, which neither unit
touches; every other step of that run passed. What the failed run left is the backlog draft
`story:slow-wait-counts-its-bound-in-whole-seconds`: the lane's wait counts its bound in
whole seconds and ended about 3 s into a bound of 4 s.

## The stories

On the base, 23 of the 1,281 cases of slice 11 pass (1,833 runs) and 39 of the 381 cases of
slice 12 (760 runs); 32 host requirements are pending for slice 11, and the design text adds
one, and 3 for slice 12. The order below follows the stories' edges, with the edges between
the two slices set on the join of the two plan branches: `swell-num-bigint-core` after
`modules-design-text` (both write `docs/design/engine.md`), `bigint-values-and-literals`
after `dynamic-import` (the last story of slice 11 that writes the parser, the compiler, the
interpreter's dispatch and the heap, which the values story writes too), and the close of
slice 12 after the close of slice 11. The two stories of `swell-num` share no engine file
with slice 11 and are built beside its first orders.

Stories of one order are built at the same time, each in a managed worktree of its own; each
names its hunk in every file it shares with a story of its order ([the plan page](waves.md),
"Slice 11" and "Slice 12").

| order | story | slice | cases | runs |
|---|---|---|---|---|
| 0 | `modules-design-text` (the design author's, before the first unit) | 11 | 0 | 0 |
| 1 | `module-syntax-and-early-errors` | 11 | 3 | 6 |
| 1 | `swell-num-bigint-core` | 12 | 0 | 0 |
| 2 | `import-call-and-import-meta-syntax` | 11 | 152 | 291 |
| 2 | `module-code-compiles` | 11 | 0 | 0 |
| 2 | `swell-num-bigint-powers-shifts-and-bits` | 12 | 0 | 0 |
| 3 | `module-records-loading-and-module-runs` | 11 | 193 | 193 |
| 4 | `module-linking-and-evaluation` | 11 | 121 | 121 |
| 5 | `module-namespace-objects` | 11 | 71 | 71 |
| 5 | `top-level-await` | 11 | 240 | 240 |
| 5 | `import-meta` | 11 | 6 | 6 |
| 5 | `json-modules` | 11 | 10 | 10 |
| 6 | `dynamic-import` | 11 | 485 | 895 |
| 6 | `ess-target-module-commands` | 11 | 0 | 0 |
| 6 | `module-determinism-and-emulated-loading` | 11 | 0 | 0 |
| 7 | `cli-module-loader` | 11 | 0 | 0 |
| 7 | `bigint-values-and-literals` | 12 | 146 | 291 |
| 8 | `slice-11-conformance-close` | 11 | the lists | |
| 8 | `bigint-comparison-and-loose-equality` | 12 | 42 | 84 |
| 8 | `bigint-arithmetic-and-bitwise-operators` | 12 | 46 | 92 |
| 8 | `bigint-constructor-and-prototype` | 12 | 100 | 199 |
| 9 | `bigint-json-number-and-joined-cases` | 12 | 43 | 86 |
| 10 | `slice-12-conformance-close` | 12 | the lists | |

The case lists are in `docs/plan/slice-11/` and `docs/plan/slice-12/`; `lists.sh` of each
proves that its lists partition the slice (`slice 1281 lists 1281 incoming 0` and `slice 381
lists 381 incoming 0` over the full run of the base). The 4 cases of slice 12 that need
`import()` are on the list of its close.

## What the wave decides beside the stories

- The design text of modules is a story of the design author
  (`story:modules-design-text`): the paragraphs "Modules" and "Module records" of
  `docs/design/engine.md` and one host requirement, HOST-224. They state what the
  decomposition decided inside the epic's decisions: an arena of module records beside the
  scripts, the import slots of a module environment as a slot kind of their own, the graph
  walks on explicit work stacks charged to the memory budget, the module body as a frame of
  its own.
- The command-line host loads a module file and its static imports from disk
  (`story:cli-module-loader`): section 9 of the design lists "scripts and modules from files
  through the command-line host" among what the engine proves. The epic's bullet that left
  every loader to the host is rewritten at the close of the slice. `import()` and JSON
  modules in the command-line host stay for a later slice.
- BigInt: the five questions of the decomposition are settled on the option all four critics
  took; the limit `bigint_bits` is recorded as an omission in
  `conformance/test262/sections.txt` under decision 3 of the host interface, beside the
  string-length limit.

## Rules of the wave

As in wave big-2 ([the plan page](waves.md), "How a wave runs"): one implementor per story,
the failing test first; two adversary passes and the coordinator's reading before a merge;
the gate as the forge's runner runs it on the wave branch at every join; a finding that was
there before the unit is filed as a backlog draft and enters no wave before the planned
waves are delivered. One pull request per batch from the wave branch: the first when slice
11 is closed, the second when slice 12 is closed; the wave branch is pushed when a batch is
ready and not for each commit.

Drafts outside the wave that write a file a story of the wave writes get no edge now, since
no wave takes them before this one is delivered:
`story:spec-scenarios-for-the-numbers-and-dates-requirements` (three files of
`ess-target-module-commands`), `story:promise-closure-boxes-are-charged-in-a-library-test`,
`story:charge-comes-before-the-reservation`, `story:unsigned-binaries-documented`,
`story:binaries-signed` and `story:stack-tests-hold-in-the-stack-debug-profile`.
