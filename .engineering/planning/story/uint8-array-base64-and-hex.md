---
format: aep.planning-md/3
id: story:uint8-array-base64-and-hex
kind: story
status: active
title: 'Uint8Array base64 and hex: fromBase64, fromHex, toBase64, toHex, setFromBase64, setFromHex'
summary: 65 cases; order 3; builtins/typed_array/base64.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/base64.rs
- confidence: cited
  path: crates/swell/tests/uint8_array_base64.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:29Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:30Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The base64 and hex functions for `Uint8Array` (the feature `uint8array-base64`; the proposal's text in the pinned test262: `Uint8Array.fromBase64 ( string [ , options ] )`, `Uint8Array.fromHex ( string )`, `Uint8Array.prototype.toBase64 ( [ options ] )`, `toHex ( )`, `setFromBase64 ( string [ , options ] )` and `setFromHex ( string )`): the options `alphabet` (`base64` or `base64url`), `lastChunkHandling` (`loose`, `strict` or `stop-before-partial`) and `omitPadding`; FromBase64 and FromHex decode into a list of bytes and report a read count and an error; the `set*` methods write as many bytes as fit and answer `{ read, written }`; every illegal character, a wrong padding and a `lastChunkHandling` violation is a `SyntaxError`, a bad option a `TypeError`.

Measured by the decomposition on `ce8b09cb`: none of the six exists. The list of this story, `docs/plan/slice-13/story-uint8-array-base64-and-hex.cases.txt`, holds the 65 cases of `built-ins/Uint8Array/` (`fromBase64`, `fromHex`, `prototype/`: `toBase64`, `toHex`, `setFromBase64`, `setFromHex`, their detach and out-of-bounds cases).

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground` (a `Uint8Array` receiver) and writes bytes with `write_bytes`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/base64.rs` (the stub is filled; the file is the only one of `builtins/typed_array/` that is not about `%TypedArray%`): `Base64Builtin { FromBase64, FromHex, ToBase64, ToHex, SetFromBase64, SetFromHex }`, `Agent::run_base64_builtin`, and `install(agent, uint8_array_constructor, uint8_array_prototype)` defining the two statics on `%Uint8Array%` and the four methods on `%Uint8Array.prototype%` in this order (the ground story calls it last, after the other installs, with the two objects of `Intrinsic::TypedArrayConstructor(ElementType::Uint8)` and its prototype). Decision carried here: the decoder runs over the String's code units one at a time with one step per unit, the byte list is charged before it is made at the upper bound `len / 4 * 3 + 3` and `toBase64` and `toHex` charge their result String before they build it, so an input of the size of the budget ends in a `RangeError` or in the budget and never in an overflow or an abort. The options object is read in the order of the clause (`alphabet`, then `lastChunkHandling`, then `omitPadding`), each with `Get` once.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a byte copy or zero-fill charges one step per 64 bytes (the unit of this slice, set by `story:array-buffer`); a list the story keeps is charged by its capacity before it grows. The element helpers (`typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer`) charge nothing: the loop that calls them charges. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes them again for its own tree, with the places of this story (`Uint8Array.fromBase64`, `fromHex` and `Uint8Array.prototype.toBase64`, `toHex`, `setFromBase64`, `setFromHex`), where the walk puts them: between the places of the `install` call before `base64::install` and those of the call after it, in the order `story:typed-array-ground` fixes.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/base64.rs` whole: the stub of `story:typed-array-ground` (its empty `Base64Builtin` becomes the enum of this story and loses its `expect(dead_code)`; `run_base64_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs`, `object/array.rs` and `realm/` are not edited: the `mod` line, the variant, the forwarding arm and the call of `install` are already in place, so none of the shared engine lists of the slice (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables) is touched. The contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`, `get_value_from_buffer`, `set_value_in_buffer` and the relative-index clamp) are in `builtins/typed_array/create.rs`, and the byte operations (`read_bytes`, `write_bytes`, `copy_data_block_bytes`) in `object/array_buffer.rs`: read and not changed. A helper outside that contract is a free `fn` in this story's own file, never a method of `Agent` and never shared: two stories that need the same helper each write their own. A defect found in `create.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases and does not edit those files.
- Tests: one, `to_base64_of_a_long_typed_array_ends_in_the_step_budget` (the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the construction charges 2^16 steps), and `new Uint8Array(2 ** 22).toBase64()` under the same budget ends in `Terminated(StepBudget)`: the encoder charges one step per source byte), in `crates/swell/tests/uint8_array_base64.rs` (new, one line `mod uint8_array_base64;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (the nine other method stories, `story:data-view-get-and-set` and `story:typed-arrays-in-other-builtins`); the files each writes are disjoint, as above. It needs `story:typed-array-ground` and `story:data-view-ground` (a `this-is-not-typedarray-instance` case of a method calls it on a DataView, so each method's own list holds its case), and through them `story:array-buffer` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/base64.rs`, `crates/swell/tests/uint8_array_base64.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^uint8_array_base64::/)'` counts 1 (none on the base: the file is new). `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 65 cases of the list, with `guard-arrays.cases.txt` as the part's other cases (3,012 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-uint8-array-base64-and-hex.cases.txt docs/plan/slice-13/guard-arrays.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 130 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 3077 bound 3077 B 3012 F 65 R 0` and no line `failing`, `regressed` or `missing`, and exits 0. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `tabase64` (`impl/tabase64`: `ab4e98ca`, the correction
`8b90a6bd` and the corrected ground taken in `139660cc`, on the base `faebee43`), read by
one adversary pass and by the coordinator.

- `Uint8Array.fromBase64`, `Uint8Array.fromHex` and `setFromBase64`, `setFromHex`,
  `toBase64`, `toHex` of `Uint8Array.prototype`, in `builtins/typed_array/base64.rs`. The
  realm gains 6 places.
- `install` takes `(agent, making, constructor, prototype)` as the ground's stub does.
- The decoders read the String one code unit at a time and charge a step before each
  read; no copy of the String is made. The byte list is a `ChargedVec<u8>` of
  `min(len / 4 * 3 + 3, maxLength)` bytes, charged from the length of the input before the
  walk.
- A limit that follows from it: an invalid String longer than the room the memory budget
  leaves ends in `Terminated(MemoryBudget)` where the clause ends in a `SyntaxError`. The
  module's doc comment says so.
- The buffer of the result of `fromBase64` and `fromHex` is made by
  `allocate_array_buffer`: a refusal there is a `RangeError`.
- `toBase64` and `toHex` encode from the buffer in the order of the bytes, one step a
  source byte, with no list of the bytes: nothing runs script after the bounds are
  validated.
- Both encoders compare the length of their text with `Limits.string_length` after the
  clause's last read and before the list is charged: over the limit is a `RangeError`,
  with nothing charged and no step taken a byte. An empty text at a limit of 0 is no
  error.
- The story names one test; the unit has 20 in
  `crates/swell/tests/uint8_array_base64.rs`, with a model of the clauses (test code).
  Counts a mode: 500 random base64 cases in the default mode, 20 with a collection at
  every safe point, 2,100 under `SWELL_FULL_COUNTS=1`; 200, 20 and 1,500 hex cases.
- Two keeps (the result object, the buffer) are held by no test: no safe point lies
  between the allocation and the release. The module's doc comment says so.
- The pinned test262 holds `setFromBase64/subarray.js` and
  `setFromBase64/trailing-garbage.js`, which the story's list does not hold; they call
  `subarray` and `fill` of other stories and are read at the join.
- The part run of the story reads `passed 3077 bound 3077 B 3012 F 65 R 0`.
