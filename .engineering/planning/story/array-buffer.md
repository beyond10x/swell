---
format: aep.planning-md/3
id: story:array-buffer
kind: story
status: active
title: 'ArrayBuffer: the record, the constructor, resize, transfer, detach and the host''s limits'
summary: 147 cases; order 1; ObjectKind::ArrayBuffer, the fallible charged allocation, copy_data_block_bytes, BuiltinId groups, intrinsics, Cx::detach_array_buffer, HOST-11, 122, 230, 231.
relations:
- decomposes: epic:slice-13-binary-data
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: crates/swell/src/builtins/array_buffer
- confidence: cited
  path: crates/swell/src/builtins/data_view/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/typed_array/mod.rs
- confidence: cited
  path: crates/swell/src/heap/accounting.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/object/array.rs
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
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:17Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:17Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
---
## Context

Slice 13 (`epic:slice-13-binary-data`; `docs/design/engine.md` decisions 3, 4, 9 and 13) brings the binary data builtins. This story is the first of the slice and lays the ground every other story of it stands on, and slice 14 (shared memory) builds on: the `ArrayBuffer` record in the heap, `%ArrayBuffer%` and `%ArrayBuffer.prototype%` in full (ECMA-262 25.1: the constructor with `maxByteLength`, `isView`, `@@species`, `byteLength`, `maxByteLength`, `resizable`, `detached`, `slice`, `resize`, `transfer`, `transferToFixedLength`, `@@toStringTag`), detaching, `HostResizeArrayBuffer`, the one fallible allocation of a data block, the one byte copy, and the dispatch the typed array and DataView stories fill.

Measured by the decomposition on `ce8b09cb` with the base run (`.out/test262-base/runs.tsv`): there is no `ArrayBuffer`, no `$262.detachArrayBuffer` and no host method to detach a buffer. The list of this story, `docs/plan/slice-13/story-array-buffer.cases.txt`, holds the 147 cases whose every part of slice 13 is `ArrayBuffer` (the directory `built-ins/ArrayBuffer/` for the cases that name no typed array or DataView, and `harness/detachArrayBuffer*`); over the base run restricted to the part (the list and the four guard lists) the list's 294 runs fail. The other cases of `built-ins/ArrayBuffer/` read a typed array or a DataView and are on the list of the first story that holds both (`docs/plan/slice-13/scan.awk` says how); they need this story and are listed with the story that finishes them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- An ArrayBuffer object → its data block (`[[ArrayBufferData]]`): one to one, owned, a `ChargedVec<u8>` charged by its capacity before it is made or grows and credited when it drops (`heap/accounting.rs`); `None` once detached (`[[ArrayBufferData]]` null) so `byteLength` reads 0.
- An ArrayBuffer → `[[ArrayBufferMaxByteLength]]`: `Some(max)` for a resizable buffer, `None` for a fixed one; and `[[ArrayBufferDetachKey]]`, always `undefined` here (no `$262.agent`, no key).
- A view (a typed array or a DataView, later stories) → the ArrayBuffer it reads: many to one, a handle kept alive by the view's `trace`.

## Change

Failing tests first: the six tests below, and the part run of the list, fail on the base (no `ArrayBuffer` global).

- Decision carried here (the epic's first open question): a `resize`, `transfer` or `transferToFixedLength` that goes over the memory budget throws a `RangeError` the script can catch and the agent stays `Alive`, as the constructors do (HOST-11); a refusal of the allocator is the same `RangeError`. Only an allocation that no builtin makes on behalf of a script argument ends the run in `Terminated(MemoryBudget)`. Slice 14 refuses a `grow` the same way (a `RangeError`, the agent `Alive`; `for-coordinator.md` states the rule for both).
- The fallible allocation, `crates/swell/src/heap/accounting.rs` (the helpers `new_charged_vec` and `reserve_vec` end the run in `Terminated(MemoryBudget)` when the budget or the allocator refuses, so they cannot answer a `RangeError`; they stay as they are). Added after `new_charged_vec`, the last function of the file's `impl<H: Host> Agent<H>` block: `Agent::try_new_charged_vec<T>(&mut self, count: usize) -> Result<ChargedVec<T>, OverBudget>`, the body of `new_charged_vec` with both refusals, the hold of the bytes and the `try_reserve_exact` (under the same `expect(clippy::disallowed_methods)` with its reason), answered `Err(OverBudget)` with nothing charged and no termination; and `Agent::try_reserve_vec_exact<T>(&mut self, list: &mut ChargedVec<T>, more: usize) -> Result<(), OverBudget>`, growth by exactly `more` elements, charged with `Charge::grow` before `try_reserve_exact`, released when refused, used by `resize` to grow a block. Added after `extend_counted` in `impl<T> ChargedVec<T>`: a block `impl ChargedVec<u8>` with `extend_zeroed(&mut self, count: usize) -> Result<(), Full>`, which appends `count` zero bytes within the room already reserved (`Full` when the room is short; no allocation).
- `crates/swell/src/object/array_buffer.rs` (new; `pub(crate) mod array_buffer;` after `pub(crate) mod array;` and `use array_buffer::ArrayBuffer;` after `use array::Array;` in `crates/swell/src/object/mod.rs`): the record `pub(crate) struct ArrayBuffer { pub(crate) data: Option<ChargedVec<u8>>, pub(crate) max_byte_length: Option<usize>, pub(crate) detach_key: Value }`, stored boxed (`ObjectKind::ArrayBuffer(alloc::boxed::Box<ArrayBuffer>)`, as `Collection` and `WeakCollection` are) so that it does not widen every object slot; the unit reports `size_of::<ObjectKind>()` before and after in its report. `Agent::allocate_array_buffer(constructor, byte_length, max_byte_length) -> Completion<ObjectRef>` (AllocateArrayBuffer) is the one constructor of the record: no other code writes `ArrayBuffer { .. }`, so a later flag (slice 14's shared buffers) is added in one place. The abstract operations are methods of `Agent`, each `pub(crate)`: `create_byte_data_block(length, capacity) -> Completion<Option<ChargedVec<u8>>>` (CreateByteDataBlock: a length over 2^53 - 1 or a refusal of `try_new_charged_vec` is `Ok(None)` and the caller throws the `RangeError`; otherwise `ceil(length / 64)` steps are charged, then `extend_zeroed(length)` fills the block), DetachArrayBuffer, IsDetachedBuffer, ArrayBufferByteLength, IsFixedLengthArrayBuffer, ArrayBufferCopyAndDetach, `is_shared_array_buffer(object) -> bool` (crate-private; answers false: IsSharedArrayBuffer, called at the clause sites of this story, the accessors, `slice`, `resize`, `transfer` and `transferToFixedLength`, and by every later story at its own sites, so that slice 14 changes one function), `read_bytes(buffer, byte_index, len) -> Option<&[u8]>` and `write_bytes(buffer, byte_index, bytes) -> bool` over the raw bytes (`get` and `get_mut`; the codecs of `story:float16-and-element-codecs` and the pair `get_value_from_buffer` / `set_value_in_buffer` of `story:typed-array-ground` are built on them), and `copy_data_block_bytes(src, src_at, dst, dst_at, count) -> Completion<()>` (CopyDataBlockBytes: memmove semantics, so it is right when `src` and `dst` are one buffer and the ranges overlap; it goes through a stack chunk of 64 bytes because `read_bytes` borrows the agent while `write_bytes` needs it mutably, copying from the end when `dst_at` is above `src_at`; one step per 64 bytes before each chunk; no `unsafe`). `slice` and `transfer` of this story, and `slice`, `set` and `copyWithin` of the typed array stories, call it; no other story writes a byte copy.
- `crates/swell/src/object/mod.rs` (a shared file; a unit adds after the last entry of the group on its base, ruling of the wave, and a clash at a merge keeps both sides): `ObjectKind::ArrayBuffer` after the last variant of `ObjectKind` (`ModuleNamespace` on `ce8b09cb`) and `KindTag::ArrayBuffer` after the last tag; in each dispatch function of the file that names every kind (about ten), one arm after the last arm that falls through to `Ordinary`; and the `trace` arm, which marks `detach_key` only. `story:data-view-ground` adds its variant and arms immediately before the `ArrayBuffer` ones and `story:typed-array-ground` immediately after them, so the three stories add at different places. `crates/swell/src/object/array.rs`, the exhaustive `holds_indices_in_its_list`: `ObjectKind::ArrayBuffer(_)` joins the alternatives of the arm of `ObjectKind::Ordinary(_)` (an ArrayBuffer answers like an ordinary object), after its last alternative.
- `crates/swell/src/builtins/array_buffer/mod.rs` (new) and one file per method group of `%ArrayBuffer.prototype%`: `ArrayBufferBuiltin { Constructor, IsView, Species, ByteLength, MaxByteLength, Resizable, Detached, Slice, Resize, Transfer, TransferToFixedLength }`, `Agent::run_array_buffer_builtin`. `ArrayBuffer.isView` answers through `fn is_view(kind: &ObjectKind) -> bool`, written as two separate statements `let typed = false;` and `let data = false;` with a comment line between them (`// typed arrays` and `// DataView`), each of which the stories `typed-array-ground` and `data-view-ground` replaces by its own `matches!` on its own line.
- The groups the typed array and DataView stories fill, as stubs here so that no later story of this slice edits `builtin_function.rs` again: `crates/swell/src/builtins/typed_array/mod.rs` (new) with `pub(crate) enum TypedArrayBuiltin {}` and `Agent::run_typed_array_builtin(id, ...)` whose body is `match id {}`, and `crates/swell/src/builtins/data_view/mod.rs` (new) with `pub(crate) enum DataViewBuiltin {}` and `run_data_view_builtin`. Each empty enum carries `#[expect(dead_code, reason = "filled by story:<name>")]`; the unit places each `expect` on the item that `slot task clippy` reports as dead, and the story that fills the enum removes it (a mark that is not fulfilled is a warning, so each is placed where the lint fires and not where it is assumed to).
- `crates/swell/src/builtins/mod.rs`: the three module lines of the groups, each at its place in the alphabetical list: `pub(crate) mod array_buffer;` after `pub(crate) mod array;`, `pub(crate) mod data_view;` after `pub(crate) mod boolean;` and `pub(crate) mod typed_array;` after `pub(crate) mod symbol;`. This story is the only one of the slice that edits the list; the stories after it add files inside the three directories and declare them in the `mod.rs` of that directory.
- `crates/swell/src/object/builtin_function.rs` (a shared file; this story is the only one of the slice that edits it): in `BuiltinId`, three variants after the last variant of the group on the unit's base (`BigInt(...)` on `ce8b09cb`; other slices add theirs after the last one too, and a clash keeps both), in this order, `ArrayBuffer(ArrayBufferBuiltin)`, `TypedArray(TypedArrayBuiltin)`, `DataView(DataViewBuiltin)`. The parts of `run_builtin` hold nine groups at most (the stack bound of the part functions): the unit counts the groups of each part on its base; a family that has an arm joins it as an or-pattern, otherwise the unit takes the part with the fewest groups (part e holds 2 on `ce8b09cb`, so it takes the three and holds five), and if every part holds nine it adds a part and says so in its report; the join counts every part again. The arms `BuiltinId::ArrayBuffer(id) => self.run_array_buffer_builtin(...)`, `BuiltinId::TypedArray(id) => self.run_typed_array_builtin(...)` and `BuiltinId::DataView(id) => self.run_data_view_builtin(...)` go after the last arm of that part; the three lines go after the last line of the fault list of each of the other parts (`run_builtin_part_a` to `run_builtin_part_d` on `ce8b09cb`).
- `crates/swell/src/realm/intrinsics.rs` and `crates/swell/src/realm/global_object.rs` (shared files; each entry after the last entry of its group on the unit's base): `Intrinsic::ArrayBuffer` and `Intrinsic::ArrayBufferPrototype`, the fields `array_buffer` and `array_buffer_prototype`, in the enum, the struct, the `match` of `fn intrinsic`, the root list and the struct literal (after the `BigIntPrototype` / `bigint_prototype` line on `ce8b09cb`); `create_array_buffer_constructor` called after the last `create_*_constructor` call; `("ArrayBuffer", Intrinsic::ArrayBuffer)` after the last entry of the table of globals. `Intrinsic::ArrayBuffer` is the `%ArrayBuffer%` that species lookups default to.
- The host (the public API): `Cx::detach_array_buffer(&mut self, buffer: ObjectRef) -> Result<Completion<()>, HostError>` in `crates/swell/src/host/mod.rs`, after `delete_property_or_throw` (the form of every `Cx` method that takes a handle; for a value that is not an ArrayBuffer the inner completion is a `Throw` of a `TypeError`; the detach key is `undefined`). `conformance/host/surface.txt` is written at a release only and is not in this story: the change is named where `task host-surface-check` reads names, `### Host interface` under `## [Unreleased]` of `CHANGELOG.md` (a file of the coordinator: the names `detach_array_buffer`, `HOST-230`, `HOST-231` and `HOST-232` are in `for-coordinator.md`; the coordinator runs the check after the merge). `crates/test262/src/host.rs` (a shared file, also written by the stories of slices 16 and 18): the function of `$262.detachArrayBuffer` after the function of `evalScript`; its `new_host_function` call after the call of `evalScript` and before the one of `global`'s entry; its entry `(dollar, "detachArrayBuffer", Value::Object(...))` after the entry `(dollar, "global", ...)`, the last of the member list; the head comment of the file: `detachArrayBuffer` is added to the members it names as made (after `global`) and its entry `` `detachArrayBuffer` (13) `` is taken out of the list "come with their slices" (the other slices edit their own entries of the same lines; a clash keeps both). `host_resize_array_buffer` (exists, `host/hooks.rs`) is called by `resize` with the new length: after `Handled` the engine does not resize and `byteLength` reads what the host set; after `Unhandled` it resizes (HOST-122).
- `ToIndex` as `Agent::to_index(value) -> Completion<u64>` in `crates/swell/src/ops/conversion.rs` after `to_length` (the private `to_index` of `builtins/bigint.rs` stays as it is).
- Memory and steps: every byte count is charged before the block is made, and a refusal of the memory is a `RangeError`, never a termination. The step unit of this slice for a zero-fill or a copy of bytes is one step per 64 bytes (decision 3 has no unit for a bulk copy; this is named here): the constructor's zero-fill (`create_byte_data_block`, after the allocation and before the fill, so that `new ArrayBuffer(2 ** 50)` is a `RangeError` and not a step termination), the zero-fill of `resize` growth, and every chunk of `copy_data_block_bytes`. A constructor of `2^24` bytes charges `2^18` steps; a copy of 2^30 bytes ends in the step budget and not in a long stall.
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree.
- Tests, in `crates/swell/tests/array_buffer_limits.rs` (new, one line `mod array_buffer_limits;` in `crates/swell/tests/main.rs`), six, each under 1.5 CPU seconds alone in both collection modes: `host_11_new_array_buffer_over_the_budget_throws_a_range_error`, `host_122_resize_calls_the_hook_and_obeys_handled_and_unhandled`, `host_230_a_host_function_detaches_a_buffer`, `host_231_resize_and_transfer_over_the_budget_throw_a_range_error`, `an_allocator_refusal_is_a_range_error_not_an_abort` (`new ArrayBuffer(2 ** 50)` with a memory budget that allows it, then a `resizable` buffer with `maxByteLength` 2^50: both a `RangeError`, the agent `Alive`), and `new_array_buffer_charges_a_step_per_64_bytes` (under a step budget of 2^18 + 2^17 the script `new ArrayBuffer(2 ** 24)` is `Normal`, having charged 2^18 steps, and `new ArrayBuffer(2 ** 24).slice()` is `Terminated(StepBudget)`; the `slice` copy charges 2^18 more).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access (`get` and `get_mut` on slices), `core::` and `alloc::` paths; every element or byte loop charges steps and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 1, built at the same time as `story:float16-and-element-codecs` (disjoint files: that story writes `crates/num` and `crates/swell/src/builtins/math.rs`). Every other story of the slice starts after this one. It is the only story of the slice that writes `builtin_function.rs`, the `ArrayBuffer` arms of `object/mod.rs`, `host/mod.rs`, `heap/accounting.rs` and `crates/test262/src/host.rs`.

## Requirements

- HOST-11 (`pending slice 13` today, keeps its number): the line of `conformance/host/requirements.txt` becomes `HOST-11 test swell::array_buffer_limits::host_11_new_array_buffer_over_the_budget_throws_a_range_error`.
- HOST-122 (`pending slice 13`, keeps its number): `HOST-122 test swell::array_buffer_limits::host_122_resize_calls_the_hook_and_obeys_handled_and_unhandled`.
- HOST-230 (new, from the slice's range 230 to 259): "a host function that calls `cx.detach_array_buffer` on an `ArrayBuffer` whose detach key is `undefined` gets `Ok` with a normal completion, and `byteLength` then reads 0 and `detached` reads true; on a value that is not an `ArrayBuffer` it gets `Ok` with a `Throw` completion of a `TypeError` and detaches nothing". HOST-231 (new): "`resize`, `transfer` and `transferToFixedLength` of a buffer to a length larger than what is left of the memory budget throw a `RangeError` the script can catch, and the agent stays `Alive`". The text of both for `docs/design/host-interface.md` goes in `for-coordinator.md` of the unit's scratch directory (design text is the coordinator's); their two lines of `conformance/host/requirements.txt`, appended at the end of the file, are this story's, and `task host-requirements-check` and `task host-surface-check` are run by the coordinator after the merge, which puts the text in.

Writes: `crates/swell/src/heap/accounting.rs`, `crates/swell/src/object/array_buffer.rs` (new), `crates/swell/src/object/mod.rs`, `crates/swell/src/object/array.rs`, `crates/swell/src/object/builtin_function.rs`, `crates/swell/src/builtins/mod.rs`, `crates/swell/src/builtins/array_buffer/`, `crates/swell/src/builtins/typed_array/mod.rs` and `crates/swell/src/builtins/data_view/mod.rs` (stubs), `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `crates/swell/src/host/mod.rs`, `crates/swell/src/ops/conversion.rs`, `crates/test262/src/host.rs`, `crates/swell/tests/array_buffer_limits.rs` (new), `conformance/host/requirements.txt`, and the generated `crates/swell/tests/main.rs`, `crates/swell/tests/fixtures/realm_places.txt` and the sizes of `crates/swell/tests/builtins_symbol_values.rs`.

## Acceptance

The six tests of Change pass: `cargo nextest run --locked -p swell --test main -E 'test(/^array_buffer_limits::/)'` counts 6 (none on the base: the file is new), and the same with `--features collect-every-safe-point`; `slot task clippy` exits 0 (no unfulfilled `expect`).

The runner passes every run, in every mode, of the 147 cases of the list, with the four guard lists as the part's other cases (8,268 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-array-buffer.cases.txt docs/plan/slice-13/guard-objects.cases.txt docs/plan/slice-13/guard-arrays.cases.txt docs/plan/slice-13/guard-numbers.cases.txt docs/plan/slice-13/guard-realm.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 294 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 8415 bound 8415 B 8268 F 147 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The grep of `docs/design/host-interface.md` for HOST-230 and HOST-231, `task host-requirements-check` and `task host-surface-check` are run by the coordinator after the merge.

## Out of scope

Typed arrays, DataView and the element codecs (their stories); `SharedArrayBuffer` and `grow` (slice 14); `$262.agent`; the immutable ArrayBuffer (`transferToImmutable`, excluded); the Web IDL buffer-source conversions (surf's binding layer); `conformance/host/surface.txt` (written at a release); the design text, `CHANGELOG.md` and the generated files' regeneration on the join (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `arraybuf` (`impl/arraybuf`, two commits `e4a47b63`
and `cb167e36` on the base `46146a3f`), read by one adversary pass and by the
coordinator.

- `crates/swell/src/object/array_buffer.rs` (new): the record of a buffer, its data
  block, detaching, the reads and writes of bytes, the growth of a resizable buffer.
- `crates/swell/src/builtins/array_buffer/` (new: `mod.rs`, `accessors.rs`, `resize.rs`,
  `slice.rs`, `transfer.rs`): `%ArrayBuffer%` and `%ArrayBuffer.prototype%` in full.
  `transferToImmutable` is not built (not in the pinned draft).
- `crates/swell/src/builtins/typed_array/mod.rs`, `builtins/data_view/mod.rs` (new): empty
  groups for the stories of slice 13 that follow.
- `crates/swell/src/heap/accounting.rs`: `Agent::try_new_charged_vec`,
  `Agent::try_reserve_vec_exact` and the zero-filled growth of a charged vec. A refusal
  of a data block is a `RangeError` with the agent `Alive`; the record of the buffer
  object is charged as every object is.
- A resizable buffer charges its length, not its max: the max is probed and given back
  before the block is made, and a resize charges what it adds.
- `crates/swell/src/host/hooks.rs`: `host_resize_array_buffer`. After `Handled` the
  engine leaves the buffer as it was.
- `Cx::detach_array_buffer` (`host/mod.rs`) and `$262.detachArrayBuffer` of the runner.
- `conformance/host/requirements.txt`: HOST-230 and HOST-231 name a test each; HOST-122
  has its test.
- The realm gains 11 places.
- Tests: `crates/swell/tests/array_buffer_limits.rs` and the unit's other files under
  `crates/swell/tests/`, lib tests in `object/array_buffer.rs`.
- The part run of the story: `passed 8415 bound 8415 B 8268 F 147 R 0`.
