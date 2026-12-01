---
format: aep.planning-md/3
id: story:typed-array-map-and-filter
kind: story
status: active
title: '%TypedArray.prototype%: map and filter'
summary: 174 cases; order 3; builtins/typed_array/map_filter.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/map_filter.rs
- confidence: cited
  path: crates/swell/tests/typed_array_map_filter.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:24Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:24Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

`map` and `filter` of `%TypedArray%.prototype` (ECMA-262 23.2.3.22 and 23.2.3.10): both make a new typed array through TypedArraySpeciesCreate (`SpeciesConstructor` of the receiver, `TypedArrayCreateFromConstructor`, the content-type check that a result of the other content type, a result that is not a typed array and a result shorter than asked are `TypeError`), `map` with the length and a `Set` of each mapped value, `filter` with a list of the kept values (collected first, then a result of the kept length is made and filled).

Measured by the decomposition on `ce8b09cb`: neither exists. The list of this story, `docs/plan/slice-13/story-typed-array-map-and-filter.cases.txt`, holds the 174 cases of `built-ins/TypedArray/prototype/map` and `filter`, with their BigInt directories, the species cases (`speciesctor-*`, `return-new-typedarray-*`, `result-does-not-share-buffer`) and the resize and detach cases, and the files of `built-ins/TypedArrayConstructors/prototype/` that name them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground` and creates typed arrays through its `typed_array_species_create`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/map_filter.rs` (the stub is filled): `MapFilterBuiltin { Map, Filter }`, `Agent::run_map_filter_builtin`, and `install(agent, typed_array_prototype)` defining `filter` and `map` (length 1) in this order. `filter` keeps the passed values in a `ChargedVec<Value>` charged by capacity before it grows, and keeps it rooted while the callback and the species constructor run (the way `Array.prototype.filter` keeps its own, `builtins/array/iteration.rs`, read and not changed); the species result is made once the kept length is known. `map` writes each mapped value with `typed_array_element_set` after the callback returns, so a callback that detaches the result is a `TypeError`-free no-op write as the clause says.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`%TypedArray.prototype%.filter` and `map`), where the walk puts them: between the places of the `install` call before `map_filter::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/map_filter.rs` whole: the stub of `story:typed-array-ground` (its empty `MapFilterBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_map_filter_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `map_over_a_long_typed_array_ends_in_the_step_budget` (the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the construction charges 2^16 steps), and `new Uint8Array(2 ** 22).map((x) => x)` under the same budget ends in `Terminated(StepBudget)`), in `crates/swell/tests/typed_array_map_filter.rs` (new, one line `mod typed_array_map_filter;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/map_filter.rs`, `crates/swell/tests/typed_array_map_filter.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_map_filter::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 174 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-map-and-filter.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 348 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3186 bound 3186 B 3012 F 174 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tamap` (`impl/tamap`: `6dd2e104`, the correction
`f1b24450` and the corrected ground taken in `645a8c56`, on the base `faebee43`), read by
one adversary pass and by the coordinator.

- `map` and `filter` of `%TypedArray%.prototype`, in
  `builtins/typed_array/map_filter.rs`. The realm gains 2 places.
- `filter` keeps the values it takes on the agent's kept stack (`reserve_kept`, then `keep`:
  one slot a value, the room charged by capacity before it grows), not in a
  `ChargedVec<Value>`: a BigInt read from the bytes is held by nothing else, and the kept
  stack is a root.
- Steps: the tests count 2 an element for `map` and 3 for `filter`.
- The story's step test (length 2^22, budget 2^20) is delivered at length 2^18 and budget
  2^14: at 2^22 the one test took 7.3 s with a collection at every safe point.
- The story names one test; the unit has 19 in
  `crates/swell/tests/typed_array_map_filter.rs`. The rule of the gate's collect step keeps
  three of them (655 tests on the unit's branch).
- Three lines are held by no test, and the module's doc comment says why:
  - the reservation of the slot of `filter`'s result: only a search for the one memory
    budget at the capacity of the kept stack shows it, over many agents;
  - the keep of `filter`'s result across the copy: only primitives are converted there, no
    script runs, so no safe point lies between;
  - the keep of `map`'s answer across its conversion: the `valueOf` or getter that runs
    holds the object as its `this`.
  The two keeps stay for the day a safe point moves.
- The marks `expect(dead_code)` of `typed_array_species_create`,
  `typed_array_create_from_constructor`, `typed_array_element_get` and
  `typed_array_element_set` in `create.rs` are removed: the unit calls them.
- The part run of the story reads `passed 3186 bound 3186 B 3012 F 174 R 0`.
