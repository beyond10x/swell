---
format: aep.planning-md/3
id: story:data-view-ground
kind: story
status: draft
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
  path: crates/swell/src/object/data_view.rs
- confidence: cited
  path: crates/swell/src/object/mod.rs
- confidence: cited
  path: crates/swell/src/realm/global_object.rs
- confidence: cited
  path: crates/swell/src/realm/intrinsics.rs
revision: 3
---
## Context

`DataView` (ECMA-262 25.3) is a record over an ArrayBuffer with no exotic internal methods. This story makes the object: the record, `%DataView%` and `%DataView.prototype%` with `constructor`, the accessors `buffer`, `byteLength` and `byteOffset` (with the out-of-bounds and length-tracking rules of `GetViewByteLength` and `IsViewOutOfBounds`, `#sec-getviewbytelength`), and `@@toStringTag`. It stubs the get and set methods for `story:data-view-get-and-set`.

Measured by the decomposition on `ce8b09cb`: no `DataView`. The list of this story, `docs/plan/slice-13/story-data-view-ground.cases.txt`, holds the 71 cases whose parts are the ArrayBuffer, the codecs and the DataView ground: the constructor files of `built-ins/DataView/` (the argument checks, `ToIndex` of offset and length, `custom-proto-access-*` that detach or resize the buffer while the prototype is read, `proto-from-ctor-realm`), `prototype/buffer`, `byteLength`, `byteOffset`, `Symbol.toStringTag` and `constructor`. The get and set methods (448 cases with those that read a typed array too) are on the list of `story:data-view-get-and-set`.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- A DataView → its buffer: many to one, a handle in `DataView.buffer` kept alive by `trace`.
- A DataView → `[[ByteOffset]]` and `[[ByteLength]]` (`Some(n)`, or `None` for `auto`, a view of a resizable buffer made without a length). Out of bounds is derived from the buffer's current length, never stored.

## Change

Failing tests first: the part run fails on the base (no global `DataView`); the story adds no test of its own (the clauses are held by test262, and the DataView reads no budget of its own).

- `crates/swell/src/object/data_view.rs` (new; `mod data_view;` after `mod collection;` in `crates/swell/src/object/mod.rs`): `DataView { buffer: ObjectRef, byte_offset: usize, byte_length: Option<usize> }`, the View Record with `view_byte_length(view) -> Option<usize>` and `is_view_out_of_bounds(view) -> bool` as methods of `Agent`; offsets and lengths are `usize` computed with `checked_add`, a value that does not fit is the `RangeError` the clause names.
- `crates/swell/src/object/mod.rs`: `ObjectKind::DataView(DataView)` and `KindTag::DataView`, each immediately before the `ArrayBuffer` variant that `story:array-buffer` added, and in each dispatch function of the file that names every kind its arm immediately before the arm of `ArrayBuffer` (the kind answers like an ordinary object; `story:typed-array-ground` adds its arms immediately after the `ArrayBuffer` arms, so the two stories add at different places), and the arm of `trace` marking `buffer`.
- `crates/swell/src/builtins/data_view/` (the stub of `story:array-buffer` is filled): `mod.rs` with `DataViewBuiltin { Constructor, Buffer, ByteLength, ByteOffset, ToStringTag, GetSet(get_set::GetSetBuiltin) }`, `run_data_view_builtin` (`GetSet` forwards to `run_get_set_builtin`), the constructor with `OrdinaryCreateFromConstructor` before the buffer is read again (the cases where the prototype getter detaches or resizes the buffer), and `install_data_view_prototype`, which calls `get_set::install` after the accessors; `get_set.rs` is the stub: `pub(crate) enum GetSetBuiltin {}` with `#[expect(dead_code, reason = "filled by story:data-view-get-and-set")]`, `run_get_set_builtin` whose body is `match id {}`, and `install` returning `Ok(())`.
- `crates/swell/src/builtins/array_buffer/`: the arm `let data = false;` of `is_view` (a line `story:array-buffer` wrote with a comment line between it and the typed array's) becomes `let data = matches!(kind, ObjectKind::DataView(_));`.
- `crates/swell/src/realm/intrinsics.rs` and `global_object.rs`: `Intrinsic::DataView` and `Intrinsic::DataViewPrototype`, the fields `data_view` and `data_view_prototype`, each immediately before the `ArrayBuffer` / `array_buffer` lines that `story:array-buffer` added (after the `BigInt` lines) in the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal; `create_data_view_constructor` called before `create_array_buffer_constructor`; `("DataView", Intrinsic::DataView)` before the `("ArrayBuffer", ...)` entry of the table of globals.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `realm_places.txt` again (`global.DataView` and the three accessors) and the two sizes of the partition test in `builtins_symbol_values.rs` are written again for the unit's own tree; both files are generated, the coordinator regenerates them on the join, and a conflict in them takes either side. `crates/swell/tests/main.rs` is not in this story's writes (it adds no test module).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing, `core::` and `alloc::` paths; each builtin's module and comments cite its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 2, built at the same time as `story:typed-array-ground`; the shared hunks with it are the ones above, each at its own place. It needs `story:array-buffer` only (the `ElementType` is not read by the record). `story:data-view-get-and-set` depends on it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/object/data_view.rs` (new), `crates/swell/src/object/mod.rs` (the DataView variant, tag and arms), `crates/swell/src/builtins/data_view/mod.rs` and `get_set.rs`, `crates/swell/src/builtins/array_buffer/mod.rs` (one line of `is_view`), `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The runner passes every run, in every mode, of the 71 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-data-view-ground docs/plan/slice-13/story-data-view-ground.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-data-view-ground.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), the same check over `guard-objects.cases.txt` and `guard-realm.cases.txt` prints no `regressed`, and `the_realm_places_file_equals_the_walk` passes. One pool job named with `slot --timeout 30m`.

## Out of scope

`getInt8` to `setBigUint64` (`story:data-view-get-and-set`); typed arrays (`story:typed-array-ground`); `SharedArrayBuffer`-backed views (slice 14); the design text (the coordinator's).
