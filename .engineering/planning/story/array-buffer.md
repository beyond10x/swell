---
format: aep.planning-md/3
id: story:array-buffer
kind: story
status: draft
title: 'ArrayBuffer: the record, the constructor, resize, transfer, detach and the host''s limits'
summary: 147 cases; order 1; ObjectKind::ArrayBuffer, BuiltinId groups, intrinsics, Cx::detach_array_buffer, HOST-11, 122, 230, 231.
relations:
- decomposes: epic:slice-13-binary-data
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: conformance/host/surface.txt
- confidence: cited
  path: crates/swell/src/builtins/array_buffer
- confidence: cited
  path: crates/swell/src/builtins/data_view/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/typed_array/mod.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/object/array_buffer.rs
- confidence: cited
  path: crates/swell/src/object/builtin_function.rs
- confidence: cited
  path: crates/swell/src/object/mod.rs
- confidence: cited
  path: crates/swell/src/ops/conversion.rs
- confidence: cited
  path: crates/swell/src/realm/global_object.rs
- confidence: cited
  path: crates/swell/src/realm/intrinsics.rs
- confidence: cited
  path: crates/swell/tests/array_buffer_limits.rs
- confidence: cited
  path: crates/test262/src/host.rs
revision: 4
---
## Context

Slice 13 (`epic:slice-13-binary-data`; `docs/design/engine.md` decisions 3, 4, 9 and 13) brings the binary data builtins. This story is the first of the slice and lays the ground every other story of it stands on: the `ArrayBuffer` record in the heap, `%ArrayBuffer%` and `%ArrayBuffer.prototype%` in full (ECMA-262 25.1: the constructor with `maxByteLength`, `isView`, `@@species`, `byteLength`, `maxByteLength`, `resizable`, `detached`, `slice`, `resize`, `transfer`, `transferToFixedLength`, `@@toStringTag`), detaching, `HostResizeArrayBuffer`, and the dispatch the typed array and DataView stories fill.

Measured by the decomposition on `ce8b09cb` with the base run (`.out/test262-base/runs.tsv`): there is no `ArrayBuffer`, no `$262.detachArrayBuffer` and no host method to detach a buffer. The list of this story, `docs/plan/slice-13/story-array-buffer.cases.txt`, holds the 147 cases whose every part of slice 13 is `ArrayBuffer` (the directory `built-ins/ArrayBuffer/` for the cases that name no typed array or DataView, and `harness/detachArrayBuffer*`). The other cases of `built-ins/ArrayBuffer/` read a typed array or a DataView and are on the list of the first story that holds both (`docs/plan/slice-13/scan.awk` says how); they need this story and are listed with the story that finishes them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- An ArrayBuffer object → its data block (`[[ArrayBufferData]]`): one to one, owned, a `ChargedVec<u8>` charged by its capacity before it is made or grows and credited when it drops (`heap/accounting.rs`); `None` once detached (`[[ArrayBufferData]]` null) so `byteLength` reads 0.
- An ArrayBuffer → `[[ArrayBufferMaxByteLength]]`: `Some(max)` for a resizable buffer, `None` for a fixed one; and `[[ArrayBufferDetachKey]]`, always `undefined` here (no `$262.agent`, no key).
- A view (a typed array or a DataView, later stories) → the ArrayBuffer it reads: many to one, a handle kept alive by the view's `trace`.

## Change

Failing tests first: the five tests below, and the part run of the list, fail on the base (no `ArrayBuffer` global).

- Decision carried here (the epic's first open question): a `resize`, `transfer` or `transferToFixedLength` that goes over the memory budget throws a `RangeError` the script can catch and the agent stays `Alive`, as the constructors do (HOST-11); a refusal by `Vec::try_reserve` is the same `RangeError`. Only an allocation that no builtin makes on behalf of a script argument ends the run in `Terminated(MemoryBudget)`. The check is made before the allocation: the budget is asked with `Accounting::check` for the whole new block, and only after it passes is the list reserved and charged (`Agent::new_charged_vec`, `reserve_vec`).
- `crates/swell/src/object/array_buffer.rs` (new; `mod array_buffer;` after `mod arguments;` in `crates/swell/src/object/mod.rs`): the record `ArrayBuffer { data: Option<ChargedVec<u8>>, max_byte_length: Option<usize>, detach_key: Value }` and the abstract operations as methods of `Agent`: AllocateArrayBuffer, CreateByteDataBlock (with the limit of 2^53 - 1 and `try_reserve`), DetachArrayBuffer, IsDetachedBuffer, ArrayBufferByteLength, IsFixedLengthArrayBuffer, ArrayBufferCopyAndDetach, the byte copy of `slice`, and the byte reads and writes under GetValueFromBuffer / SetValueInBuffer on raw bytes (`read_bytes(buffer, byte_index, len) -> Option<&[u8]>`, `write_bytes(...)`), which the typed array and DataView stories call with the `ElementType` codecs of `story:float16-and-element-codecs`.
- `crates/swell/src/object/mod.rs`: `ObjectKind::ArrayBuffer(ArrayBuffer)` and `KindTag::ArrayBuffer` placed after the last variant of each (the kind answers like an ordinary object in every internal method, so each of the dispatch functions of `object/mod.rs` that names every kind gets one arm after its last arm that falls through to `Ordinary`), and its `trace` arm: `detach_key` is the only value it marks.
- `crates/swell/src/builtins/array_buffer/mod.rs` (new) and one file per method group of `%ArrayBuffer.prototype%`: `ArrayBufferBuiltin { Constructor, IsView, Species, ByteLength, MaxByteLength, Resizable, Detached, Slice, Resize, Transfer, TransferToFixedLength }`, `Agent::run_array_buffer_builtin`. `ArrayBuffer.isView` answers through `fn is_view(kind: &ObjectKind) -> bool`, written as two separate statements `let typed = false;` and `let data = false;` with a comment line between them (`// typed arrays` and `// DataView`), each of which the stories `typed-array-ground` and `data-view-ground` replaces by its own `matches!` on its own line.
- The groups the typed array and DataView stories fill, as stubs here so that no later story edits `builtin_function.rs` again: `crates/swell/src/builtins/typed_array/mod.rs` (new) with `pub(crate) enum TypedArrayBuiltin {}` and `Agent::run_typed_array_builtin(id, ...)` whose body is `match id {}`, and `crates/swell/src/builtins/data_view/mod.rs` (new) with `pub(crate) enum DataViewBuiltin {}` and `run_data_view_builtin`; each enum carries `#[expect(dead_code, reason = "filled by story:typed-array-ground")]` (or the story of DataView).
- `crates/swell/src/builtins/mod.rs`: the three module lines of the groups, each at its place in the alphabetical list: `pub(crate) mod array_buffer;` after `pub(crate) mod array;`, `pub(crate) mod data_view;` after `pub(crate) mod boolean;` and `pub(crate) mod typed_array;` after `pub(crate) mod symbol;`. This story is the only one of the slice that edits the list; the stories after it add files inside the three directories and declare them in the `mod.rs` of that directory.
- `crates/swell/src/object/builtin_function.rs` (the shared file; this story is the only one of the slice that edits it): in `BuiltinId`, three variants after `BigInt(...)`, in this order, `ArrayBuffer(ArrayBufferBuiltin)`, `TypedArray(TypedArrayBuiltin)`, `DataView(DataViewBuiltin)`; in `run_builtin`, the three groups after `BuiltinId::BigInt(_)` in the arm of `run_builtin_part_e` (which then holds five groups; no part holds nine); in `run_builtin_part_a` to `run_builtin_part_d`, three lines after `| BuiltinId::BigInt(_)` in each fault list; in `run_builtin_part_e`, the arms `BuiltinId::ArrayBuffer(id) => self.run_array_buffer_builtin(...)`, `BuiltinId::TypedArray(id) => self.run_typed_array_builtin(...)` and `BuiltinId::DataView(id) => self.run_data_view_builtin(...)` after the arm of `BigInt`.
- `crates/swell/src/realm/intrinsics.rs` and `crates/swell/src/realm/global_object.rs`: `Intrinsic::ArrayBuffer` and `Intrinsic::ArrayBufferPrototype`, the fields `array_buffer` and `array_buffer_prototype`, each after the `BigIntPrototype` / `bigint_prototype` line of the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal; `create_array_buffer_constructor` called after `create_bigint_constructor`; `("ArrayBuffer", Intrinsic::ArrayBuffer)` after the `("BigInt", Intrinsic::BigInt)` entry of the table of globals. `Intrinsic::ArrayBuffer` is the `%ArrayBuffer%` that species lookups default to.
- Hooks and the host (the public API): `Cx::detach_array_buffer(&mut self, buffer: ObjectRef) -> Completion<()>` in `crates/swell/src/host/mod.rs` (TypeError for a value that is not an ArrayBuffer, detach key `undefined`), its line in `conformance/host/surface.txt` in the sorted place between `delete_property_or_throw` and `duplicate`; `crates/test262/src/host.rs`: `$262.detachArrayBuffer` calling it (the file's own comment names the member for slice 13). `host_resize_array_buffer` (exists, `host/hooks.rs`) is called by `resize` with the new length: after `Handled` the engine does not resize and `byteLength` reads what the host set; after `Unhandled` it resizes (HOST-122).
- `ToIndex` as `Agent::to_index(value) -> Completion<u64>` in `crates/swell/src/ops/conversion.rs` after `to_length` (the private `to_index` of `builtins/bigint.rs` stays as it is).
- Memory and steps: every byte count is charged before the block is made; `slice`, `transfer` and `resize` charge one step per 64 bytes copied or zero-filled (decision 3's unit for a bulk copy), so a copy of 2^30 bytes ends in the step budget and not in a long stall.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the places of this story, where the walk puts them (the file is generated); the two sizes of the partition test in `crates/swell/tests/builtins_symbol_values.rs` (`assert_eq!(sizes, vec![...])` and the number in the comment above it) are written again by the unit for its own tree. Both are generated: the coordinator regenerates them on the join and a conflict in them takes either side.
- Tests, in `crates/swell/tests/array_buffer_limits.rs` (new, one line `mod array_buffer_limits;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), five, each under 1.5 CPU seconds alone in both collection modes: `host_11_new_array_buffer_over_the_budget_throws_a_range_error`, `host_122_resize_calls_the_hook_and_obeys_handled_and_unhandled`, `host_230_a_host_function_detaches_a_buffer`, `host_231_resize_and_transfer_over_the_budget_throw_a_range_error`, `an_allocator_refusal_is_a_range_error_not_an_abort` (`new ArrayBuffer(2 ** 50)` with a budget that allows it, then a `resizable` buffer with `maxByteLength` 2^50).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access (`get` and `get_mut` on slices), `core::` and `alloc::` paths; every element or byte loop charges steps and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 1, built at the same time as `story:float16-and-element-codecs` (disjoint files: that story writes `crates/num` and `crates/swell/src/builtins/math.rs`). Every other story of the slice starts after this one. It is the only story of the slice that writes `builtin_function.rs`, `crates/swell/src/object/mod.rs`'s `ArrayBuffer` arms, `host/mod.rs` and `crates/test262/src/host.rs`.

## Requirements

- HOST-11 (`pending slice 13` today, keeps its number): the line of `conformance/host/requirements.txt` becomes `HOST-11 test swell::array_buffer_limits::host_11_new_array_buffer_over_the_budget_throws_a_range_error`.
- HOST-122 (`pending slice 13`, keeps its number): `HOST-122 test swell::array_buffer_limits::host_122_resize_calls_the_hook_and_obeys_handled_and_unhandled`.
- HOST-230 (new, from the slice's range 230 to 259): "a host function that calls `cx.detach_array_buffer` on an `ArrayBuffer` makes `byteLength` read 0 and `detached` read true; on a value that is not an `ArrayBuffer` it answers a `TypeError` completion". HOST-231 (new): "`resize`, `transfer` and `transferToFixedLength` of a buffer to a length larger than what is left of the memory budget throw a `RangeError` the script can catch, and the agent stays `Alive`". The text of both for `docs/design/host-interface.md` goes in `for-coordinator.md` of the unit's scratch directory (ruling: design text is the coordinator's); their two lines of `conformance/host/requirements.txt` are this story's, and `task host-requirements-check` is run by the coordinator after the merge, which puts the text in.

## Acceptance

The five tests of Change pass: `cargo nextest run --locked -p swell --test main -E 'test(/^array_buffer_limits::/)'` counts 5 (none on the base: the file is new). The runner passes every run, in every mode, of the 147 cases of the list, run on a part of the checkout made with `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-array-buffer docs/plan/slice-13/story-array-buffer.cases.txt`, and no case that passed before fails: `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-array-buffer.cases.txt .out/test262-base/runs.tsv <runs after>` prints a line `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`; the same check over each `guard-*.cases.txt` (`guard-objects`, `guard-arrays`, `guard-numbers`, `guard-realm`) prints no `regressed`. The runs are one pool job each, named `slot --timeout 30m`. The `grep` of `docs/design/host-interface.md` for HOST-230 and HOST-231 is run by the coordinator after the merge.

## Out of scope

Typed arrays, DataView and the element codecs (their stories); `SharedArrayBuffer` and `grow` (slice 14); `$262.agent`; the immutable ArrayBuffer (`transferToImmutable`, excluded); the Web IDL buffer-source conversions (surf's binding layer); the design text and the generated files named above (the coordinator's).
