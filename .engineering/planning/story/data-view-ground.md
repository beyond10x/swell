---
format: aep.planning-md/3
id: story:data-view-ground
kind: story
status: active
title: 'DataView: the constructor, buffer, byteLength and byteOffset'
summary: 71 cases; order 2; ObjectKind::DataView, the view record and the stub of the get and set methods.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:array-buffer
scope:
- confidence: cited
  path: crates/swell/src/builtins/array_buffer/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/data_view
- confidence: cited
  path: crates/swell/src/object/array.rs
- confidence: cited
  path: crates/swell/src/object/data_view.rs
- confidence: cited
  path: crates/swell/src/object/mod.rs
- confidence: cited
  path: crates/swell/src/realm/global_object.rs
- confidence: cited
  path: crates/swell/src/realm/intrinsics.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:19Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:19Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

`DataView` (ECMA-262 25.3) is a record over an ArrayBuffer with no exotic internal methods. This story makes the object: the record, `%DataView%` and `%DataView.prototype%` with `constructor`, the accessors `buffer`, `byteLength` and `byteOffset` (with the out-of-bounds and length-tracking rules of `GetViewByteLength` and `IsViewOutOfBounds`, `#sec-getviewbytelength`), and `@@toStringTag`. It stubs the get and set methods for `story:data-view-get-and-set`. It is also the story that gives a DataView to the cases of the ten method stories that call a typed array method on one (`this-is-not-typedarray-instance`), which is why they depend on it.

Measured by the decomposition on `ce8b09cb`: no `DataView`. The list of this story, `docs/plan/slice-13/story-data-view-ground.cases.txt`, holds the 71 cases (142 runs, all failing on the base) whose parts are the ArrayBuffer, the codecs and the DataView ground: the constructor files of `built-ins/DataView/` (the argument checks, `ToIndex` of offset and length, `custom-proto-access-*` that detach or resize the buffer while the prototype is read, `proto-from-ctor-realm`), `prototype/buffer`, `byteLength`, `byteOffset`, `Symbol.toStringTag` and `constructor`. The get and set methods (458 cases with those that read a typed array too) are on the list of `story:data-view-get-and-set`.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- A DataView -> its buffer: many to one, a handle in `DataView.buffer` kept alive by `trace`.
- A DataView -> `[[ByteOffset]]` and `[[ByteLength]]` (`Some(n)`, or `None` for `auto`, a view of a resizable buffer made without a length). Out of bounds is derived from the buffer's current length, never stored.

## Change

Failing tests first: the part run fails on the base (no global `DataView`); the story adds no test of its own (the clauses are held by test262, and the DataView reads no budget of its own: it allocates nothing but its object).

- `crates/swell/src/object/data_view.rs` (new; `pub(crate) mod data_view;` after `pub(crate) mod collection;` and before `pub(crate) mod ecmascript_function;`, and `use data_view::DataView;` after `use builtin_function::BuiltinFunction;`, in `crates/swell/src/object/mod.rs`): `pub(crate) struct DataView { pub(crate) buffer: ObjectRef, pub(crate) byte_offset: usize, pub(crate) byte_length: Option<usize> }`, stored boxed (`ObjectKind::DataView(alloc::boxed::Box<DataView>)`, as `ArrayBuffer` and `TypedArray` are; the unit reports `size_of::<ObjectKind>()` on its base and after), the View Record with `view_byte_length(view) -> Option<usize>` and `is_view_out_of_bounds(view) -> bool` as `pub(crate)` methods of `Agent`; offsets and lengths are `usize` computed with `checked_add`, a value that does not fit is the `RangeError` the clause names. Everything is `pub(crate)`, as `object/mod.rs` writes its modules.
- `crates/swell/src/object/mod.rs` (a shared file; a unit adds at the place named, and a clash at a merge keeps both sides): `ObjectKind::DataView(alloc::boxed::Box<DataView>)` and `KindTag::DataView`, each immediately before the `ArrayBuffer` variant that `story:array-buffer` added, and in each dispatch function of the file that names every kind its arm immediately before the arm of `ArrayBuffer` (the kind answers like an ordinary object; `story:typed-array-ground` adds its arms immediately after the `ArrayBuffer` arms, so the three stories add at different places), and the arm of `trace` marking `buffer`. `crates/swell/src/object/array.rs`, the exhaustive `holds_indices_in_its_list`: `ObjectKind::DataView(_)` joins the alternatives of the arm of `ObjectKind::Ordinary(_)` (a DataView answers like an ordinary object), after its last alternative on this story's base (the alternative of `story:array-buffer` is another line; a clash at a merge keeps both).
- `crates/swell/src/builtins/data_view/` (the stub of `story:array-buffer` is filled): `mod.rs` with `DataViewBuiltin { Constructor, Buffer, ByteLength, ByteOffset, ToStringTag, GetSet(get_set::GetSetBuiltin) }`, `run_data_view_builtin` (`GetSet` forwards to `run_get_set_builtin`), the constructor with `OrdinaryCreateFromConstructor` before the buffer is read again (the cases where the prototype getter detaches or resizes the buffer), the `mod get_set;` line (`pub(crate)`), and `install_data_view_prototype`, which calls `get_set::install` after the accessors; `get_set.rs` is the stub: `pub(crate) enum GetSetBuiltin {}` with `#[expect(dead_code, reason = "filled by story:data-view-get-and-set")]` on the item that `slot task clippy` reports as dead (this story places the `expect` where the lint fires), `run_get_set_builtin` whose body is `match id {}`, and `install` returning `Ok(())`. `story:data-view-get-and-set` edits `get_set.rs` only, never `mod.rs`. `BuiltinId` and the parts of `run_builtin` are not touched: `story:array-buffer` added the `DataView` variant and its arm.
- `crates/swell/src/builtins/array_buffer/` (the file of `ArrayBuffer.isView`): the arm `let data = false;` of `is_view` (a line `story:array-buffer` wrote with a comment line between it and the typed array's) becomes `let data = matches!(kind, ObjectKind::DataView(_));` (a different line from the one `story:typed-array-ground` edits).
- `crates/swell/src/realm/intrinsics.rs` and `global_object.rs` (shared files): `Intrinsic::DataView` and `Intrinsic::DataViewPrototype`, the fields `data_view` and `data_view_prototype`, each immediately before the `ArrayBuffer` / `array_buffer` lines that `story:array-buffer` added (after the `BigInt` lines) in the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal; `create_data_view_constructor` called before `create_array_buffer_constructor`; `("DataView", Intrinsic::DataView)` before the `("ArrayBuffer", ...)` entry of the table of globals.
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes `realm_places.txt` and the sizes again for its own tree (`global.DataView` and the three accessors). `crates/swell/tests/main.rs` is not in this story's writes (it adds no test module).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing, `core::` and `alloc::` paths; each builtin's module and comments cite its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 2, built at the same time as `story:typed-array-ground`; the shared hunks with it are the ones above, each at its own place. It needs `story:array-buffer` only (the `ElementType` is not read by the record). `story:data-view-get-and-set` and the ten method stories depend on it. A defect in this story's files that a later story finds is reported to the coordinator with a failing script and fixed once on the wave branch by a unit of its own.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/object/data_view.rs` (new), `crates/swell/src/object/mod.rs` (the DataView variant, tag and arms), `crates/swell/src/object/array.rs` (one alternative), `crates/swell/src/builtins/data_view/mod.rs` and `get_set.rs`, the `is_view` file of `crates/swell/src/builtins/array_buffer/` (one line), `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, and the generated `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

`slot task clippy` exits 0 (no unfulfilled `expect`) and `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 71 cases of the list, with `guard-objects.cases.txt` and `guard-realm.cases.txt` as the part's other cases (4,517 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-data-view-ground.cases.txt docs/plan/slice-13/guard-objects.cases.txt docs/plan/slice-13/guard-realm.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 142 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 4588 bound 4588 B 4517 F 71 R 0` and no line `failing`, `regressed` or `missing`, and exits 0.

## Out of scope

`getInt8` to `setBigUint64` (`story:data-view-get-and-set`); typed arrays (`story:typed-array-ground`); `SharedArrayBuffer`-backed views (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `dataview` (`impl/dataview`: `ec267f42`, the
correction `182f0e93`, the wave branch taken in `1297208a`, and `3f1b7c87`, on the base
`74d2511e`), read by one adversary pass and by the coordinator.

- `DataViewBuiltin` has no `ToStringTag` variant: `@@toStringTag` is a data property made
  by `define_to_string_tag`.
- `crates/swell/src/builtins/data_view/get_set.rs` is a stub without an
  `expect(dead_code)`: `GetSetBuiltin` is an empty enum, `METHODS` an empty table, and
  the constructor's `install` already defines the group, so
  `DataViewBuiltin::GetSet` is made in live code. `story:data-view-get-and-set` fills the
  enum, `METHODS` and `run_get_set_builtin(&mut self, id, this, args)` in that file only.
- `view_byte_length(&self, view) -> Option<usize>` answers `None` for a view that is out
  of bounds, and `is_view_out_of_bounds(&self, view) -> bool`: both take `&self` and
  cannot throw. A handle that is no DataView is out of bounds; a view whose buffer handle
  is no ArrayBuffer reads as a view of a detached buffer.
- `ObjectKind::DataView` is a `Box<DataView>` (40 bytes, charged with the object);
  `ObjectKind` and `ObjectRecord` keep their sizes.
- Outside the story's writes: one `expect(dead_code)` line removed in
  `crates/swell/src/object/builtin_function.rs` (it names this story); the trace site of
  the ArrayBuffer kind counted in `object/array_buffer.rs` and listed in the collector's
  layout test (`heap/collect.rs`), which had no entry for it.
- A DataView holds its buffer through its trace; it has no entry in `AfterMark`.
- Tests: 15 in `crates/swell/tests/builtins_data_view.rs` and 6 library tests in
  `object/data_view.rs` (the story names none; they are the adversary's cases, adopted in
  the correction). The loop of views runs 12 views with a collection at every safe point
  and 1,000 in the default mode.
- The realm gains 4 places.
- The part run of the story, on `3f1b7c87`: `passed 4588 bound 4588 B 4517 F 71 R 0`.
