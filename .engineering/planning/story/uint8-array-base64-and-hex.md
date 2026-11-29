---
format: aep.planning-md/3
id: story:uint8-array-base64-and-hex
kind: story
status: draft
title: 'Uint8Array base64 and hex: fromBase64, fromHex, toBase64, toHex, setFromBase64, setFromHex'
summary: 53 cases; order 3; builtins/typed_array/base64.rs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
scope:
- confidence: cited
  path: crates/swell/src/builtins/typed_array/base64.rs
- confidence: cited
  path: crates/swell/tests/uint8_array_base64.rs
revision: 3
---
## Context

The base64 and hex functions for `Uint8Array` (the feature `uint8array-base64`; the proposal's text in the pinned test262: `Uint8Array.fromBase64 ( string [ , options ] )`, `Uint8Array.fromHex ( string )`, `Uint8Array.prototype.toBase64 ( [ options ] )`, `toHex ( )`, `setFromBase64 ( string [ , options ] )` and `setFromHex ( string )`): the options `alphabet` (`base64` or `base64url`), `lastChunkHandling` (`loose`, `strict` or `stop-before-partial`) and `omitPadding`; FromBase64 and FromHex decode into a list of bytes and report a read count and an error; the `set*` methods write as many bytes as fit and answer `{ read, written }`; every illegal character, a wrong padding and a `lastChunkHandling` violation is a `SyntaxError`, a bad option a `TypeError`.

Measured by the decomposition on `ce8b09cb`: none of the six exists. The list of this story, `docs/plan/slice-13/story-uint8-array-base64-and-hex.cases.txt`, holds the 53 cases of `built-ins/Uint8Array/` (`fromBase64` 9, `fromHex` 7, `prototype/` 37: `toBase64`, `toHex`, `setFromBase64`, `setFromHex`, their detach and out-of-bounds cases).

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the typed array record of `story:typed-array-ground` (a `Uint8Array` receiver) and writes bytes with `write_bytes`.

## Change

Failing tests first: the test below and the part run fail on the base.

- `crates/swell/src/builtins/typed_array/base64.rs` (the stub is filled; the file is the only one of `builtins/typed_array/` that is not about `%TypedArray%`): `Base64Builtin { FromBase64, FromHex, ToBase64, ToHex, SetFromBase64, SetFromHex }`, `Agent::run_base64_builtin`, and `install(agent, uint8_array_constructor, uint8_array_prototype)` defining the two statics on `%Uint8Array%` and the four methods on `%Uint8Array.prototype%` in this order (the ground story calls it last, after the other installs, with the two objects of `Intrinsic::TypedArrayConstructor(ElementType::Uint8)` and its prototype). Decision carried here: the decoder runs over the String's code units one at a time with one step per unit, the byte list is charged before it is made at the upper bound `len / 4 * 3 + 3` and `toBase64` and `toHex` charge their result String before they build it, so an input of the size of the budget ends in a `RangeError` or in the budget and never in an overflow or an abort. The options object is read in the order of the clause (`alphabet`, then `lastChunkHandling`, then `omitPadding`), each with `Get` once.
- The steps: every element the methods of this story visit charges one step before it is read (decision 3), holes of a shrunk buffer included, so a typed array of 2^22 elements under a small budget ends in `Terminated(StepBudget)` and not in a long loop; a list the story keeps is charged by its capacity before it grows. A call that reaches the user (a callback, a comparator, a `valueOf`, a species constructor) can detach or resize the buffer: the length is read again and the out-of-bounds check made again after each such call, as the clause says, so no index is read past the buffer (`read_bytes` answers `None`, never a panic).
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the places of this story (`Uint8Array.fromBase64`, `fromHex` and `Uint8Array.prototype.toBase64`, `toHex`, `setFromBase64`, `setFromHex`), where the walk puts them, between the places of the `install` call before `base64::install` and those of the call after it in the order `story:typed-array-ground` fixes, and the two sizes of the partition test in `crates/swell/tests/builtins_symbol_values.rs` are written again for the unit's own tree; both files are generated, the coordinator regenerates them on the join, and a conflict in them takes either side.
- Shared files: none but the generated ones. The story writes `crates/swell/src/builtins/typed_array/base64.rs` whole: the stub of `story:typed-array-ground` (its empty `Base64Builtin` becomes the enum of this story and loses its `expect(dead_code)`; `run_base64_builtin` and `install` get their bodies). `builtins/typed_array/mod.rs`, `object/builtin_function.rs`, `object/mod.rs` and `realm/` are not edited: the variant, the forwarding arm and the call of `install` are already in place, and the contract operations (`validate_typed_array`, `typed_array_species_create`, `typed_array_create_from_constructor`, `typed_array_create_same_type`, `typed_array_element_get`, `typed_array_element_set`) are in `builtins/typed_array/create.rs`, read and not changed. A function two stories need is not shared: each writes its own copy in its own file, and the close of the slice names any duplicate left.
- Tests: one, `from_base64_of_a_long_string_ends_in_the_step_budget` (`Uint8Array.fromBase64("A".repeat(2 ** 22))` under a step budget of 2^20 ends in `Terminated(StepBudget)`), in `crates/swell/tests/uint8_array_base64.rs` (new, one line `mod uint8_array_base64;` in `crates/swell/tests/main.rs` by `sh taskfiles/test-main.sh write`), under 1.5 CPU seconds alone in both collection modes. Everything else is held by the test262 run of the list.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; every element loop charges a step per element and every allocation is charged before it is made; each builtin's module and comments cite its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the other stories of order 3 (every story of order 3 but this one); the files each writes are disjoint, as above. It needs `story:typed-array-ground` (and through it `story:array-buffer` and `story:float16-and-element-codecs`). `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/typed_array/base64.rs`, `crates/swell/tests/uint8_array_base64.rs` (new), `crates/swell/tests/main.rs` (generated, one line), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The test passes: `cargo nextest run --locked -p swell --test main -E 'test(/^uint8_array_base64::/)'` counts 1 (none on the base: the file is new). The runner passes every run, in every mode, of the 53 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-uint8-array-base64-and-hex docs/plan/slice-13/story-uint8-array-base64-and-hex.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-uint8-array-base64-and-hex.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), the same check over `docs/plan/slice-13/guard-arrays.cases.txt` prints no `regressed`, and `the_realm_places_file_equals_the_walk` passes. The part is run in pool jobs named `slot --timeout 30m`, split by directory if one job would pass 10 minutes. The cases that `docs/plan/slice-13/close-joint.cases.txt` holds for this story's directories are not on its list: the close checks them.

## Out of scope

The other methods and statics of `%TypedArray%` and its prototype, each in the story that owns its file; the cases of `docs/plan/slice-13/close-joint.cases.txt` (the close checks them, they read two stories); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).
