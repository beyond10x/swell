---
format: aep.planning-md/3
id: story:typed-array-from-and-of
kind: story
status: active
title: '%TypedArray%.from and .of'
summary: 111 cases; order 3; builtins/typed_array/from_of.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/from_of.rs
- confidence: cited
  path: crates/swell/tests/typed_array_from_of.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:23Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:23Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

`%TypedArray%.from ( source [ , mapfn [ , thisArg ] ] )` and `%TypedArray%.of ( ...items )` (ECMA-262 23.2.2.1 and 23.2.2.2), the statics every concrete constructor inherits: IsConstructor of `this`, GetMethod of `@@iterator` and IteratorToList (or the array-like path through LengthOfArrayLike), the call of `mapfn`, TypedArrayCreateFromConstructor of `this` with the length (a custom constructor, a result that is not a typed array, a result smaller than the length: `TypeError`), and `Set(target, key, value, true)` for each element so the target's own `[[Set]]` and its conversions run.

Measured by the decomposition on `ce8b09cb`: `from` and `of` do not exist on `%TypedArray%`. The list of this story, `docs/plan/slice-13/story-typed-array-from-and-of.cases.txt`, holds the 111 cases of `built-ins/TypedArrayConstructors/from/`  and `of/`, and of `built-ins/TypedArray/from/` and `of/` (including `from-array-mapper-detaches-result`, `mapper-makes-result-out-of-bounds`, `resized-with-out-of-bounds-and-in-bounds-indices`) and the BigInt directories under them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/from_of.rs` (the stub is filled): `FromOfBuiltin { From, Of }`, `Agent::run_from_of_builtin`, and `install(agent, typed_array_constructor)` defining `from` (length 1) and `of` (length 0) on `%TypedArray%` in this order (the ground story calls `install` after the constructors' statics). `from` over an iterable keeps the collected values in a list charged by its capacity before it grows and rooted the way `Array.from` roots its own (`builtins/array/from.rs`), because the iterator can run user code that collects; the `mapfn` and the `Set` calls are made in index order, each after the typed array's length is read again.
- `from` with an iterator that throws closes it (IteratorClose) as the clause says, through `close_iterator_after` (`builtins/array/from.rs`, `pub(crate)`, read and not changed).
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`%TypedArray%.from` and `%TypedArray%.of`), where the walk puts them: between the places of the `install` call before `from_of::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/from_of.rs` whole: the stub of `story:typed-array-ground` (its empty `FromOfBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_from_of_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `from_over_a_long_array_like_ends_in_the_step_budget` (the script `({ length: 2 ** 22 })` alone is `Normal` under a step budget of 2^20 (it charges a handful of steps), and `Int8Array.from({ length: 2 ** 22 })` under the same budget ends in `Terminated(StepBudget)`: the walk charges one step per element), in `crates/swell/tests/typed_array_from_of.rs` (new, one line `mod typed_array_from_of;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/from_of.rs`, `crates/swell/tests/typed_array_from_of.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_from_of::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 111 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-from-and-of.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 218 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3123 bound 3123 B 3012 F 111 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tafrom` (`impl/tafrom`: `b643650b`, the correction
`52cf8854` with `7e07be5e`, and the wave branch taken in `413affe5`, on the base
`faebee43`), read by one adversary pass and by the coordinator.

- `from` and `of` of `%TypedArray%` (23.2.2.1, 23.2.2.2), in
  `builtins/typed_array/from_of.rs`. The realm gains 2 places.
- `install` has the form of the ground's stub: `install<H: Host>(agent, making, target)`.
- Each element is written with TypedArraySetElement (`typed_array_element_set`), as the
  pinned draft has it; the story's context says `Set(target, key, value, true)`.
- The story's step test runs `Int8Array.from({ length: 2 ** 22 })` under a step budget of
  2^18 (the story says 2^20, which took 1.9 s in the default mode).
- The list of `from` over an iterable lies on the kept stack, in room charged by
  `reserve_kept`, with a margin of 64 slots above its last value. A call of `next` that
  keeps more than the margin grows the stack by a push, which charges nothing; the loop
  charges that growth after each call (`Agent::charge_kept_capacity`, private to the
  file). No answer changes with the value of the margin.
- The story names one test; 27 are delivered in
  `crates/swell/tests/typed_array_from_of.rs` and three library tests in the module. The
  test of the catch-up's call runs in the default mode only and reads a counter of the
  test build: no memory budget tells the call apart.
- Two keeps are held by no test (of the iterator method, of the mapped value): the
  activation roots the same values. The module's doc comment says so.
- `create.rs`: the marks `expect(dead_code)` of `typed_array_create_from_constructor` and
  `typed_array_element_set` are removed.
- The unit is the last of the slice to merge: it wrote the places file (519 places), the
  sizes of the two parts of the realm walk (267 and 252), the count of the collect rule
  (716) and the digest of the gate's planted scripts. The parts of the walk read at most
  0.134 CPU seconds alone at the full count with a collection at every safe point (the
  bound is 2.0), so the walk stays at two parts.
- The part run of the story reads `passed 3123 bound 3123 B 3012 F 111 R 0`.
