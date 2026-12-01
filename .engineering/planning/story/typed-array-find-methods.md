---
format: aep.planning-md/3
id: story:typed-array-find-methods
kind: story
status: active
title: '%TypedArray.prototype%: find, findIndex, findLast, findLastIndex'
summary: 156 cases; order 3; builtins/typed_array/find.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/find.rs
- confidence: cited
  path: crates/swell/tests/typed_array_find.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:22Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:22Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

`find`, `findIndex`, `findLast` and `findLastIndex` of `%TypedArray%.prototype` (ECMA-262 23.2.3, through FindViaPredicate, `#sec-findviapredicate`): ValidateTypedArray, the predicate checked callable, an ascending or descending walk with `Get(O, Pk)` (so a shrunk buffer reads `undefined`), the predicate called with the value, the index and the array, and the result the value or the index (`undefined` or -1 when none).

Measured by the decomposition on `ce8b09cb`: none of the four exists. The list of this story, `docs/plan/slice-13/story-typed-array-find-methods.cases.txt`, holds the 156 cases of `built-ins/TypedArray/prototype/find`, `findIndex`, `findLast` and `findLastIndex` (with their BigInt directories and the resize and detach cases) and the files of `built-ins/TypedArrayConstructors/prototype/` that name them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/find.rs` (the stub is filled): `FindBuiltin { Find, FindIndex, FindLast, FindLastIndex }`, `Agent::run_find_builtin`, the free function `fn find_via_predicate<H: Host>(agent: &mut Agent<H>, object: ObjectRef, length: u64, predicate: Value, this_arg: Value, ascending: bool) -> Completion<(f64, Value)>` of the file (a helper outside the contract is a free `fn` in the story's own file, never a method of `Agent`), and `install(agent, typed_array_prototype)` defining the four functions (length 1) in this order. The element is read with `typed_array_element_get`; the predicate is called with `Agent::call_value` and its result with ToBoolean; one step per visited index. The array methods `Array.prototype.find*` (`builtins/array/iteration.rs`) are read and not changed.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`%TypedArray.prototype%.find`, `findIndex`, `findLast` and `findLastIndex`), where the walk puts them: between the places of the `install` call before `find::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/find.rs` whole: the stub of `story:typed-array-ground` (its empty `FindBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_find_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `find_over_a_long_typed_array_ends_in_the_step_budget` (the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the construction charges 2^16 steps), and `new Uint8Array(2 ** 22).find(() => false)` under the same budget ends in `Terminated(StepBudget)`), in `crates/swell/tests/typed_array_find.rs` (new, one line `mod typed_array_find;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/find.rs`, `crates/swell/tests/typed_array_find.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_find::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 156 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-find-methods.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 296 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3168 bound 3168 B 3012 F 156 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tafind` (`impl/tafind`: `1a7b6877`, the correction
`2bdc334c` and the corrected ground taken in `6664b3fa`, on the base `faebee43`), read by
one adversary pass and by the coordinator.

- `find`, `findIndex`, `findLast` and `findLastIndex` of `%TypedArray%.prototype`, in
  `builtins/typed_array/find.rs`. The realm gains 4 places.
- The clause the four share, FindViaPredicate, is 23.1.3.12.1 in the pinned draft (the
  story's brief named another number).
- `install` has the form of the ground's stub: `install<H: Host>(agent, making, target)`.
- The `TypeError` of a predicate that is not callable names no method: the four share the
  clause.
- The walk charges one step an index. Each element is kept for its predicate call and
  released after it, so a walk holds one element at a time (a `BigInt64Array` of 2^16
  elements under a memory budget of 5 MiB answers).
- The story names one test at 2^22 elements under 2^20 steps. Delivered a mode: 2^19
  under 2^17 in the default mode (the story's size took 1.2 CPU seconds for one method),
  2^13 under 2^9 with a collection at every safe point; all four methods run.
- The unit has 14 tests in `crates/swell/tests/typed_array_find.rs`; the rule of the gate's
  collect step keeps four of them (655 tests on the unit's branch).
- Two keeps are held by no test (of the element across its predicate call, of the typed
  array across the walk): the activation of the builtin holds `this` and the arguments,
  and nothing allocates between the predicate's return and the release. The module's doc
  comment says so. They stay for the day a safe point moves.
- `typed_array_element_get` in `create.rs` loses its mark `expect(dead_code)`.
- The part run of the story reads `passed 3168 bound 3168 B 3012 F 156 R 0`.
