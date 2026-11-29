---
format: aep.planning-md/3
id: story:typed-array-callback-methods
kind: story
status: draft
title: '%TypedArray.prototype%: every, some, forEach, reduce, reduceRight'
summary: 255 cases; order 3; builtins/typed_array/callbacks.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/callbacks.rs
- confidence: cited
  path: crates/swell/tests/typed_array_callbacks.rs
revision: 3
---
## Context

The callback methods that walk a typed array and answer one value or none: `every`, `some`, `forEach`, `reduce` and `reduceRight` of `%TypedArray%.prototype` (ECMA-262 23.2.3). Each starts with ValidateTypedArray, reads the length once, checks that the callback is callable (`TypeError`), then visits the indices in order (`reduceRight` downwards) with `Get(O, Pk)`, which answers `undefined` for an index that a shrink of the buffer took away, and calls the callback with the value, the index and the array; `reduce` and `reduceRight` start from the initial value or from the first (last) element, and throw `TypeError` for an empty array without an initial value.

Measured by the decomposition on `ce8b09cb`: none of the five exists. The list of this story, `docs/plan/slice-13/story-typed-array-callback-methods.cases.txt`, holds the 255 cases of `built-ins/TypedArray/prototype/every`, `some`, `forEach`, `reduce` and `reduceRight` (their BigInt directories, the `callbackfn-*` and `detached-buffer` cases, the resize cases), the files of `built-ins/TypedArrayConstructors/prototype/` that name them, and cases of the ground's directories (`internals/`, `ctors/`) that call one of the five.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/callbacks.rs` (the stub is filled): `CallbacksBuiltin { Every, Some, ForEach, Reduce, ReduceRight }`, `Agent::run_callbacks_builtin`, and `install(agent, typed_array_prototype)` defining the five functions (lengths 1, 1, 1, 1, 1) in this order. The element is read with `typed_array_element_get(ta, index)` of `builtins/typed_array/create.rs` (the index is validated again by it after each call to the callback, so a detach or a shrink inside the callback reads `undefined`, never past the buffer). The callback is called with `Agent::call_value` as `Array.prototype.every` does (`builtins/array/iteration.rs`, read and not changed); a callback that does not return ends the walk by the step budget, one step per visited index.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a list the story keeps is charged by its capacity before it grows. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the places of this story (`%TypedArray.prototype%.every`, `some`, `forEach`, `reduce` and `reduceRight`), where the walk puts them, between the places of the `install` call before `callbacks::install` and those of the call after it in the order `story:typed-array-ground` fixes, and the two sizes of the partition test in `crates/swell/tests/builtins_symbol_values.rs` are written again for the unit's own tree; both files are generated, the coordinator regenerates them on the join, and a conflict in them takes either side.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/callbacks.rs` whole: the stub of `story:typed-array-ground` (its empty `CallbacksBuiltin` becomes the enum of this story and loses its `expect(dead_code)`; `run_callbacks_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs` and `realm/` are not edited: the variant, the forwarding arm and the call of `install` are already in place, and the contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`) are in `builtins/typed_array/create.rs`, read and not changed. A function two stories need is not shared: each writes its own copy in its own file, and the close of the slice names any duplicate left.
- Tests: one, `for_each_over_a_long_typed_array_ends_in_the_step_budget` (`new Uint8Array(2 ** 22).forEach(() => {})` under a step budget of 2^20 ends in `Terminated(StepBudget)`), in `crates/swell/tests/typed_array_callbacks.rs` (new, one line `mod typed_array_callbacks;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (every story of order 3 but this one); the files each writes are disjoint, as above. It needs `story:typed-array-ground` (and through it `story:array-buffer` and `story:float16-and-element-codecs`). `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/callbacks.rs`, `crates/swell/tests/typed_array_callbacks.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_callbacks::/)'` counts 1 (none on the base: the file is new). The runner passes every run, in every mode, of the 255 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-typed-array-callback-methods docs/plan/slice-13/story-typed-array-callback-methods.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-typed-array-callback-methods.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), the same check over `docs/plan/slice-13/guard-arrays.cases.txt` prints no `regressed`, and `the_realm_places_file_equals_the_walk` passes. The part is run in pool jobs named `slot --timeout 30m`, split by directory if one job would pass 10 minutes. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).
