---
format: aep.planning-md/3
id: review-result:namespace-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit namespace after one adversary pass: ready to merge'
relations:
- reviews: story:module-namespace-objects
revision: 1
---
Coordinator's read of the unit `namespace` (`story:module-namespace-objects`, wave big-3,
slice 11, order 5) after one adversary pass and one correction, 2026-11-29. Verdict: ready
to merge into the wave branch.

What the unit is. The module namespace exotic object
(`crates/swell/src/object/module_namespace.rs`: the kind, its sorted [[Exports]], the
internal methods that differ from the ordinary ones), GetModuleNamespace and the
[[Namespace]] field of the module record (`module/namespace.rs`), the namespace import slot
and the NAMESPACE binding of ResolveExport in `module/link.rs`, an arm beside Proxy in each
dispatch of `object/mod.rs`, and the lift of the parser's hold `namespace import`.

The branch `impl/namespace`, base `1c35ca30`, head `1775a65c`, three commits; 17 files,
2,020 lines added and 78 removed; 721 lines added under `crates/swell/src` in the first
commit, `object/module_namespace.rs` 579 lines, `crates/swell/tests/module_namespaces.rs`
1,256:

- `66660d4c`, the unit's work (15 files, 1,404 lines added and 69 removed; the story sized
  it at about 900).
- `81bc18c7`, the expectations of `crates/syntax/tests/modules.rs` and one doc sentence of
  `crates/compiler/tests/compile.rs` after the lift of the hold (2 files).
- `1775a65c`, correction 1 (3 files, 619 lines added and 13 removed).

Before the pass, two rulings on the unit's first report, which was red by two tests of
`crates/syntax/tests/modules.rs` that expected the hold the story lifts: first
`crates/syntax/tests/import_call.rs`, then every test file of `crates/syntax/tests/` whose
test goes red by the lift of the unit's own hold, joined the unit's writes for the
expectations of that hold only, with the doc sentences on that hold in
`crates/syntax/src/lib.rs` and one test doc of the compiler's tests. The same ruling holds
for the two sibling units that lift a hold.

Pass 1 (on `81bc18c7`): green, 12 cases added, none failing, 6 findings, 32 mutants planted
of which 27 failed a test of the unit. Two of the five that passed were gaps of the tests:
the trace of [[Module]] in the namespace's kind site (the unit's test kept its module
through the resolution of its own export) and the trace of [[Namespace]] in the module
record. Three were arms no test can tell from the ordinary method over the namespace's own
[[GetOwnProperty]]: [[GetPrototypeOf]], [[PreventExtensions]] and [[Get]]. The other
findings: the trace of each resolution's module changes nothing; the unit's "CPU seconds
alone" were wall times of one parallel run; rows of the syntax tests now expect the
messages of the sibling holds and conflict at the merges. The adversary also answered the
brief's questions: an index key compared by its decimal digits is the code-unit order of
its string; the one failed run of the part (`verify-dfs.js`) belongs to
`story:dynamic-import` and is outside the bound of 844; a link the memory budget ends keeps
the namespace on its module, which the draft allows.

Rulings of correction 1, which the unit built in `1775a65c`:

- The 12 cases join the unit. 11 stand under their names without the prefix; the twelfth
  is folded into `a_namespace_keeps_its_module_alive`, whose module now exports through
  `export *` only, so that [[Module]] alone reaches it.
- The trace of each resolution's module is removed: ResolveExport finds a resolution's
  module through the requests of [[Module]] only, so the walk of the loaded modules from
  [[Module]] reaches it. The doc of `ModuleNamespace::trace` says so.
- The three arms stay, each with a comment that says what the ordinary method would answer
  there. The story's sentence "each arm is read by a test" is corrected in "As delivered".
- The CPU seconds are read as user and system time of each test alone.

No second pass: the first was green and the correction changed 22 lines of the library, 7
of them comments. In its place the coordinator read that diff whole
(`object/mod.rs`, `object/module_namespace.rs`) and the test file's changes. Found:

- The removed lines are the push of `Item::Module` for `Resolution::Binding` and
  `Resolution::Namespace`; `mark.push(Item::Module(self.0.module))` and the trace of each
  key stand. With a collection at every safe point the unit's filters pass (495 tests), so
  no module a resolution names was freed under a namespace in any test.
- Every name of the adversary's 12 cases but the folded one is a test of the head; the
  only lines removed from the test file are the doc and the source of the folded test.
- The two mutants, by the unit's logs, read by the coordinator: the trace of [[Module]]
  removed fails `a_namespace_keeps_its_module_alive` at line 519 (`left: 1`, `right: 2`) in
  both modes; the trace of [[Namespace]] removed fails `the_module_keeps_its_namespace` at
  line 1022 (`Terminated(EngineFault)`) in both modes and, with a collection at every safe
  point, `namespaces_in_a_cycle_read_before_and_after_their_bodies` too.

On the head (`1775a65c`), by the unit's runs, in the default mode and with a collection at
every safe point: the library tests and the filters `module_namespaces`, `modules`, `proxy`,
`builtins_reflect`, `collect` together 518 and 495 passed (`--lib` 304 and 300,
`module_namespaces::` 21 in both); the syntax, compiler and runner crates 275 passed;
clippy, the formatter and `test-main.sh check` exit 0; `host-surface-check`: `54 change(s)
since 0.12.0, each named`; `host-requirements-check` exit 0; `test-stack-profiles` 7 passed
in release and in stack-debug; the part run `test262-slice 11 81 81 0 0 81 80 1 0` and
`check.sh`: `passed 844 bound 844 B 773 F 71 R 0`. CPU seconds alone, the least of three
rounds: the 27 tests sum to 0.841 in the default mode and 3.243 with a collection at every
safe point; the highest single reading 0.290 and 0.730, under the bounds of 1.5 and 2.
Sizes, held by library tests: `ModuleRecord` 208 bytes (192 on the base; [[Namespace]] is
16), `ObjectKind` 96 and `ObjectRecord` 208 as on the base.

Not done by the pass or by this read:

- The adversary's other 30 mutants were not planted again on `1775a65c`.
- The steps of a read for 1, 100 and 10,000 exports were not measured; a lookup is a
  binary search, and the unit's test of 300 exports with the lookup mutant holds the
  charge.
- `get_prototype_of_is_exotic` answers false for a namespace although its
  [[GetPrototypeOf]] is not the ordinary one; no script can see it, the prototype is null.
- `test-realm-sizes` and the timing of the fuzz parts were not run; the unit adds nothing
  to the realm and no operation to the fuzz.

What the unit leaves for others:

- The test `the_syntax_around_namespaces_still_answers` and rows of
  `crates/syntax/tests/modules.rs` and `import_call.rs` expect the messages of the holds
  `top-level await`, `import.meta` and `dynamic import`. Each sibling's merge into the wave
  branch turns its own rows; the coordinator resolves them there.
- `story:dynamic-import`: `Agent::get_module_namespace(module)` answers the same object
  each time and makes no host call; the keys are the exports in code-unit order, then
  `%Symbol.toStringTag%`.
- `story:json-modules`: `SyntheticState::exported_names` is called by `exported_names` of
  `module/link.rs` now, and its `dead_code` expectation is gone.
- The story's text sizes the change at about 900 lines, counts 10 tests and says each arm
  is read by a test; the section "As delivered" holds what is true.
