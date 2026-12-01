---
format: aep.planning-md/3
id: story:swell-num-bigint-powers-shifts-and-bits
kind: story
status: implemented
title: 'swell-num BigInt: exponentiation, shifts, two''s complement bitwise operations, asIntN and asUintN'
summary: pow.rs, shift.rs, bitwise.rs under crates/num/src/bigint/ with their cost and bit bounds; order 2; no case.
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:swell-num-bigint-core
scope:
- confidence: inferred
  path: crates/num/src/bigint.rs
- confidence: inferred
  path: crates/num/src/bigint/bitwise.rs
- confidence: inferred
  path: crates/num/src/bigint/pow.rs
- confidence: inferred
  path: crates/num/src/bigint/shift.rs
- confidence: inferred
  path: crates/num/tests/bigint_ops.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:12Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:13Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-28T19:00:49Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 12 brings `BigInt` (`epic:slice-12-bigint`; `docs/design/engine.md`, decision 6, "`BigInt`"). This story completes the arithmetic of `swell-num` that the operators and `BigInt.asIntN` and `asUintN` need, on top of `story:swell-num-bigint-core` (the type `BigInt`, add, sub, mul with Karatsuba, Knuth's division, text both ways, the Numbers, the cost and size functions, the counter of limb operations, `limbs_with_capacity` and the generator `crates/num/tests/support/pairs.rs`). It has no case of test262. It is in order 2, built at the same time as `story:bigint-values-and-literals`, with which it shares no file (that story writes no file of `crates/num/`). `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-constructor-and-prototype` depend on it.

Line numbers in this body are those of `f962c324`; every anchor is found by its name.

The clauses: `BigInt::exponentiate` (6.1.6.2.3), `BigInt::leftShift` (6.1.6.2.9), `BigInt::signedRightShift` (6.1.6.2.10; `BigInt::unsignedRightShift` is a `TypeError`, the engine's), `BigInt::bitwiseAND`, `bitwiseXOR`, `bitwiseOR` (6.1.6.2.18 to .20, through BigIntBitwiseOp, 6.1.6.2.17: the infinite two's complement of each operand), `BigInt::bitwiseNOT` (6.1.6.2.2: −x − 1), and the arithmetic of `BigInt.asIntN` and `BigInt.asUintN` (21.2.2.1 and .2: the value modulo 2^bits, then for `asIntN` minus 2^bits when it is at least 2^(bits − 1)).

## Domain relations

None beyond `story:swell-num-bigint-core`'s: the operations take and give `BigInt` values and hold nothing.

## Change

Failing tests first: the tests below are written before the code and fail to compile on the base of this story (the functions do not exist).

- `crates/num/src/bigint/pow.rs`, `crates/num/src/bigint/shift.rs` and `crates/num/src/bigint/bitwise.rs` (new), each with its `mod` line in `crates/num/src/bigint.rs` appended after the `mod` lines of `story:swell-num-bigint-core`:
  - `pow(&BigInt, &BigInt) -> Result<BigInt, Power>` with `Power::NegativeExponent` (the engine's `RangeError`), `0n ** 0n` = `1n`, a base of 0, 1 or −1 answered without a loop whatever the exponent, and otherwise left-to-right binary exponentiation over the exponent's bits with the multiplication of `story:swell-num-bigint-core`. `pow_bits(base, exponent) -> (u64, u64)` and `pow_cost(base, exponent) -> Cost` read the base's bit length and sign and the exponent's length:
    - for a base of 0, 1 or −1 they are small constants whatever the exponent's length: `pow_bits` is `(0, 1)` and `pow_cost` at most one limb operation, one result limb and no scratch (the parity of the exponent is read for −1, one limb);
    - for an absolute base of 2 or more, `pow_bits` is `((base_bits − 1) × e + 1, max(1, base_bits × e))` saturating, with `e` the exponent as a `u64` or `u64::MAX` when it is longer than 64 bits: at e = 0 it is `(1, 1)` (the result `1n` has 1 bit), at e = 1 it is `(base_bits, base_bits)` (the result is the base); lower ≤ length ≤ upper then holds at every exponent, checked by `bc` for the absolute bases 2 to 20 and the exponents 0 to 70 (1,349 pairs, none outside), where the form without `max(1, …)` gives (1, 0) at e = 0. `pow_cost` reads the base's length and `e` only: at e = 0 it is one limb operation, one result limb and no scratch (writing `1n`), at e = 1 it is the copy of the base (limb operations and result limbs the base's limbs, no scratch, no multiplication), and from e = 2 the sum of the `mul_cost` of the squarings and multiplications binary exponentiation performs for the operand lengths these bounds give, saturating; an exponent longer than 64 bits gives `u64::MAX` for both, so the engine refuses the power by its size before any cost is charged;
  - `shl(&BigInt, shift: &BigInt)` and `shr` (a negative shift shifts the other way; `shr` of a negative value rounds toward −∞, as 6.1.6.2.10's floor says: `−5n >> 1n` is `−3n`; a right shift by more than the bit length answers `0n` or `−1n` with no loop over the shift; a left shift of a non-zero value by a shift longer than 64 bits answers `Err(Alloc)` before it reserves anything, since its result cannot be addressed), `shift_bits` and `shift_cost` (a left shift of a non-zero value by `s` has `bit_len + s` bits, the shift read as a `u64` or as unbounded);
  - `and`, `or`, `xor`, `not` on the two's complement form, written limb by limb with the borrow of each negative operand's negation carried through the loop (no full complemented copy of an operand), `bitwise_bits` and `bitwise_cost` (the result is at most one limb longer than the longer operand);
  - `as_int_n(bits: u64, &BigInt)` and `as_uint_n(bits: u64, &BigInt)`, with `as_n_bits` and `as_n_cost` (`as_uint_n` of a negative value has `bits` bits: `asUintN(200, −1n)` is 2^200 − 1, so its result length comes from `bits`, not from the operand);
  - every buffer made by `limbs_with_capacity` (or `zeroed`) of `story:swell-num-bigint-core`, `Err(Alloc)` when it refuses, no `vec!`, `Vec::with_capacity` or growing `push`, no panic, as that story says; the counter of limb operations counts every loop here too.
- Tests, in `crates/num/tests/bigint_ops.rs` (new; a module of the crate's one test binary; it loads `support/pairs.rs` as `#[path = "support/pairs.rs"] mod pairs;` and does not change it), 11 tests, none on the base: `pow_agrees_with_repeated_multiplication` (bases −20 to 20 and three long ones, exponents 0 to 70; `0n ** 0n`, `(−1n) ** (2n ** 70n)` answered with no loop: the counter reads at most 4); `pow_bits_refuse_before_computing` (`2n ** (2n ** 40n)`: the lower bound is above 2^20, read before any call of `pow`, and a negative exponent is `Err`); `pow_bits_and_pow_cost_of_bases_0_1_and_minus_1_ignore_the_exponent_length` (an exponent of 65 bits, `2n ** 64n`, and one of 1,000 bits: for the bases 0, 1 and −1 `pow_bits` is `(0, 1)` and `pow_cost.limb_ops` at most 1; for the base 2 and the exponent of 65 bits both are `u64::MAX`); `shifts_agree_with_i128_for_both_signs` (values and shifts from −200 to 200, every result that fits compared with `i128`, the floor of negative right shifts); `a_left_shift_longer_than_64_bits_is_err_alloc` (`shl(1n, 2n ** 64n)` answers `Err(Alloc)` and the counter reads 0: nothing was reserved or computed); `bitwise_operations_agree_with_i128_twos_complement` (2,000 pairs of both signs from `support/pairs.rs`); `bitwise_operations_of_long_operands_of_mixed_sign` (operands of 1 to 40 limbs: each result compared bit by bit with a reference the test computes from the two's complement of each operand over the longer length plus one limb); `as_int_n_and_as_uint_n_agree_with_i128_for_bits_0_to_130`; `as_uint_n_of_a_negative_value_has_bits_bits` (`asUintN(200, −1n)` = 2^200 − 1, `asIntN(1, −1n)` = −1n, `asIntN(0, x)` = 0n); `costs_bound_the_counted_limb_operations` (as the test of the same name of `story:swell-num-bigint-core`, for the operations of this story: counted ≤ `limb_ops` ≤ 2 × counted + 64; and `pow_cost` equals the sum of the `mul_cost` its exponentiation performs, for the bases and exponents 2 to 70 of the first test, and the constant and the copy above at the exponents 0 and 1); `bit_bounds_enclose_the_result` (lower ≤ `bit_len()` ≤ upper of `pow_bits` for every base and exponent of `pow_agrees_with_repeated_multiplication`, the exponents 0 and 1 of every base of absolute value 2 or more among them, and for the bases 0, 1 and −1; of `shift_bits` for every value and shift of `shifts_agree_with_i128_for_both_signs`; of `bitwise_bits` for the 2,000 pairs of `bitwise_operations_agree_with_i128_twos_complement`; of `as_n_bits` for the values of `as_int_n_and_as_uint_n_agree_with_i128_for_bits_0_to_130` at every bits from 0 to 130).
- `crates/num/tests/main.rs` is generated and not in this story's scope: a unit that meets a conflict in it takes either side and runs `sh taskfiles/test-main.sh write`; the coordinator generates it again on the join.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. Each test of this story stays under 1.5 CPU seconds alone, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system). A product several tests share is made once inside one test or is a committed file, never in a `static`; no network request, no model call. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate. No `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; no Python in any tool, test or command; intermediate files in the scratch directory; `swell-num` stays `#![no_std]`.
- Size: about 950 lines (powers 170, shifts 150, the bitwise operations 250, `asIntN` and `asUintN` 100, tests 280): one unit.

## Requirements

No host requirement.

Writes: `crates/num/src/bigint/pow.rs`, `crates/num/src/bigint/shift.rs`, `crates/num/src/bigint/bitwise.rs` (new), `crates/num/src/bigint.rs` (three `mod` lines appended after those of `story:swell-num-bigint-core`, and the re-exports of the new functions if the type's methods are where the module puts them), `crates/num/tests/bigint_ops.rs` (new). Order 2, built at the same time as `story:bigint-values-and-literals`, which writes no file of `crates/num/` (it calls `swell_num::bigint` of `story:swell-num-bigint-core` as that story leaves it); the two stories share no file, generated files included. Depends on `story:swell-num-bigint-core` (its type, its multiplication and `mul_cost`, its counter, `limbs_with_capacity`, its cost form and `support/pairs.rs`). Not written: every file outside `crates/num/`, and in `crates/num/` every file `story:swell-num-bigint-core` wrote but the `mod` lines named (`crates/num/tests/support/pairs.rs` included).

## Acceptance

The 11 tests named in Change pass, run by the binaries of this change and not as a whole step, and the first command counts 11 tests under `bigint_ops::` (none on the base: the module is new) and the 16 of `bigint::`: `cargo nextest run --locked -p swell-num --test main -E 'test(/^bigint_ops::/) | test(/^bigint::/)'` and `cargo nextest run --locked -p swell-num --lib`, each exits 0. `slot task clippy`, `slot task forbid-unsafe-check`, `slot task libm-check` and `slot task nostd-build` exit 0; `sh taskfiles/test-main.sh check` exits 0; `test -n "$BASE" && git rev-parse --verify -q "$BASE^{commit}" >/dev/null && test -z "$(git log --no-merges --first-parent --format= --name-only "$BASE"..HEAD -- Cargo.lock '*/Cargo.toml' crates/num/src/nat.rs crates/num/tests/support)"` exits 0 (`BASE` is set to the commit the unit's branch was cut at; the command exits 1 when `BASE` is empty or names no commit, so an unset `BASE` cannot pass with nothing read; the unit's own commits only, so a merge of the wave branch does not change the reading); `git grep -nE 'vec!|Vec::with_capacity|\.push\(|\.extend|\.resize\(|try_reserve' -- crates/num/src/bigint/pow.rs crates/num/src/bigint/shift.rs crates/num/src/bigint/bitwise.rs` prints nothing. The report gives each test's measured CPU seconds and the sum of the CPU seconds of the 11 new tests; a test over 1.5 fails this acceptance.

## Out of scope

The operators of the language and their charges (`story:bigint-arithmetic-and-bitwise-operators`); `BigInt.asIntN` and `asUintN` as builtins, with `ToIndex` and the limit (`story:bigint-constructor-and-prototype`); anything outside `crates/num/`.

## As delivered

Delivered on `impl/bigpow` at `3fc50893` (base `64def947`; `3976bf9a` the work, `f671282f`
and `9c316258` two corrections, `3fc50893` the design's sentences of decision 6), after two
adversary passes (`review-result:adversary-bigpow-pass-1`,
`review-result:adversary-bigpow-pass-2`) and the coordinator's read
(`review-result:bigpow-coordinator-read`). Where the code differs from the text above, the
code holds, and the stories that build on it read this list:

- Files: `crates/num/src/bigint/{pow,shift,bitwise}.rs`; `crates/num/tests/bigint_ops.rs`
  (2,047 lines; the text above: about 280). `crates/num/src/bigint.rs` has the three `mod`
  lines where the formatter sorts them (the text above: appended after the core's), the
  re-exports and three bullets of its module doc. `crates/num/tests/bigint.rs` has the new
  files and cost functions in the two lists of
  `every_cost_function_is_held_by_the_cost_test`.
- Every operation takes the counter as its last argument, as the core's do:
  `x.pow(&e, c) -> Result<BigInt, Power>` with `Power::{NegativeExponent, Alloc}`;
  `x.shl(&s, c)` and `x.shr(&s, c) -> Result<BigInt, Alloc>`; `x.and(&y, c)`, `x.or(&y, c)`,
  `x.xor(&y, c)`, `x.not(c)`; `as_int_n(bits, &x, c)` and `as_uint_n(bits, &x, c) ->
  Result<BigInt, Alloc>`.
- Costs and bit bounds: `pow_cost(&base, &e)` and `pow_bits(&base, &e)` (both 0 for a
  negative exponent); `shift_cost(&x, &s, left)` and `shift_bits(&x, &s, left)` with `left`
  true for `<<`; `bitwise_cost(a_limbs, b_limbs)` (for `not`: `bitwise_cost(a_limbs, 0)`)
  and `bitwise_bits(Bitwise::{And, Or, Xor, Not}, a_bits, a_negative, b_bits, b_negative)`;
  `as_n_cost(bits, bit_len, negative, signed)` and `as_n_bits(bits, bit_len, negative,
  signed)`.
- A power multiplies untrimmed operands whose lengths the base's bit length b and the
  exponent decide alone (⌈b·k / 64⌉ limbs for base^k), in two buffers of the length of its
  last product, both reserved before the first limb operation: its count of limb
  operations equals `pow_cost`. A base of 0, 1 or −1 costs one limb operation whatever the
  exponent; an exponent longer than 64 bits with any other base is `Power::Alloc`. For a
  base of 2 the operands have about twice the limbs of the value and the result keeps about
  twice the room (`a_power_of_2_works_on_twice_the_limbs_of_its_value`).
- `pow`, `shl`, `shr` (a negative count is a left shift) and `as_uint_n` have no limit of
  their own and reserve what their arguments ask (`as_uint_n(2^32, −1n)`: 2^26 limbs): the
  caller compares the lower bound of `pow_bits`, `shift_bits` or `as_n_bits` with its limit
  and charges the cost before it calls. A left shift of a non-zero value by a count longer
  than 64 bits is `Err(Alloc)` before anything is reserved; a right shift by any count
  answers 0n or −1n without a loop over the count.
- A left shift counts the zero limbs written below the shifted value.
- `bitwise_bits`: a lower bound is a bound to refuse by, the fewest bits a result of these
  lengths can have, and not the result's length; the doc says per key (operation, signs,
  order of the bit lengths) whether both bounds are reached at every pair of lengths.
  Tightened beyond the text above where the result's length is fixed: `and` of two
  non-negative operands of equal bits; `and` of mixed signs whose negative operand has
  fewer bits; `xor` of two non-negative operands; `xor` of two negative operands of
  different bits; `xor` of mixed signs whose non-negative operand has more bits.
- Every operation tells the counter of every buffer it frees: run twice on one counter it
  peaks as once, and its peak equals the sum of its buffers.
- Tests: `bigint_ops::` 25 (the text above: 11); `swell-num --test main` 238. The
  acceptance's "the 16 of `bigint::`" are 60. The unit's operations are not in the core's
  three shared tests (the ends of `u64`, the peak as a sum, each bound reached):
  `bigint_ops.rs` holds each under the same or a like name.
- In the pinned draft BigIntBitwiseOp is 6.1.6.2.14 and the three operators .15 to .17
  (the text above: .17 and .18 to .20); the code cites anchors.
