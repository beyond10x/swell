---
format: aep.planning-md/3
id: story:float16-and-element-codecs
kind: story
status: draft
title: Float16 and the element codecs of the binary types in swell-num
summary: 4 cases; order 1; crates/num float16.rs and element.rs, Math.f16round.
relations:
- decomposes: epic:slice-13-binary-data
scope:
- confidence: cited
  path: crates/num/src/element.rs
- confidence: cited
  path: crates/num/src/float16.rs
- confidence: cited
  path: crates/num/src/lib.rs
- confidence: cited
  path: crates/num/tests/element_codecs.rs
- confidence: cited
  path: crates/swell/src/builtins/math.rs
revision: 3
---
## Context

Every typed array and DataView story reads and writes numbers in buffers. This story writes the pure part once, in `swell-num`, so that no story of the slice writes a conversion: the binary16 format (`Float16Array`, `DataView.prototype.getFloat16` and `setFloat16`, `Math.f16round`), the integer conversions of the element types (ToInt8, ToUint8, ToUint8Clamp, ToInt16, ToUint16, ToInt32, ToUint32, ToBigInt64, ToBigUint64: ECMA-262 7.1.6 to 7.1.15 and 23.2), and the raw byte encoding and decoding of RawBytesToNumeric and NumericToRawBytes (`#sec-rawbytestonumeric`, `#sec-numerictorawbytes`) for the twelve element types in either byte order.

Measured by the decomposition on `ce8b09cb`: `Math.f16round` does not exist and `swell-num` has no binary16. The list of this story, `docs/plan/slice-13/story-float16-and-element-codecs.cases.txt`, holds the 4 cases of `built-ins/Math/f16round/` that read nothing of binary data (`length`, `name`, `not-a-constructor`, `prop-desc`); the value cases of `f16round` read `Float16Array` and are on the list of `story:typed-array-ground`. Every typed array and DataView case of the slice needs this story; the pure functions have no test262 case of their own, so the story's own tests below hold them.

## Domain relations

- None new: functions on numbers and byte slices, no object and no heap record.

## Change

Failing tests first: the three tests below fail on the base (no module `float16`, no `element`).

- `crates/num/src/float16.rs` (new; `pub mod float16;` after `pub mod fmath;` in `crates/num/src/lib.rs`, the alphabetical place): `f64_to_f16_bits(f64) -> u16` rounds a binary64 to binary16 with ties to even in one rounding (not through binary32, which rounds twice), overflows to the infinities, flushes nothing (subnormals are kept), and answers the canonical quiet NaN `0x7e00`; `f16_bits_to_f64(u16) -> f64` is exact; `f16round(f64) -> f64` is their composition (`#sec-math.f16round`). No float method that calls a C library (`task libm-check` holds this); the work is on the bits of the `f64`.
- `crates/num/src/element.rs` (new; `pub mod element;` after `pub mod date_text;`): `ElementType { Int8, Uint8, Uint8Clamped, Int16, Uint16, Int32, Uint32, BigInt64, BigUint64, Float16, Float32, Float64 }` in the order of the table `#table-the-typedarray-constructors`, with `size() -> usize`, `name() -> &'static str` (`"Int8Array"` ...), `is_bigint() -> bool`; `to_element_number(ElementType, f64) -> ElementNumber` applying the type's conversion (modulo 2^n for the integers, round half to even and clamp for `Uint8Clamped`, NaN to 0 for every integer type); `encode_number(ElementType, f64, little_endian: bool, out: &mut [u8]) -> Option<()>` and `encode_bigint(ElementType, &BigInt, little_endian, out) -> Option<()>` (the value taken modulo 2^64 with `BigInt::as_int_n` or `as_uint_n`); `decode_number(ElementType, &[u8], little_endian) -> Option<f64>` and `decode_bigint(ElementType, &[u8], little_endian) -> Option<BigInt>`. A slice shorter than `size()` answers `None`, never a panic; the byte access uses `get` and `get_mut`. Float32 is `x as f32` (nearest, ties to even, overflow to infinity), Float16 is `f64_to_f16_bits`. A NaN is written as the canonical quiet NaN of its width.
- `crates/swell/src/builtins/math.rs`: `MathBuiltin::F16round` after `MathBuiltin::Fround` in the enum (line 71 on `ce8b09cb`), `("f16round", 1, MathBuiltin::F16round)` after the `("fround", 1, ...)` entry of `FUNCTIONS` (the array length 11 becomes 12), and the arm after `MathBuiltin::Fround => ...` (line 282): `swell_num::float16::f16round(self.to_number(x)?)`. `Math` is a group of part b of `run_builtin`; `builtin_function.rs` is not touched.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the one place `global.Math.f16round`, and the two sizes of the partition test in `crates/swell/tests/builtins_symbol_values.rs` are written again for the unit's own tree; both are generated, the coordinator regenerates them on the join, and a conflict in them takes either side.
- Tests, in `crates/num/tests/element_codecs.rs` (new; one line `mod element_codecs;` in `crates/num/tests/main.rs` by `sh taskfiles/test-main.sh write`), three, each under 1.5 CPU seconds alone: `every_binary16_pattern_round_trips_through_f64` (all 65,536 patterns; a NaN pattern comes back as a NaN), `f64_to_f16_rounds_at_the_boundaries_once` (the ties of 65519.99 and 65520, the smallest subnormal and its half, `2^-25`, a value that would round differently through binary32), and `each_element_type_encodes_and_decodes_in_both_byte_orders` (a value per type, the `Uint8Clamped` ties, `-1` into every unsigned type, `2^53` into `BigInt64`, a short slice answering `None`).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths only (the crate is `#![no_std]`); each function's comment cites its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 1, built at the same time as `story:array-buffer`; the two share no file (this story writes `crates/num` and `crates/swell/src/builtins/math.rs`, the other `crates/swell/src/object`, `builtins/array_buffer`, `builtins/typed_array` and `builtins/data_view` stubs, `realm`, `host`). `story:typed-array-ground` and `story:data-view-get-and-set` depend on it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/num/src/float16.rs` (new), `crates/num/src/element.rs` (new), `crates/num/src/lib.rs` (two `mod` lines), `crates/num/tests/element_codecs.rs` (new), `crates/num/tests/main.rs` (generated, one line), `crates/swell/src/builtins/math.rs` (the three places above), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The three tests pass: `cargo nextest run --locked -p swell-num --test main -E 'test(/^element_codecs::/)'` counts 3 (none on the base). The runner passes every run, in every mode, of the 4 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-f16 docs/plan/slice-13/story-float16-and-element-codecs.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-float16-and-element-codecs.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), and the same check over `docs/plan/slice-13/guard-numbers.cases.txt` prints no `regressed`. `slot task libm-check` exits 0.

## Out of scope

The typed array and DataView builtins that call the codecs (their stories); `Float16Array` itself (`story:typed-array-ground`); `DataView.prototype.getFloat16` (`story:data-view-get-and-set`); the design text (the coordinator's).
