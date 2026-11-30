---
format: aep.planning-md/3
id: story:float16-and-element-codecs
kind: story
status: active
title: Float16 and the element codecs of the binary types in swell-num
summary: 5 cases; order 1; crates/num float16.rs and element.rs, Math.f16round.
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
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:19Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:20Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

Every typed array and DataView story reads and writes numbers in buffers. This story writes the pure part once, in `swell-num`, so that no story of the slice writes a conversion: the binary16 format (`Float16Array`, `DataView.prototype.getFloat16` and `setFloat16`, `Math.f16round`), the integer conversions of the element types (ToInt8, ToUint8, ToUint8Clamp, ToInt16, ToUint16, ToInt32, ToUint32, ToBigInt64, ToBigUint64: ECMA-262 7.1.6 to 7.1.15 and 23.2), and the raw byte encoding and decoding of RawBytesToNumeric and NumericToRawBytes (`#sec-rawbytestonumeric`, `#sec-numerictorawbytes`) for the twelve element types in either byte order.

Measured by the decomposition on `ce8b09cb`: `Math.f16round` does not exist and `swell-num` has no binary16. The list of this story, `docs/plan/slice-13/story-float16-and-element-codecs.cases.txt`, holds the 5 cases of `built-ins/Math/f16round/` (`length`, `name`, `not-a-constructor`, `prop-desc` and `value-conversion`, which calls `f16round` on the values of `byteConversionValues.js` and reads no typed array); over the base run restricted to the part (the list and `guard-numbers.cases.txt`) the list's 10 runs fail. Every typed array and DataView case of the slice needs this story; the codecs have no test262 case of their own beyond `value-conversion`, so the story's own tests below hold them.

## Domain relations

- None new: functions on numbers and byte slices, no object and no heap record.

## Change

Failing tests first: the three tests below fail on the base (no module `float16`, no `element`).

- `crates/num/src/float16.rs` (new; `pub mod element;` and `pub mod float16;` after `pub mod date_text;` and before `pub mod fmath;` in `crates/num/src/lib.rs`, the alphabetical places): `f64_to_f16_bits(f64) -> u16` rounds a binary64 to binary16 with ties to even in one rounding (not through binary32, which rounds twice), overflows to the infinities, flushes nothing (subnormals are kept), and answers the canonical quiet NaN `0x7e00`; `f16_bits_to_f64(u16) -> f64` is exact; `f16round(f64) -> f64` is their composition (`#sec-math.f16round`). No float method that calls a C library (`task libm-check` holds this); the work is on the bits of the `f64`.
- `crates/num/src/element.rs` (new): `pub enum ElementType { Int8, Uint8, Uint8Clamped, Int16, Uint16, Int32, Uint32, BigInt64, BigUint64, Float16, Float32, Float64 }` in the order of the table `#table-the-typedarray-constructors`, with `size() -> usize`, `name() -> &'static str` (`"Int8Array"` ...), `is_bigint() -> bool`; `to_element_number(ElementType, f64) -> f64` applying the type's conversion to a Number type (modulo 2^n for the integers, so an integer-valued `f64`; round half to even and clamp for `Uint8Clamped`, NaN to 0 for every integer type), no type is defined for the answer; `encode_number(ElementType, f64, little_endian: bool, out: &mut [u8]) -> Option<()>`; `encode_bigint(ElementType, &BigInt, little_endian, out) -> Option<()>`, which reads the low 64 bits of the two's complement of the value straight from `BigInt::limbs()` and `is_negative()` (the first limb, negated with `wrapping_neg` when the value is negative), with no allocation and no `Counter` (`as_int_n` and `as_uint_n` of `crate::bigint::bitwise` are free functions that allocate through a `Counter` and are not used); `decode_number(ElementType, &[u8], little_endian) -> Option<f64>` and `decode_bigint_bits(ElementType, &[u8], little_endian) -> Option<u64>` (the raw 64 bits: the caller reads them as `u64` for `BigUint64` and as `i64` for `BigInt64`, and `swell` makes the BigInt with `Agent::new_bigint`, which is charged; the library makes no BigInt). The `Uint8Clamped` rounding is integer arithmetic on the exponent and mantissa bits of the `f64` (no `round`, `floor` or `trunc` of `core`, which this target lacks): the kept part and the dropped bits decide the tie by the lowest kept bit. The element helpers charge no step and no memory: they are pure functions of their arguments, and the caller's loop and the internal methods of the typed array charge. A slice shorter than `size()` answers `None`, never a panic; the byte access uses `get` and `get_mut`. Float32 is `x as f32` (nearest, ties to even, overflow to infinity), Float16 is `f64_to_f16_bits`. A NaN is written as the canonical quiet NaN of its width. Every item is `pub`, as in the other modules of the crate.
- `crates/swell/src/builtins/math.rs`: `MathBuiltin::F16round` after `MathBuiltin::Fround` in the enum (line 71 on `ce8b09cb`), `("f16round", 1, MathBuiltin::F16round)` after the `("fround", 1, ...)` entry of `FUNCTIONS` (the array length 11 becomes 12), and the arm after `MathBuiltin::Fround => ...` (line 282): `swell_num::float16::f16round(self.to_number(x)?)`. `Math` is a group of part b of `run_builtin`; `builtin_function.rs` is not touched.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the one place `global.Math.f16round`, and the two sizes of the partition test in `crates/swell/tests/builtins_symbol_values.rs` are written again for the unit's own tree; both files and the `main.rs` of each crate are generated and are written again at every merge of the wave (`task realm-places-expected`, the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick.
- Tests, in `crates/num/tests/element_codecs.rs` (new; one line `mod element_codecs;` in `crates/num/tests/main.rs` by `sh taskfiles/test-main.sh write`), three, each under 1.5 CPU seconds alone: `every_binary16_pattern_round_trips_through_f64` (all 65,536 patterns; a NaN pattern comes back as a NaN), `f64_to_f16_rounds_at_the_boundaries_once` (the ties of 65519.99 and 65520, the smallest subnormal and its half, `2^-25`, a value that would round differently through binary32), and `each_element_type_encodes_and_decodes_in_both_byte_orders` (a value per type, the `Uint8Clamped` ties, `-1` into every unsigned type, `2^53` into `BigInt64`, a short slice answering `None`).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths only (the crate is `#![no_std]`); each function's comment cites its clause; a test at most 60 s (a new test at most 1.5 CPU seconds), the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 1, built at the same time as `story:array-buffer`; the two share no file (this story writes `crates/num` and `crates/swell/src/builtins/math.rs`, the other `crates/swell/src/object`, `builtins/array_buffer`, `builtins/typed_array` and `builtins/data_view` stubs, `realm`, `host`). `story:typed-array-ground` and `story:data-view-get-and-set` depend on it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/num/src/float16.rs` (new), `crates/num/src/element.rs` (new), `crates/num/src/lib.rs` (two `mod` lines), `crates/num/tests/element_codecs.rs` (new), `crates/num/tests/main.rs` (generated, one line), `crates/swell/src/builtins/math.rs` (the three places above), `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The three tests pass: `cargo nextest run --locked -p swell-num --test main -E 'test(/^element_codecs::/)'` counts 3 (none on the base: the file is new). `slot task libm-check` and `slot task clippy` exit 0. `the_realm_places_file_equals_the_walk` passes.

The runner passes every run, in every mode, of the 5 cases of the list, with `guard-numbers.cases.txt` as the part's other cases (739 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-float16-and-element-codecs.cases.txt docs/plan/slice-13/guard-numbers.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 10 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 744 bound 744 B 739 F 5 R 0` and no line `failing`, `regressed` or `missing`, and exits 0.

## Out of scope

The typed array and DataView builtins that call the codecs (their stories); `Float16Array` itself (`story:typed-array-ground`); `DataView.prototype.getFloat16` (`story:data-view-get-and-set`); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `float16` (`impl/float16`, two commits `dfe3876a`
and `b4d2bfca` on the base `46146a3f`), read by one adversary pass and by the
coordinator.

- `swell_num::float16`: `f64_to_f16_bits` (one rounding, ties to even, every NaN to
  `0x7e00`), `f16_bits_to_f64` (exact), `f16round`. `swell_num::element`: `ElementType`
  with the twelve element types and `to_element_number`, `encode_number`,
  `encode_bigint`, `decode_number`, `decode_bigint_bits` in either byte order. The
  functions are pure, charge no step and allocate nothing.
- `Math.f16round` is in the realm (`global.Math.f16round`, length 1).
- `decode_bigint_bits` answers `Option<u64>`; the caller casts to `i64` for `BigInt64`.
  `to_element_number` answers the Number unchanged for the two BigInt types.
- `decode_number` keeps the payload and the sign of a NaN's bytes. The typed-array
  stories carry the test that `Object.is`, a Set, `includes` and a Map key treat such a
  value as NaN.
- Tests: `crates/num/tests/element_codecs.rs` (13 tests, ten of them from the pass,
  against oracles that share no code with the modules), three language scripts
  (`math-f16round-values.js`, `math-f16round-shape.js`,
  `math-f16round-conversion-throws.js`), and `f16round` in the two tables of
  `crates/swell/tests/builtins_math.rs` (12 functions, 768 calls). `swell-num` runs 251
  tests.
- The part run of the story: `passed 744 bound 744 B 739 F 5 R 0`.
