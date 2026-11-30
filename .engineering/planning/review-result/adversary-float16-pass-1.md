---
format: aep.planning-md/3
id: review-result:adversary-float16-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit float16: no defect; two notes; three mutants only the pass''s cases fail; corrected'
relations:
- reviews: story:float16-and-element-codecs
revision: 1
---
Adversary pass 1 on the unit float16 of wave big-4, on impl/float16 at dfe3876a (before the correction b4d2bfca), 2026-11-30.
The adversary's own report follows as it was given.

unit: float16 (story float16-and-element-codecs), branch `impl/float16`, head `dfe3876a`, base `46146a3f`
verdict: nothing found (no defect in the unit; two notes below)
cases: executed 241→251 in `swell-num --test main` (the 3 unit tests plus 238 older ones, then plus my 10); `swell` `language_scripts_answer_*` is 47 parts that now hold my 7 scripts; red 0
origin: introduced 0 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/float16/adversary-1/` (logs, `append.rs`, `mutants.sh`, `m2head.sh`, `m2tail.sh`, `mutate.pl`, `values.js.keep`)
needs-coordinator: none

## 1. Diff stat

```
 crates/num/tests/element_codecs.rs | 667 +++++++++++++++++++++++++++++++++++++
 1 file changed, 667 insertions(+)
```

- No implementation file is in the diff.
- Seven untracked `crates/swell/tests/language/adversary_f16round_*.js` files are also mine.
- I planted every mutant through a script run in the pool. It restored `float16.rs` and `element.rs` itself at the end. The final `git status` shows only my cases.
- I removed my two helper scripts from the tree.
- No unit line was edited: 0 deleted lines in `element_codecs.rs`.

## 2. Cases added

All are green now. I wrote them to fail on a defect, and the mutants below show they do.

`crates/num/tests/element_codecs.rs`, each under 1 s (slowest 0.85 s, `adversary_integer_types_truncate_mod_2_64_against_i128`):
- `adversary_f16_every_midpoint_and_its_neighbours`
  - All 31,744 positive patterns, both signs. The value rounds to itself, the midpoint to the even pattern, `next_up` to the upper and `next_down` to the lower.
  - The oracle is exact integer units of 2^-24.
- `adversary_f16_edges_and_nan_payloads`
  - ±0, 2^-24, 2^-25 and its neighbours, 2^-14 and the value below it, 65504, 65520 and its neighbours, 65536, `f64::MAX`, the infinities.
  - About 4,000 binary64 subnormals sampled, both signs.
  - NaN with about 2,000 random payloads and every single-bit payload, both signs, all giving `0x7e00`.
- `adversary_f16_double_rounding_trap_and_random_against_oracle`
  - Every midpoint plus or minus 1 to 2^28-1 binary64 units, which is under half a binary32 unit. The generator makes more than 10,000 values that binary32 would round to the midpoint.
  - 300,000 random values (random bits, and magnitudes from 2^-30 to 2^17) against a table-search oracle that shares no code with the unit.
- `adversary_f16_decode_every_pattern_from_integers`: all 65,536 patterns, bit-exact, including the sign of -0; every NaN pattern gives a NaN.
- `adversary_integer_types_truncate_mod_2_64_against_i128`
  - The six integer types, about 12,600 inputs: every power of two from 2^-1074 to 2^1023 with its neighbours, both signs, plus the listed values and 20,000 random ones.
  - Checked through `to_element_number`, `encode_number` in both byte orders, and `decode_number`. The answer is never -0.
- `adversary_uint8_clamped_ties_and_edges`: all k+0.5 for k in 0 to 254 with neighbours, the listed edges, and 50,000 random values against an oracle that uses a floor and an exact remainder.
- `adversary_float32_and_float64_encoding`: the f32 tie to infinity, subnormals and their ties, NaN payloads and signs for Float16/32/64 in both byte orders, and Float64 on every input.
- `adversary_float_nan_patterns_read_back_as_nan_with_their_bits`: reading Float32 and Float64 NaN patterns keeps the sign and the Float64 payload.
- `adversary_bigint_low_64_bits_against_i128_and_limbs`
  - The values from the brief, against `i128`.
  - The limb type is `u64`. BigInt64 and BigUint64 write the same bytes, and `decode_bigint_bits` reads them back.
  - 2^200+7 and its negative, -2^200, and a negative zero.
- `adversary_byte_order_lengths_and_no_panic`: all 12 types, little endian equals big endian reversed, size-1 writes nothing, size+3 leaves 3 bytes, the empty slice, and 20,000 random `f64` through every function.

`crates/swell/tests/language/` (both modes), `adversary_f16round_{shape,values,valueof_once,bigint_throws,symbol_throws,valueof_bigint_throws,not_a_constructor}.js`:
- They cover `length`, `name`, the descriptor, the place after `fround` and `Object.keys(Math)`.
- They also cover the argument edge cases and the values from the brief (`1.337`, `5e-324`, `65519.99999999999`, `65520`, `2**-25`, `2**-25*1.0000000000000002`, and others).
- The remaining checks are `valueOf` called once, the second argument not converted, BigInt and Symbol throwing TypeError, and not being a constructor.
- To prove they run and can fail, I changed one expected string, which gave `part_8` FAILED (exit 100). I then restored it.

## 3. Runs

All from the worktree through the pool, after the cases existed.

- Language scripts: `cargo nextest run --locked -p swell --test main -E 'test(/language_scripts_answer/)'` gave `47 tests run: 47 passed` (exit 0).
- `cargo nextest run --locked -p swell-num --test main` gave `251 tests run: 251 passed` (exit 0, 42.8 s step).
- `cargo nextest run --locked -p swell -E 'test(/^builtins_math::/) | test(/^math_platform::/) | test(/^builtins_symbol_values::/)'` gave `61 tests run: 60 passed, 1 failed` (exit 100).
  - The one failure is the known `builtins_math::math_has_exactly_the_own_keys_of_its_tables_in_order`.
  - `the_exact_functions_over_a_table_of_64_inputs` passes on this tree, so it is not red as the unit says. It loops over the test file's own 11-row `FUNCTIONS` table and never calls `Math.f16round`. The unit's `builtins_math.patch` would make it call it, 768 calls.
  - The patch's `f16round` oracle works by scaling and shares no code with the unit.
- `cargo nextest run --locked -p swell-test262` gave `87 tests run: 87 passed` (exit 0).
- `slot --timeout 30m task libm-check` gave `libm-check: no forbidden call under 256 file(s)` (exit 0).
- `cargo clippy --locked -p swell-num --all-targets -- -D warnings`
  - It first failed on two lints in my own cases: `manual_is_multiple_of` and identical `if` blocks. I fixed them.
  - It now exits 0, so the unit's files are clean under `unwrap_used`, `expect_used`, `panic` and `indexing_slicing`.
- `cargo fmt -p swell-num --check`: I formatted only my appended part; it now prints clean.
- Mutants:
  - Round 1: 33 mutants, 5 survived.
  - Round 2: 13 mutants, 3 survived.
  - All 8 survivors are equivalent mutants:
    - `shift > 54`: a shift of 54 already gives 0.
    - the guard `>= 64`: same reason.
    - `exponent > -14` in the shift test: both arms give 42.
    - `exponent > 52`: a shift by 0 either way.
    - `0..115` and `0..84`: bits above bit 31 are never read by the six types.
    - `x >= 254.9`: 254.9 and above rounds to 255 anyway.
    - `x < 0.0` in the clamp: ±0 returns 0 later.
  - Every other mutant was killed. Of the brief's list, killed by adversary cases but not by the unit's tests:
    - `exponent > 15` made `>= 15` is killed by the unit's tests too.
    - Guard removed (`if false`): panics. Killed by my cases only.
    - Subnormal sign lost in the tiny branch (`return 0` at `shift >= 54`): killed by my cases only.
    - `0..116` made `0..64` is killed by my cases only.
    - Both `Uint8Clamped` mutants and `F32_NAN`/`F64_NAN` are killed by the unit's tests too.
    - Ties to odd, and `ties-down`: `ties-down` is also killed by the unit's boundary test.

## 4. Findings

**Note 1.** `decode_number`: `element.rs:247` and `:248` answer a NaN with the payload and sign of the bytes. They do not canonicalise it.
- Why it is safe today:
  - `swell/src/ops/testing.rs:37` and `:130` (`number_same_value`, `same_value_zero`) test `is_nan` first. This covers `Object.is`, `includes`, `indexOf` and `switch`.
  - The Map/Set key at `swell/src/object/keyed_entries.rs:139-141` canonicalises NaN (`CANONICAL_NAN`).
  - `to_string.rs:46` tests `is_nan` first.
  - `builtins/bigint.rs:179` reads the exponent after an `is_finite` check.
  - `compiler/src/lib.rs:599-605` keys constants by bits, but a literal cannot carry a payload.
- The only bit compare I found is `same_thrown` (`host/agent.rs:175`). It de-duplicates the diagnostic throw site, so two NaNs with different payloads are just two records.
- Script for later, once a typed array exists, should print true for each:
  ```js
  var a = new Float64Array(new Uint32Array([1, 0x7ff80000]).buffer); var b = new Float64Array(1); b[0] = NaN;
  [Object.is(a[0], b[0]), new Set([a[0], b[0]]).size === 1, [a[0]].includes(b[0]), new Map([[a[0], 1]]).get(NaN) === 1]
  ```
- `decode_number` need not canonicalise. A canonical NaN on read would only protect a future consumer that compares bits.
- Origin: introduced. Reached by: nothing today.

**Note 2.** The unit's report says `the_exact_functions_over_a_table_of_64_inputs` is red. On this tree it is green, and it does not exercise `Math.f16round` until the patch lands.
- Reached by: the unit's own text.
- Origin: introduced.

## 5. Attacked and could not break

- `f64_to_f16_bits` is exact against two oracles. The first is exact units, covering all 31,744 midpoints, ties, carries into the next binade, the subnormal range, 65520 and the NaN payloads. The second is a table search over 300,000 random values, with double-rounding values.
- `f16_bits_to_f64` matches an integer-built table for all 65,536 patterns.
- The six integer types, the clamped type, Float32 and Float64 encodes, both byte orders, short, long and empty slices, and the bigint low 64 bits all match their oracles. A random `f64` and a random slice give no panic.
- `Math.f16round` language behaviour: every value, throw and attribute check in section 2 passes in both modes. The partition `[184, 170]` is checked by the swell filter (`builtins_symbol_values` green).

## 6. Paths written outside the worktree

- `<scratch>/wave4/float16/adversary-1/` and the files named in the header.
- The pool's build-node mirror got a transient copy of the tree. The script restored both source files before the sync back, which reported `0 back`.

## Not attacked

- `task test-realm-sizes` and `task slow`, per the brief.
- The `collect-every-safe-point` mode: the unit's new code makes no allocation.
- The `builtins_math.patch` itself, beyond reading it.
- CPU timing beyond the nextest wall times above.

```findings
- file: crates/num/src/element.rs
  line: 247
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'decode_number passes a Float32 or Float64 NaN pattern through with its payload and sign, and no engine compare or hash reads the bits without making a NaN canonical first (number_same_value, same_value_zero and the Map/Set EntryKey::number test is_nan first), so no break is reachable today and canonicalising on read would only guard a future bit-comparing consumer.'
- file: crates/swell/tests/builtins_math.rs
  line: 813
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the unit report calls the_exact_functions_over_a_table_of_64_inputs red, but it loops over the test file own 11-row FUNCTIONS table, never calls Math.f16round and is green on this tree until builtins_math.patch lands.'
```
