---
format: aep.planning-md/3
id: review-result:float16-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit float16 after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:float16-and-element-codecs
revision: 1
---
Coordinator's read of the unit `float16` (`story:float16-and-element-codecs`, wave
big-4, slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. `swell-num` gains two modules of pure functions: `float16`
(`f64_to_f16_bits`, `f16_bits_to_f64`, `f16round`: binary16 with one rounding, ties to
even, the quiet NaN `0x7e00`) and `element` (`ElementType` and the codecs of the twelve
typed-array element types in either byte order: `to_element_number`, `encode_number`,
`encode_bigint`, `decode_number`, `decode_bigint_bits`). `Math.f16round` is added to the
realm (`global.Math.f16round`, length 1). Two commits on the base `46146a3f`: `dfe3876a`
(the modules, the function, three tests) and `b4d2bfca` (the correction, tests only).
12 files, 1,439 added lines, 362 of them under `crates/num/src` and
`crates/swell/src`.

Pass 1 (on `dfe3876a`): no defect.

- `f64_to_f16_bits` equals two oracles that share no code with it: exact units over all
  31,744 midpoints, the ties, the carries into the next binade, the subnormal range,
  65520 and the NaN patterns; and a table search over 300,000 random values.
  `f16_bits_to_f64` equals a table built from integers for all 65,536 patterns. The
  codecs equal their oracles in both byte orders, with short, long and empty slices.
- 46 mutants in two rounds: 8 pass every test and are equivalent (each named with its
  reason in the pass). Three fail only the pass's cases: the guard of a shift of 54 or
  more removed (a panic), the sign of a tiny subnormal lost, and the range `0..116` of
  the integer truncation cut to `0..64`.
- Note 1: `decode_number` answers a NaN with the payload and the sign of its bytes. No
  compare or hash of the engine reads the bits of a Number without testing for NaN
  first, so nothing is reachable today. The typed-array stories carry the pass's script
  as a test.
- Note 2: the unit's report called `the_exact_functions_over_a_table_of_64_inputs` red.
  It was green: its own table had no `f16round` row and it never called the function.
- Correction (`b4d2bfca`): the ten cases of the pass are the unit's
  (`crates/num/tests/element_codecs.rs`, 13 tests; `swell-num` runs 251 tests, 0
  failed); the seven language scripts of the pass are three; the two tables of
  `crates/swell/tests/builtins_math.rs` gain `f16round` (12 functions, 768 calls, with
  an oracle by scaling); each of the three mutants fails a test, shown once.

Read by the coordinator on `b4d2bfca`: the diff of the correction (tests only: no line
under `crates/num/src` or `crates/swell/src`), the commit's file list, the reports. The
slowest new test takes 0.65 CPU seconds.

The part run of the story on `dfe3876a`: `passed 744 bound 744 B 739 F 5 R 0`. Two older
tests were red in the lane of realm sizes at size 200, neither in this unit's files:
`bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge` and
`builtins_bigint_json_and_number::json_stringify_at_the_memory_budget`; another unit of
the wave repairs them. Not run by the coordinator: the gate and the full run. The sizes
line of the partition test and the realm places file are made again at the merge.
