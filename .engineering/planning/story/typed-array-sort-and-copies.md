---
format: aep.planning-md/3
id: story:typed-array-sort-and-copies
kind: story
status: active
title: '%TypedArray.prototype%: sort, toReversed, toSorted, with, and the stable sort'
summary: 81 cases; order 3; builtins/typed_array/sort_copies.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/sort_copies.rs
- confidence: cited
  path: crates/swell/tests/typed_array_sort_copies.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:28Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:29Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

`sort`, `toSorted`, `toReversed` and `with` of `%TypedArray%.prototype` (ECMA-262 23.2.3.29, 23.2.3.34, 23.2.3.33 and 23.2.3.37), and the stable sort that the feature `stable-typedarray-sort` names. `sort` and `toSorted` check the comparator (`undefined` or callable, else `TypeError`), collect the elements with SortIndexedProperties (`#sec-sortindexedproperties`, `read-through-holes`), sort them with CompareTypedArrayElements (the comparator's result through ToNumber with NaN as 0; with none, numeric order with -0 before +0 and NaN last) and write them back; the sort is stable. `toReversed` and `with` make a copy of the same type with TypedArrayCreateSameType, and `with` converts the value with ToNumber or ToBigInt and throws `RangeError` for an index outside the array.

Measured by the decomposition on `ce8b09cb`: none of the four exists. The list of this story, `docs/plan/slice-13/story-typed-array-sort-and-copies.cases.txt`, holds the 81 cases of `built-ins/TypedArray/prototype/sort`, `with`, `toSorted` and `toReversed`, with their BigInt, stability (`stability`, `sorted-values-nan`), comparator-detaches and resize cases, and the files of `built-ins/TypedArrayConstructors/prototype/sort`.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/sort_copies.rs` (the stub is filled): `SortCopiesBuiltin { Sort, ToReversed, ToSorted, With }`, `Agent::run_sort_copies_builtin`, and `install(agent, typed_array_prototype)` defining the four (lengths 1, 0, 1, 2) in this order. Decision carried here: the sort is a merge sort that is stable by construction, over a `ChargedVec` of the values and a buffer of as many charged before the sort starts, one step per comparison and per merged element, written in this file (the merge sort of `builtins/array/mutation.rs` is the model and is read and not changed; the sort is a free `fn` of this file, not a method of `Agent`, and no other story writes one). A comparator that detaches or shrinks the buffer is observed: the values are written back only as far as the array still reaches (SortIndexedProperties then the write loop of the clause with `IsValidIntegerIndex`).
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`%TypedArray.prototype%.sort`, `toReversed`, `toSorted` and `with`), where the walk puts them: between the places of the `install` call before `sort_copies::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/sort_copies.rs` whole: the stub of `story:typed-array-ground` (its empty `SortCopiesBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_sort_copies_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `sort_of_a_long_typed_array_ends_in_the_step_budget` (the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the construction charges 2^16 steps), and `new Uint8Array(2 ** 22).sort()` under the same budget ends in `Terminated(StepBudget)`), in `crates/swell/tests/typed_array_sort_copies.rs` (new, one line `mod typed_array_sort_copies;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/sort_copies.rs`, `crates/swell/tests/typed_array_sort_copies.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_sort_copies::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 81 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-sort-and-copies.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 162 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3093 bound 3093 B 3012 F 81 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tasort` (`impl/tasort`: `a9afce6a`, the correction
`87c11230`, the full counts `4f3189e7` and the wave branch taken in `7d866149`, on the base
`faebee43`), read by one adversary pass and by the coordinator.

- `sort`, `toReversed`, `toSorted` and `with` of `%TypedArray%.prototype` (23.2.3.29,
  23.2.3.32, 23.2.3.33, 23.2.3.36), in `builtins/typed_array/sort_copies.rs`. The realm
  gains 4 places.
- `install` has the form of the ground's stub: `install<H: Host>(agent, making, target)`.
- The methods of `Agent` in the file carry the prefix `typed_` (`typed_sort_steps`,
  `typed_to_sorted_steps`, …): `sort_steps` and `to_sorted_steps` are methods of the
  Array's sort already. The merge sort is a free function of the file, as the story says.
- The story says "a `ChargedVec` of the values". The two lists hold 64 bits an element,
  the raw numeric of each element, and no handle: nothing of a list is on the kept stack
  across a comparator.
- A BigInt is made in one place, as an argument of a comparator. The write of a sort, the
  loop of `toReversed` and the loop of `with` move the bytes of the elements. A
  `BigInt64Array` of 65,536 elements under a memory budget of 4 MiB answers on all four
  methods, with a script function as the comparator too.
- The steps of a sort: the elements read (charged in one call before the list is made),
  the comparisons, the elements each pass moves, the elements copied back after an odd
  number of passes, and the elements written. A sorted array of 16 elements: 128 steps.
- A comparator that detaches, shrinks or grows the buffer: the items are written at the
  indices that are valid as the array is then.
- The story names one test; 26 are delivered in
  `crates/swell/tests/typed_array_sort_copies.rs`, one of them for the size of the lists
  (16 bytes an element end a sort of 16,384 BigInts in the memory budget).
- Four keeps and one conversion are held by no test and are named in the module's doc
  comment with what makes their removal equivalent.
- Known limit: a host function as the comparator over 65,536 BigInts under 4 MiB ends in
  `Terminated(MemoryBudget)`; a host call is not a safe point (backlog draft
  `story:a-native-loop-that-makes-a-value-an-element-does-not-outrun-the-collector`).
- At the full counts (`SWELL_FULL_COUNTS=1`) every test of the file is at most 1.55 CPU
  seconds alone in both modes (`4f3189e7`); the sort with a comparator runs 4,096 BigInts
  there, and the reading at 65,536 (17.8 CPU seconds) is in its doc comment.
- The part run of the story reads `passed 3093 bound 3093 B 3012 F 81 R 0`.
