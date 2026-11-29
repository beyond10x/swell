---
format: aep.planning-md/3
id: review-result:jsonmod-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit jsonmod after two adversary passes: ready to merge'
relations:
- reviews: story:json-modules
revision: 1
---
Coordinator's read of the unit `jsonmod` (`story:json-modules`, wave big-3, slice 11,
order 5) after two adversary passes and two corrections, 2026-11-29. Verdict: ready to
merge into the wave branch.

What the unit is. JSON modules: `parse_json_module` on `Agent`, `Cx` and `HookCx`
(ParseJSONModule), the module record of the synthetic kind whose one export `default` is
the value of the text (`crates/swell/src/module/json.rs`), the test of HOST-64 (a request
with `type: "json"` takes only a JSON module), and the test262 runner's support of the
import attribute `type`.

The branch `impl/jsonmod`, base `1c35ca30`, head `c5effc45`, four commits; 55 files, 3,059
lines added and 91 removed; 384 lines added under `crates/swell/src` in 7 files,
`module/json.rs` 228 lines, `crates/swell/tests/json_modules.rs` 1,980 with 37 tests:

- `69d920d5`, the unit's work (20 files, 1,194 lines added; 5 tests of `json_modules::`).
- `df4969c5`, the coordinator's: `docs/design/engine.md` only (decision 3, "Modules", item
  2: what the record of a JSON module keeps; the runner's section: the kind by the
  attribute, one module per path and kind).
- `96b4b8f5`, correction 1 (29 files, 1,192 lines added and 53 removed; 38 lines added
  under the two `src` trees).
- `c5effc45`, correction 2 (13 files, 745 lines added and 55 removed; three lines of
  documentation in `crates/swell/src/module/link.rs`, the rest tests and one fixture tree).

Pass 1 (on `69d920d5`): red, 11 cases, 1 failing, 11 findings, 3 mutants passing the
unit's tests. The failing case: a `link` that a step budget ended left the JSON module
`Linked` while the root and the other module went back to `Unlinked` (HOST-75);
`evaluate_module` of the JSON module then answered a fulfilled promise. The three mutants:
the UTF-8 copy of the text made without its charge, the parser's charges not credited, and
a new environment made at every link. A fourth, every name of a JSON module resolving,
passed the runner's tests.

The coordinator's rulings, which correction 1 built:

1. HOST-75 holds for a JSON module, and `link.rs` joined the unit's writes for it: a JSON
   module the walk makes `Linked` goes on the list the walk undoes, its room charged
   first, and a `link` that ends in `Terminated` sets it back to `Unlinked`; it keeps its
   environment, which the next `link` finds. A JSON module linked before the call is not
   touched.
2. The adversary's 11 cases join the unit, and each of the four mutants and the undo
   removed fails a named test.
3. The `SyntaxError` of a module text that is not JSON reads `JSON module: the text is not
   JSON at code unit N`; `JSON.parse` keeps its own prefix; one parser, the prefix given by
   the caller.
4. `RunnerHost::load_cause`, which nothing set, and its branch in the runner's `run.rs`
   go.
5. The order of the charges (memory before the steps for a UTF-8 text) and the new draws
   of the fuzz stand.
6. A request without `type` finished with a JSON module answers `Normal(())`, and one
   assertion holds it.

Pass 2 (on `96b4b8f5`): red by one warning and four notes, 7 new cases, none failing; the
findings of pass 1 closed or standing by a ruling. The warning: with the status check of
ruling 1 removed (a JSON module linked before the call is then undone by a terminated
link) all 16 tests of the unit passed. The notes: after a `link` that throws, a JSON module
the call made `Linked` stays `Linked`, which the text did not say for a JSON module; the
mutant that pushes the module on the list before its link is equivalent; the documentation
of the comparison test named a nesting limit the JSON parser does not have; a dropped
`HostBytes` is credited at the next sweep or the next host charge, which is its
documentation and was there before the unit. Three of the 7 cases read over a test's CPU
bound alone (up to 2.35 CPU seconds in the default mode under a bound of 1.5, up to 2.89
with a collection at every safe point under a bound of 2).

Correction 2 changed no code line of a library. The 7 cases joined. Each sweep over the
memory budget, at a stride of one byte, became three tests over the rooms from 0, from 360
and from 720 until a room links the graph (the graphs link at 892 and 1,064 bytes of
room), each part on an agent of its own; the unit's stride-4 sweep is folded into the
stride-1 sweep of the same graph. The comparison test, which read 1.51 to 1.88 CPU seconds
with a collection at every safe point this time, was split into the answers and the
values. Every test cut, split or taken reads at most 0.61 CPU seconds in the default mode
and 0.96 with a collection at every safe point, alone, three readings each. The status
check removed fails three tests of the file; the undo removed fails 14 of 37, the reserve
removed 13. The section "Termination" of `link.rs` says what a throw leaves of a JSON
module.

What the coordinator read in place of a third pass: the diff of correction 2; `room_part`
and the two sweep helpers (a part before the last asserts that every room of it ends the
link, the last that the least room that links leaves every module `Linked`, and a link in
an earlier part fails the test); the three tests of a JSON module linked before; the
sentence of `link.rs`. No assertion of a cut case is dropped and no stride widened. One
thing differs from the single sweeps: the parts from 360 and from 720 start on a new
agent, so their first room does not find the environment a link at a smaller room made;
inside each part every room after the first does.

Runs on `c5effc45`: the filter `json_modules` 37 passed in the default mode and 37 with a
collection at every safe point; the filters `modules`, `builtins_json_parse`, `misuse` and
`fuzz::host_3_` 125 and 125; the runner crate 84 passed (`run::` 39); `cargo fmt --all --
--check`, `task clippy` and the check of the generated `tests/main.rs` exit 0. On
`96b4b8f5`, whose library code is the head's: `--lib` 299 and 295, host requirements 224
lines with 199 tests, `test-stack-profiles` passed, the part run `passed 87 bound 87 B 79 F
8 R 0`.

Left for the merge: the changelog entries of the story, of the three `parse_json_module`
names, of HOST-64 and of HOST-75; the sentence of the design text on a JSON module after a
`link` that throws; two files conflict with the three units merged before it (the size of
a module record, the constructor of a JSON module's record), resolved and tested by the
coordinator.
