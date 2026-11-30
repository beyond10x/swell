---
format: aep.planning-md/3
id: story:typed-array-ground
kind: story
status: active
title: 'Typed arrays: %TypedArray%, the twelve constructors and the integer-indexed exotic object'
summary: '725 cases; order 2; the ground of the ten method stories: stubs, intrinsics, constructor, accessors, iteration, the byte pair, HOST-232.'
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:array-buffer
- depends_on: story:float16-and-element-codecs
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: crates/swell/src/builtins/array_buffer/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/iterator.rs
- confidence: cited
  path: crates/swell/src/builtins/typed_array
- confidence: cited
  path: crates/swell/src/object/array.rs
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
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:23Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:24Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
---
## Context

The typed arrays are most of the slice's 3,066 cases, and nearly every one of them runs through the harness `testTypedArray.js`, which builds every constructor, and then makes arrays by `new TA(length)`, `new TA(buffer, offset, length)` (fixed, resizable, grown and shrunk buffers), `new TA(array)`, `new TA(iterable)` and `new TA(typedArray)`, reads and writes them by `ta[i]`, and asks `Object.getOwnPropertyDescriptor`, `Reflect.set`, `in` and `delete` of them. So the ground of the typed arrays is the whole object, not a first slice of it: `%TypedArray%`, the twelve constructors in every form, the integer-indexed exotic object (ECMA-262 10.4.5) with its seven internal methods, the TypedArray View Record with out-of-bounds and length tracking (`#sec-typedarray-with-buffer-witness-records`), the accessors, `values`, `keys`, `entries` and `@@iterator` (a `for-of` and a spread over a typed array run through them), the shared abstract operations the method stories call, and the stubs of the groups those stories fill.

Measured by the decomposition on `ce8b09cb`: no typed array can be made. The list of this story, `docs/plan/slice-13/story-typed-array-ground.cases.txt`, holds the 725 cases (1,428 runs, all failing on the base) whose parts of slice 13 are the ArrayBuffer, the element codecs and the typed array ground: `built-ins/TypedArrayConstructors/internals/` (226), `ctors/` (91) and `ctors-bigint/` (88), the per-type directories (`Int8Array/` ... `Float64Array/`: `BYTES_PER_ELEMENT`, `proto`, `prototype`, about 11 each), `built-ins/TypedArrayConstructors/prototype/` (18), `built-ins/TypedArray/prototype/` (136: the accessors `buffer`, `byteLength`, `byteOffset`, `length`, `@@toStringTag`, `constructor`, `values`, `keys`, `entries`, `@@iterator`), `built-ins/TypedArray/Symbol.species` (4) and the top-level files of `built-ins/TypedArray/`, 28 cases of `built-ins/ArrayBuffer/` that name a typed array, and the `harness/testTypedArray*` cases. A case that calls a method of a method story is not on this list (a `.name(` call whose receiver is a plain array of the file or of a harness list names no method of a typed array; the scan of `docs/plan/slice-13/scan.awk` skips those receivers). The 10 cases of `built-ins/ArrayIteratorPrototype/next` about typed arrays are on the list of `story:typed-arrays-in-other-builtins` and need this story's change to `next`. The ten method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins` read this story's output.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- A typed array -> its buffer: many to one, a handle in `TypedArray.buffer` kept alive by the object's `trace`; the buffer does not know its views.
- A typed array -> its `[[ArrayLength]]` (`Some(n)`, or `None` for length-tracking: `auto`), `[[ByteOffset]]` and `[[ByteLength]]` (`Some(n)` when the constructor was given a byte length or a length, `None` for `auto`); the element type is the record's, its name and size come from `ElementType` (`story:float16-and-element-codecs`).
- Out of bounds is derived, never stored: the witness reads the buffer's current byte length and answers `IsTypedArrayOutOfBounds`; a detached buffer is out of bounds.

## Change

Failing tests first: the six tests below and the part run fail on the base.

- Decisions carried here. (1) Offsets, lengths and byte lengths are `usize` computed with `checked_mul` and `checked_add`; a value that does not fit is the `RangeError` the clause names, never a wrap. (2) A typed array constructor given a length, `new TA(array)` and `new TA(typedArray)` allocate their buffer through `allocate_array_buffer` of `story:array-buffer`, which calls its fallible `try_new_charged_vec`; a refusal of the budget or of the allocator is a `RangeError` and the agent stays `Alive` (HOST-232, the sibling of HOST-11 and HOST-231), never a `Terminated(MemoryBudget)`. (3) Steps: the construction of the buffer charges one step per 64 bytes (the unit of `story:array-buffer`), the copy loops of `new TA(array)`, `new TA(iterable)` and `new TA(typedArray)` one step per element, each of the seven internal methods one step, and `[[OwnPropertyKeys]]` one per index with its key list charged before it is built, as the Array's is. The element helpers charge nothing: they are called inside loops that charge.
- `crates/swell/src/object/typed_array.rs` (new; `pub(crate) mod typed_array;` after `pub(crate) mod string;` and before `pub(crate) mod weak_collection;`, and `use typed_array::TypedArray;` after `use string::StringObject;`, in `crates/swell/src/object/mod.rs`): `pub(crate) struct TypedArray { pub(crate) buffer: ObjectRef, pub(crate) element: ElementType, pub(crate) byte_offset: usize, pub(crate) array_length: Option<usize>, pub(crate) byte_length: Option<usize> }`, stored boxed (`ObjectKind::TypedArray(alloc::boxed::Box<TypedArray>)`, as `ArrayBuffer`, `Collection` and `WeakCollection` are); the unit reports `size_of::<ObjectKind>()` on its base and after. The TypedArray View Record as `pub(crate) struct TypedArrayWitness`; IsTypedArrayOutOfBounds, TypedArrayLength, TypedArrayByteLength, IsValidIntegerIndex, TypedArrayGetElement and TypedArraySetElement, all `pub(crate)` as the rest of `object/` is (through `read_bytes` and `write_bytes` of `story:array-buffer` and the codecs of `story:float16-and-element-codecs`; a BigInt64 or BigUint64 element makes its BigInt with `Agent::new_bigint`, which is charged), and the seven internal methods of 10.4.5 over `CanonicalNumericIndexString` (`crates/swell/src/ops/conversion.rs`, the function of that name: its `dead_code` mark is removed; `story:array-buffer` edits the same file at `to_index`, after `to_length`, a different hunk).
- The one pair for the buffer bytes, in `crates/swell/src/builtins/typed_array/create.rs`: `get_value_from_buffer(buffer, byte_index, element_type, little_endian) -> Completion<Value>` (GetValueFromBuffer: it reads `size()` bytes with `read_bytes`, decodes them with `decode_number` or `decode_bigint_bits`, and makes the BigInt of a BigInt element with `Agent::new_bigint`) and `set_value_in_buffer(buffer, byte_index, element_type, value, little_endian) -> Completion<()>` (SetValueInBuffer: the value is already a Number or a BigInt of the type's kind; it encodes with `encode_number` or `encode_bigint` and writes with `write_bytes`). The typed array's element get and set call them with the platform byte order, `story:data-view-get-and-set` calls them with the order its argument names, and `Atomics` of slice 14 calls them too, so no other story writes a byte decoding. Both charge nothing.
- `crates/swell/src/object/mod.rs` (a shared file; a unit adds after the entry named, and a clash at a merge keeps both sides): `ObjectKind::TypedArray(alloc::boxed::Box<TypedArray>)` and `KindTag::TypedArray`, each immediately after the `ArrayBuffer` variant that `story:array-buffer` added, and in each dispatch function of the file that names every kind (about ten) its arm immediately after the arm of `ArrayBuffer`; `story:data-view-ground` adds its variant and arms immediately before the `ArrayBuffer` ones, so the three stories add at different places. The arm of `trace` marks `buffer`. `crates/swell/src/object/array.rs`, the exhaustive `holds_indices_in_its_list`: its own arm `ObjectKind::TypedArray(_) => false` (the elements are in the buffer, and the exotic internal methods answer the indices), with a comment line citing 10.4.5, placed after the arm `ObjectKind::ModuleNamespace(_) => false` that opens the list of exotic arms (the arm of the list that falls through to ordinary is not touched).
- `crates/swell/src/builtins/typed_array/` (the stub of `story:array-buffer` is filled): `mod.rs` holds `TypedArrayBuiltin { AbstractConstructor, Constructor(ElementType), Buffer, ByteLength, ByteOffset, Length, ToStringTag, Species, Values, Keys, Entries, From(from_of::FromOfBuiltin), Search(search::SearchBuiltin), Callbacks(callbacks::CallbacksBuiltin), Find(find::FindBuiltin), MapFilter(map_filter::MapFilterBuiltin), SliceSubarray(slice_subarray::SliceSubarrayBuiltin), Set(set::SetBuiltin), FillCopyReverse(fill_copy_reverse::FillCopyReverseBuiltin), SortCopies(sort_copies::SortCopiesBuiltin), Base64(base64::Base64Builtin) }`, `run_typed_array_builtin` (each of the last ten variants forwards to the `run_*_builtin` of its file), `install_typed_array_prototype` and the constructors' creation (`create_typed_array_constructors`), and the ten module lines (below); `constructor.rs` the abstract `%TypedArray%` (throws `TypeError`) and the twelve constructors with the five argument forms of `#sec-typedarray` (`InitializeTypedArrayFromTypedArray`, `...FromArrayBuffer`, `...FromList`, `...FromArrayLike`, AllocateTypedArray with `GetPrototypeFromConstructor`), `BYTES_PER_ELEMENT` on each constructor and prototype; `accessors.rs` the five accessors; `iteration.rs` `values`, `keys`, `entries` and `@@iterator` (the same function object as `values`) over the Array Iterator; `create.rs` the abstract operations the method stories call, documented in the module comment as their contract: `validate_typed_array(this) -> Completion<TypedArrayWitness>` (ValidateTypedArray with the out-of-bounds TypeError), `typed_array_species_create(exemplar, args)`, `typed_array_create_from_constructor(ctor, args)`, `typed_array_create_same_type(exemplar, length)`, `typed_array_element_get(ta, index)`, `typed_array_element_set(ta, index, value)`, the pair above, and the relative-index clamp `relative_index(value, length, default) -> Completion<usize>` (the `RelativeStart`/`RelativeEnd` steps of `slice`, `subarray`, `fill`, `copyWithin` and `set`, so that no method story writes the clamp).
- The ten stub files and their `mod` lines. The ten `mod` lines are in `builtins/typed_array/mod.rs`, written by this story only, in alphabetical order: `mod base64;`, `mod callbacks;`, `mod find;`, `mod fill_copy_reverse;`, `mod from_of;`, `mod map_filter;`, `mod search;`, `mod set;`, `mod slice_subarray;`, `mod sort_copies;` (each `pub(crate)`, as the directory's other `mod` lines are written). Each file has `pub(crate) enum <Name>Builtin {}`, `run_<name>_builtin` whose body is `match id {}`, and `pub(crate) fn install(agent, target) -> Completion<()>` returning `Ok(())`: `from_of.rs` (installs on `%TypedArray%`), `search.rs`, `callbacks.rs`, `find.rs`, `map_filter.rs`, `slice_subarray.rs`, `set.rs`, `fill_copy_reverse.rs`, `sort_copies.rs` (each on `%TypedArray.prototype%`) and `base64.rs` (on `Uint8Array` and its prototype). `install_typed_array_prototype` calls them in this order after `@@iterator`: `search`, `callbacks`, `find`, `map_filter`, `slice_subarray`, `set`, `fill_copy_reverse`, `sort_copies`; `from_of::install` after the constructors' statics; `base64::install` last. The order is the order of the walk of the realm, so the places of each story of order 3 sit between the places of its neighbours and no two stories add at one line of `realm_places.txt`.
- The lints. The empty enums are unused until the story of order 3 fills them. Each carries `#[expect(dead_code, reason = "filled by story:<story>")]` on the item that `slot task clippy` reports as dead (this story places every `expect` where the lint fires and checks that `slot task clippy` exits 0 with no unfulfilled `expect`), and the story that fills the enum removes it in its own file. No story of order 3 edits `builtins/typed_array/mod.rs`: the `mod` lines, the variants, the forwarding arms and the calls of `install` are all here, so a clippy mark never sits in a shared file.
- `crates/swell/src/builtins/array_buffer/` (the file of `ArrayBuffer.isView`): `let typed = false;` becomes `let typed = matches!(kind, ObjectKind::TypedArray(_));` (the one line of `story:array-buffer`'s file this story edits; `story:data-view-ground` edits the line `let data = false;`, so the two edit different lines).
- `crates/swell/src/builtins/iterator.rs` (the Array Iterator's `next`, a change of that one function, found by its name: slice 15 moves the file to `builtins/iterator/mod.rs` with `git mv` and git follows the rename): for an object that is a typed array it reads the length through `TypedArrayLength` after `IsTypedArrayOutOfBounds` (a detached or out-of-bounds array throws `TypeError`); no other arm changes.
- `crates/swell/src/realm/intrinsics.rs` and `global_object.rs` (shared files; each entry after the last entry of its group on the unit's base, which holds the lines of `story:array-buffer` and of `story:data-view-ground` if merged first): `Intrinsic::TypedArray`, `Intrinsic::TypedArrayPrototype`, `Intrinsic::TypedArrayConstructor(ElementType)` and `Intrinsic::TypedArrayConstructorPrototype(ElementType)`, the fields `typed_array`, `typed_array_prototype` and two arrays of twelve, each immediately after the `ArrayBufferPrototype` / `array_buffer_prototype` lines that `story:array-buffer` added, in the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal; `create_typed_array_constructors` called after `create_array_buffer_constructor`; the twelve entries (`("Int8Array", Intrinsic::TypedArrayConstructor(ElementType::Int8))` ...) after the `("ArrayBuffer", ...)` entry of the table of globals. `BuiltinId` and the parts of `run_builtin` are not touched: `story:array-buffer` added the `TypedArray` variant and its arm.
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree (the twelve globals, the accessors and the iteration functions), and raises `WALK_PARTS` (the invocation of `walk_parts!` in `builtins_symbol_values.rs`, one `#[test]` line pair after the last pair per added part) if the slowest part passes the bound the comment above `WALK_PARTS` states, measuring each part at each number from 2 to `MOST_PARTS` (8) as it says; past 8 parts it reports and the coordinator files a story.
- Tests: two in `crates/swell/tests/typed_array_limits.rs` (new, one line `mod typed_array_limits;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`): `host_232_a_typed_array_over_the_budget_throws_a_range_error` (`new Uint8Array(2 ** 50)` and `new Uint8Array(2 ** 31)` with a memory budget that refuses it: a `RangeError`, the agent `Alive`) and `a_typed_array_built_from_a_long_array_like_ends_in_the_step_budget` (under a step budget of 2^20 the script `new Uint8Array(2 ** 24)` is `Normal`, the construction having charged 2^18 steps, and `new Uint8Array({ length: 2 ** 24 })` is `Terminated(StepBudget)`: the copy loop charges one step per element). Four in `crates/swell/src/builtins/typed_array/create.rs` (a `#[cfg(test)] mod tests`, in the form of the in-source tests of `builtins/string/transform.rs`, because no script of this story reaches the species operations: the methods that call them belong to the stories of order 3): `species_create_with_a_short_result_throws_a_type_error`, `species_create_with_a_result_of_the_wrong_content_type_throws_a_type_error`, `species_create_may_answer_the_exemplar_itself` and `relative_index_and_create_same_type_follow_the_clauses` (negative, past-the-end and `undefined` arguments of the clamp; `typed_array_create_same_type` makes an array of the exemplar's element type and the asked length). Each test is under 1.5 CPU seconds alone in both collection modes; everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 2, built at the same time as `story:data-view-ground`. The shared hunks with it are the ones named above (the `ObjectKind` and dispatch arms, the intrinsic lines, the global entries, the two lines of `is_view`, `holds_indices_in_its_list`, `realm_places.txt`, `tests/main.rs`); each adds at its own place. It needs `story:array-buffer` and `story:float16-and-element-codecs`. Every story of order 3 needs it, and each of them adds only its own file of `builtins/typed_array/`, its test module and the generated lines. A defect in this story's files that a story of order 3 finds is reported to the coordinator with a failing script and fixed once on the wave branch by a unit of its own.

## Requirements

HOST-232 (new, from the slice's range 230 to 259): "`new Uint8Array(n)`, and every typed array constructor given a length, whose byte length is larger than what is left of the memory budget throws a `RangeError` the script can catch, and the agent stays `Alive`"; the line `HOST-232 test swell::typed_array_limits::host_232_a_typed_array_over_the_budget_throws_a_range_error`, appended at the end of `conformance/host/requirements.txt` after the lines of `story:array-buffer`, is this story's, and the text for `docs/design/host-interface.md` goes in `for-coordinator.md` of the unit's scratch directory (the coordinator's file); the grep of the design for HOST-232 is run by the coordinator after the merge. No public name of the host interface changes.

Writes: `crates/swell/src/object/typed_array.rs` (new), `crates/swell/src/object/mod.rs`, `crates/swell/src/object/array.rs`, `crates/swell/src/ops/conversion.rs`, `crates/swell/src/builtins/typed_array/` (`mod.rs`, `constructor.rs`, `accessors.rs`, `iteration.rs`, `create.rs` and the ten stub files), the `is_view` file of `crates/swell/src/builtins/array_buffer/`, `crates/swell/src/builtins/iterator.rs`, `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `conformance/host/requirements.txt`, `crates/swell/tests/typed_array_limits.rs` (new), and the generated `crates/swell/tests/main.rs`, `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs`.

## Acceptance

The tests pass: `cargo nextest run --locked -p swell --test main -E 'test(/^typed_array_limits::/)'` counts 2 and `cargo nextest run --locked -p swell --lib -E 'test(/typed_array::create::tests::/)'` counts 4 (none on the base), and the first with `--features collect-every-safe-point`; `slot task clippy` exits 0 (no unfulfilled `expect`); `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 725 cases of the list, with the four guard lists as the part's other cases (8,268 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-array-ground.cases.txt docs/plan/slice-13/guard-objects.cases.txt docs/plan/slice-13/guard-arrays.cases.txt docs/plan/slice-13/guard-numbers.cases.txt docs/plan/slice-13/guard-realm.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 1428 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 8993 bound 8993 B 8268 F 725 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The grep of `docs/design/host-interface.md` for HOST-232, `task host-requirements-check` and `task host-surface-check` are run by the coordinator after the merge.

## Out of scope

The methods of `%TypedArray%.prototype` other than the accessors and the iteration functions, `%TypedArray%.from` and `.of`, and the Uint8Array base64 functions (the ten stories of order 3 that own a stub file); DataView (`story:data-view-ground`, `story:data-view-get-and-set`); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `typedground` (`impl/typedground`: `03990720`, the
correction `d8ee2ff1` and the wave branch taken, head `06be606a`), read by one adversary
pass and by the coordinator.

- The `%TypedArray%` intrinsic, the twelve constructors with their prototypes, the
  integer-indexed internal methods, the witness of a buffer's state and the helpers of
  `builtins/typed_array/create.rs`. The realm gains 22 places.
- `install` of the nine stub files is `install<H: Host>(agent, making, target)` (the story
  says `install(agent, typed_array_prototype)`); `from_of::install` takes the
  `%TypedArray%` object, `base64::install` takes
  `(agent, making, uint8_constructor, uint8_prototype)`.
- The stub of `set.rs` forwards to `run_typed_array_set_builtin`: `Agent::run_set_builtin`
  is the Set collection's. The enum stays `set::SetBuiltin`.
- The ten stub enums are kept live by `impl From<XBuiltin> for TypedArrayBuiltin` (macro
  `group_id!`), so no stub carries `expect(dead_code)`.
- `typed_array_element_get` and `typed_array_element_set` take the index as `usize`;
  `typed_array_create_from_constructor` returns `ObjectRef`;
  `typed_array_species_create(exemplar, args) -> Completion<ObjectRef>`. Helpers nothing
  calls yet carry `cfg_attr(not(test), expect(dead_code, …))`; each method story removes
  the mark of what it calls first.
- `typed_array_set_element` makes no BigInt record for a Boolean or a String written
  into a BigInt array (`to_bigint_value`, `set_bigint_value_in_buffer`): a loop of a
  builtin reaches no safe point, and 65,536 such elements answer under 4 MiB of room.
- HOST-232: a typed array constructor given a length whose byte length is over what is
  left of the memory budget throws a `RangeError` and the agent stays alive; a byte
  length that fits while a record of the engine does not ends the run in
  `Terminated(MemoryBudget)`. The test holds both sides with no constant of the engine.
- A limit: an index key is 32 bits wide, and no limit keeps a typed array's length under
  2^32. The own keys of a typed array of 2^32 elements or more end the run in
  `Terminated(EngineFault)` before anything is charged.
- The step-budget test of `typed_array_limits.rs` uses 2^22 bytes and a step budget of
  2^18 (the story says 2^24 and 2^20): the story's sizes took 2.7 s in the default mode.
- Test files beyond the story's list: `typed_array_values.rs`, `typed_array_scripts.rs`,
  `typed_array_budgets.rs`, `typed_array_memory_budgets.rs` and the library module
  `create_clauses.rs` (the pass's cases among them). The rule of the gate's collect step
  keeps 668 tests on the unit's head.
- Edits outside the story's writes: `object/ordinary.rs` (a typed array's key walk goes
  to its own [[Get]] and [[Set]], 10.4.5.4 and 10.4.5.5), `object/builtin_function.rs`,
  `builtins/array_buffer/mod.rs` (the `typed` flag of the species check),
  `builtins/iterator.rs` (Array Iterator `next` reads TypedArrayLength),
  `ops/conversion.rs`, `ops/testing.rs` (`string_to_bigint` is `pub(crate)`), and three
  tests older than the unit that read the realm's room (`super_property.rs`,
  `regexp_objects.rs`, `builtins_bigint.rs`): each declares its globals or collects
  before its base reading.
- The part run of the story reads `passed 8991 bound 8991 B 8268 F 725 R 2`; the two
  cases left read `subarray`, which `story:typed-array-slice-and-subarray` provides.
