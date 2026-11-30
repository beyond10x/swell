---
format: aep.planning-md/3
id: story:typed-array-search-and-join
kind: story
status: active
title: '%TypedArray.prototype%: at, includes, indexOf, lastIndexOf, join, toLocaleString, toString'
summary: 231 cases; order 3; builtins/typed_array/search.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/search.rs
- confidence: cited
  path: crates/swell/tests/typed_array_search.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:25Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:25Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The search and join methods of `%TypedArray%.prototype` (ECMA-262 23.2.3): `at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and `toString`. Each starts with ValidateTypedArray and reads the length; `includes` compares with SameValueZero, `indexOf` and `lastIndexOf` with IsStrictlyEqual, and all three convert `fromIndex` with ToIntegerOrInfinity and then read the length again (the buffer may have been resized by the conversion); `at` converts its index; `join` converts the separator and builds one String; `toLocaleString` calls the `toLocaleString` of each element; `toString` is the same function object as `Array.prototype.toString` (`#sec-%typedarray%.prototype.tostring`).

Measured by the decomposition on `ce8b09cb`: none of the seven exists. The list of this story, `docs/plan/slice-13/story-typed-array-search-and-join.cases.txt`, holds the 231 cases of `built-ins/TypedArray/prototype/at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and `toString` (including their BigInt directories and the `coerced-*-resize` and `detached-buffer` cases), and the files of `built-ins/TypedArrayConstructors/prototype/` that name them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/search.rs` (the stub is filled): `SearchBuiltin { At, Includes, IndexOf, LastIndexOf, Join, ToLocaleString }`, `Agent::run_search_builtin`, and `install(agent, typed_array_prototype)` defining the six functions in this order and `toString` as the value of the own property `toString` of `%Array.prototype%` (`Intrinsic::ArrayPrototype`) read once at the install, so that the two are one function object. The `join` result is built with the String builder the other `join`s use, each piece charged before it is copied (the same charge as `Array.prototype.join`, `join_indexed_properties` in `builtins/array/mod.rs`, read and not changed); a separator and a length that would make a String over `string_length` end as that limit says, not in an overflow.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`%TypedArray.prototype%.at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and `toString`), where the walk puts them: between the places of the `install` call before `search::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/search.rs` whole: the stub of `story:typed-array-ground` (its empty `SearchBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_search_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `index_of_over_a_long_typed_array_ends_in_the_step_budget` (the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the construction charges 2^16 steps, one per 64 bytes), and `new Uint8Array(2 ** 22).indexOf(1)` under the same budget ends in `Terminated(StepBudget)`: the walk charges one step per element), in `crates/swell/tests/typed_array_search.rs` (new, one line `mod typed_array_search;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/search.rs`, `crates/swell/tests/typed_array_search.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_search::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 231 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-search-and-join.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 462 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3243 bound 3243 B 3012 F 231 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tasearch` (`impl/tasearch`: `c9910d20`, the correction
`c6aada28` and the corrected ground taken in `b55a80d4`, on the base `faebee43`), read by
one adversary pass with an addendum and by the coordinator.

- `at`, `includes`, `indexOf`, `lastIndexOf`, `join` and `toLocaleString` of
  `%TypedArray%.prototype`, in `builtins/typed_array/search.rs`, and `toString` as the
  function object of `Array.prototype.toString`. The realm gains 6 places.
- `install` has the form of the ground's stub: `install<H: Host>(agent, making, target)`,
  and defines six functions. `toString` is defined by a second function,
  `install_to_string(agent, array_prototype, target)`, called from `realm/intrinsics.rs`
  right after `create_typed_array_constructors` (7 lines there): the walk of the realm has
  no intrinsics table until it ends. `toString` is therefore the last own property of the
  prototype that this group adds. `SearchBuiltin` has six variants.
- The story says the length is read again after the conversion of `fromIndex`. The pinned
  draft (23.2.3.16, 23.2.3.17, 23.2.3.20) reads it once, at the start: the loop runs to
  that length, an index the buffer lost reads as `undefined`, and `indexOf` and
  `lastIndexOf` skip it. The code follows the draft.
- Each element a walk visits charges one step. `at` charges none.
- On a `BigInt64Array` and a `BigUint64Array` the three searches and `join` make no
  BigInt: a search compares the 64 bits of each element with the 64 bits of the search
  value, worked out once after a range check; `join` writes the decimal text from the 64
  bits. 65,536 elements answer under a memory budget of 4 MiB above the array.
- `toLocaleString` makes each element and calls its method, looked up on the prototype of
  the element's type without a wrapper object. Over 65,536 elements it needs about
  3.8 MiB (`Uint8Array`) and 5.9 MiB (`BigInt64Array`) above the array, what the script
  loop that does the same work needs: the collector's trigger counts bytes charged and
  sees small garbage late.
- The story names one test at 2^22 elements under 2^20 steps. Delivered: 2^20 elements
  under a budget of 2^14 + 2^11 (the story's size ran 21 s with a collection at every
  safe point), for `indexOf`, `lastIndexOf`, `includes`, `join` and `toLocaleString`.
- The unit has 18 tests in `crates/swell/tests/typed_array_search.rs`; the rule of the
  gate's collect step keeps two of them (653 tests on the unit's branch). With a
  collection at every safe point the tables run on samples.
- Five keeps of the walks are held by no test (the typed array, the separator, the
  element, the answer of its method, the String made of the answer): another root holds
  each value today, and the module's doc comment names it. They stay for the day a safe
  point moves.
- `typed_array_element_get` in `create.rs` loses its mark `expect(dead_code)`.
- The part run of the story reads `passed 3243 bound 3243 B 3012 F 231 R 0`.
