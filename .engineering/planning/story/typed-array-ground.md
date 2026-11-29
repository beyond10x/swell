---
format: aep.planning-md/3
id: story:typed-array-ground
kind: story
status: draft
title: 'Typed arrays: %TypedArray%, the twelve constructors and the integer-indexed exotic object'
summary: '705 cases; order 2; the ground of the ten method stories: stubs, intrinsics, constructor, accessors, iteration, HOST-232.'
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:array-buffer
- depends_on: story:float16-and-element-codecs
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: conformance/host/surface.txt
- confidence: cited
  path: crates/swell/src/builtins/array_buffer/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/iterator.rs
- confidence: cited
  path: crates/swell/src/builtins/typed_array
- confidence: cited
  path: crates/swell/src/object/builtin_function.rs
- confidence: cited
  path: crates/swell/src/object/mod.rs
- confidence: cited
  path: crates/swell/src/object/typed_array.rs
- confidence: cited
  path: crates/swell/src/ops/conversion.rs
- confidence: cited
  path: crates/swell/src/realm/global_object.rs
- confidence: cited
  path: crates/swell/src/realm/intrinsics.rs
- confidence: cited
  path: crates/swell/tests/typed_array_limits.rs
revision: 6
---
## Context

The typed arrays are most of the slice's 3,066 cases, and nearly every one of them runs through the harness `testTypedArray.js`, which builds every constructor, and then makes arrays by `new TA(length)`, `new TA(buffer, offset, length)` (fixed, resizable, grown and shrunk buffers), `new TA(array)`, `new TA(iterable)` and `new TA(typedArray)`, reads and writes them by `ta[i]`, and asks `Object.getOwnPropertyDescriptor`, `Reflect.set`, `in` and `delete` of them. So the ground of the typed arrays is the whole object, not a first slice of it: `%TypedArray%`, the twelve constructors in every form, the integer-indexed exotic object (ECMA-262 10.4.5) with its seven internal methods, the TypedArray View Record with out-of-bounds and length tracking (`#sec-typedarray-with-buffer-witness-records`), the accessors, `values`, `keys`, `entries` and `@@iterator` (a `for-of` and a spread over a typed array run through them), the shared abstract operations the method stories call, and the stubs of the groups those stories fill.

Measured by the decomposition on `ce8b09cb`: no typed array can be made. The list of this story, `docs/plan/slice-13/story-typed-array-ground.cases.txt`, holds the 705 cases whose parts of slice 13 are the ArrayBuffer, the element codecs and the typed array ground: `built-ins/TypedArrayConstructors/internals/` (234), `ctors/` and `ctors-bigint/` (about 180), the per-type directories (`Int8Array/` ... `Float64Array/`, `BYTES_PER_ELEMENT`, `proto`, `prototype`), the accessors of `built-ins/TypedArray/prototype/` (`buffer`, `byteLength`, `byteOffset`, `length`, `@@toStringTag`, `constructor`), `values`, `keys`, `entries`, `@@iterator`, `@@species`, `built-ins/TypedArray/` top-level files, the cases of `built-ins/ArrayBuffer/` that name a typed array and the `harness/testTypedArray*` cases (the 10 cases of `built-ins/ArrayIteratorPrototype/next` about typed arrays are on the list of `story:typed-arrays-in-other-builtins`, and need this story's change to `next`). The 12 method stories and `story:data-view-get-and-set` read this story's output.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- A typed array → its buffer: many to one, a handle in `TypedArray.buffer` kept alive by the object's `trace`; the buffer does not know its views.
- A typed array → its `[[ArrayLength]]` (`Some(n)`, or `None` for length-tracking: `auto`), `[[ByteOffset]]` and `[[ByteLength]]` (`Some(n)` when the constructor was given a byte length or a length, `None` for `auto`); the element type is the record's, its name and size come from `ElementType` (`story:float16-and-element-codecs`).
- Out of bounds is derived, never stored: the witness reads the buffer's current byte length and answers `IsTypedArrayOutOfBounds`; a detached buffer is out of bounds.

## Change

Failing tests first: the two tests below and the part run fail on the base.

- Decisions carried here. (1) Offsets, lengths and byte lengths are `usize` computed with `checked_mul` and `checked_add`; a value that does not fit is the `RangeError` the clause names, never a wrap. (2) A typed array constructor or `new TA(array)` charges memory before it allocates and answers `RangeError` over the budget (HOST-232, the sibling of HOST-11); the copy loops charge one step per element (decision 3). (3) The seven internal methods charge one step; `[[OwnPropertyKeys]]` charges one per index and its key list is charged before it is built, as the Array's is.
- `crates/swell/src/object/typed_array.rs` (new; `mod typed_array;` after `mod string;` in `crates/swell/src/object/mod.rs`): `TypedArray { buffer: ObjectRef, element: ElementType, byte_offset: usize, array_length: Option<usize>, byte_length: Option<usize> }`; the TypedArray View Record as `TypedArrayWitness`; IsTypedArrayOutOfBounds, TypedArrayLength, TypedArrayByteLength, IsValidIntegerIndex, TypedArrayGetElement and TypedArraySetElement (through `read_bytes` and `write_bytes` of `story:array-buffer` and the codecs of `story:float16-and-element-codecs`; a BigInt64 element makes its BigInt with `Agent::new_bigint`), and the seven internal methods of 10.4.5 over `CanonicalNumericIndexString` (`ops/conversion.rs` line 447: its `dead_code` mark is removed).
- `crates/swell/src/object/mod.rs`: `ObjectKind::TypedArray(TypedArray)` and `KindTag::TypedArray`, each immediately after the `ArrayBuffer` variant that `story:array-buffer` added, and in each dispatch function of the file that names every kind (about ten) its arm immediately after the arm of `ArrayBuffer` (`story:data-view-ground` adds its arms immediately before the `ArrayBuffer` arms, so the two stories add at different places), and the arm of `trace` marking `buffer`.
- `crates/swell/src/builtins/typed_array/` (the stub of `story:array-buffer` is filled): `mod.rs` holds `TypedArrayBuiltin { AbstractConstructor, Constructor(ElementType), Buffer, ByteLength, ByteOffset, Length, ToStringTag, Species, Values, Keys, Entries, From(from_of::FromOfBuiltin), Search(search::SearchBuiltin), Callbacks(callbacks::CallbacksBuiltin), Find(find::FindBuiltin), MapFilter(map_filter::MapFilterBuiltin), SliceSubarray(slice_subarray::SliceSubarrayBuiltin), Set(set::SetBuiltin), FillCopyReverse(fill_copy_reverse::FillCopyReverseBuiltin), SortCopies(sort_copies::SortCopiesBuiltin), Base64(base64::Base64Builtin) }`, `run_typed_array_builtin` (each of the last ten variants forwards to the `run_*_builtin` of its file), `install_typed_array_prototype` and the constructors' creation (`create_typed_array_constructors`); `constructor.rs` the abstract `%TypedArray%` (throws `TypeError`) and the twelve constructors with the five argument forms of `#sec-typedarray` (`InitializeTypedArrayFromTypedArray`, `...FromArrayBuffer`, `...FromList`, `...FromArrayLike`, AllocateTypedArray with `GetPrototypeFromConstructor`), `BYTES_PER_ELEMENT` on each constructor and prototype; `accessors.rs` the five accessors; `iteration.rs` `values`, `keys`, `entries` and `@@iterator` (the same function object as `values`) over the Array Iterator; `create.rs` the abstract operations the method stories call, documented in the module comment as their contract: `validate_typed_array(this) -> Completion<TypedArrayWitness>` (ValidateTypedArray with the out-of-bounds TypeError), `typed_array_species_create(exemplar, args)`, `typed_array_create_from_constructor(ctor, args)`, `typed_array_create_same_type(exemplar, length)`, `typed_array_element_get(ta, index)` and `typed_array_element_set(ta, index, value)`.
- The ten stub files, one per story of order 3, each with `pub(crate) enum <Name>Builtin {}` (`#[expect(dead_code, reason = "filled by story:<story>")]`), `run_<name>_builtin` whose body is `match id {}`, and `pub(crate) fn install(agent, target) -> Completion<()>` returning `Ok(())`: `from_of.rs` (installs on `%TypedArray%`), `search.rs`, `callbacks.rs`, `find.rs`, `map_filter.rs`, `slice_subarray.rs`, `set.rs`, `fill_copy_reverse.rs`, `sort_copies.rs` (each on `%TypedArray.prototype%`) and `base64.rs` (on `Uint8Array` and its prototype). `install_typed_array_prototype` calls them in this order after `@@iterator`: `search`, `callbacks`, `find`, `map_filter`, `slice_subarray`, `set`, `fill_copy_reverse`, `sort_copies`; `from_of::install` after the constructors' statics; `base64::install` last. The order is the order of the walk of the realm, so the places of each story of order 3 sit between the places of its neighbours and no two stories add at one line of `realm_places.txt`.
- `crates/swell/src/builtins/array_buffer/`: the arm `let typed = false;` of `is_view` becomes `let typed = matches!(kind, ObjectKind::TypedArray(_));` (the one line of `story:array-buffer`'s file this story edits).
- `crates/swell/src/builtins/iterator.rs` (line 246, the Array Iterator's `next`): for an object that is a typed array it reads the length through `TypedArrayLength` after `IsTypedArrayOutOfBounds` (a detached or out-of-bounds array throws `TypeError`); no other arm changes.
- `crates/swell/src/realm/intrinsics.rs` and `global_object.rs`: `Intrinsic::TypedArray`, `Intrinsic::TypedArrayPrototype`, `Intrinsic::TypedArrayConstructor(ElementType)` and `Intrinsic::TypedArrayConstructorPrototype(ElementType)`, the fields `typed_array`, `typed_array_prototype` and two arrays of twelve, each immediately after the `ArrayBufferPrototype` / `array_buffer_prototype` lines that `story:array-buffer` added, in the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal; `create_typed_array_constructors` called after `create_array_buffer_constructor`; the twelve entries (`("Int8Array", Intrinsic::TypedArrayConstructor(ElementType::Int8))` ...) after the `("ArrayBuffer", ...)` entry of the table of globals.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `realm_places.txt` again (the twelve globals, the accessors and iteration functions) and the two sizes of the partition test in `builtins_symbol_values.rs` are written again for the unit's own tree, with `WALK_PARTS` raised if the slowest part passes the bound the comment above `WALK_PARTS` states (measure each part at each number from 2 to 8, as it says); both files are generated, the coordinator regenerates them on the join, and a conflict in them takes either side.
- Tests, in `crates/swell/tests/typed_array_limits.rs` (new, one line `mod typed_array_limits;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), two, each under 1.5 CPU seconds alone in both collection modes: `host_232_a_typed_array_over_the_budget_throws_a_range_error` and `a_typed_array_built_from_a_long_array_like_ends_in_the_step_budget` (`new Uint8Array({ length: 2 ** 24 })` under a step budget of 2^20).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 2, built at the same time as `story:data-view-ground`. The shared hunks with it are the ones named above (the `ObjectKind` and dispatch arms, the intrinsic lines, the global entries, `is_view`'s two lines, `realm_places.txt`, `tests/main.rs`); each adds at its own place. It needs `story:array-buffer` and `story:float16-and-element-codecs`. Every story of order 3 needs it, and each of them adds only its own file of `builtins/typed_array/`, its test module and the generated lines.

## Requirements

HOST-232 (new, from the slice's range 230 to 259): "`new Uint8Array(n)`, and every typed array constructor given a length, whose byte length is larger than what is left of the memory budget throws a `RangeError` the script can catch, and the agent stays `Alive`"; the line `HOST-232 test swell::typed_array_limits::host_232_a_typed_array_over_the_budget_throws_a_range_error` of `conformance/host/requirements.txt` is this story's, and the text for `docs/design/host-interface.md` goes in `for-coordinator.md` of the unit's scratch directory (the coordinator's file); the grep of the design for HOST-232 is run by the coordinator after the merge. No public name of the host interface changes.

## Acceptance

The two tests pass: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_limits::/)'` counts 2 (none on the base). The runner passes every run, in every mode, of the 705 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-typed-array-ground docs/plan/slice-13/story-typed-array-ground.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-typed-array-ground.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), and the same check over each `guard-*.cases.txt` prints no `regressed`; the part is run in pool jobs of at most 30 minutes (`slot --timeout 30m`), split by directory if one job would pass 10 minutes. `realm_places.txt` equals the walk (`the_realm_places_file_equals_the_walk` passes).

## Out of scope

The methods of `%TypedArray%.prototype` other than the accessors and the iteration functions, `%TypedArray%.from` and `.of`, and the Uint8Array base64 functions (the ten stories of order 3 that own a stub file); DataView (`story:data-view-ground`, `story:data-view-get-and-set`); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).
