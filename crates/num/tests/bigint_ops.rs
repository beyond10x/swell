//! The powers, shifts and bit operations of `swell_num::bigint`
//! (`story:swell-num-bigint-powers-shifts-and-bits`): `BigInt::exponentiate`
//! (`#sec-numeric-types-bigint-exponentiate`), `BigInt::leftShift` and `signedRightShift`
//! (`#sec-numeric-types-bigint-leftShift`, `#sec-numeric-types-bigint-signedRightShift`), the
//! bitwise operations on the infinite two's complement (`#sec-bigintbitwiseop`,
//! `#sec-numeric-types-bigint-bitwiseNOT`) and the arithmetic of `BigInt.asIntN` and
//! `BigInt.asUintN` (`#sec-bigint.asintn`, `#sec-bigint.asuintn`), with their costs and bit
//! bounds.
//!
//! The expected values come from `i128` arithmetic, from repeated multiplication with the core's
//! `mul`, and from a two's complement the test writes limb by limb. The operands come from
//! `support/pairs.rs`.

#![cfg(test)]

#[allow(clippy::duplicate_mod)]
#[path = "support/pairs.rs"]
mod pairs;

use std::collections::HashMap;

use pairs::{Lcg, from_i128, from_limbs, operand};
use swell_num::bigint::{
    self, Alloc, BigInt, Bitwise, Cost, Counter, Power, as_int_n, as_n_bits, as_n_cost, as_uint_n,
    bitwise_bits, bitwise_cost, mul_cost, pow_bits, pow_bits_of, pow_cost, pow_cost_with_steps,
    shift_bits, shift_bits_of, shift_cost, shift_cost_of,
};

const MAX: u64 = u64::MAX;

fn big(value: u64) -> BigInt {
    BigInt::from_u64(value).unwrap()
}

/// ±2^k.
fn pow2(k: u32, negative: bool) -> BigInt {
    let mut limbs = vec![0u64; k as usize / 64 + 1];
    *limbs.last_mut().unwrap() = 1 << (k % 64);
    from_limbs(&limbs, negative)
}

fn add(a: &BigInt, b: &BigInt) -> BigInt {
    a.add(b, &mut Counter::new()).unwrap()
}

fn mul(a: &BigInt, b: &BigInt) -> BigInt {
    a.mul(b, &mut Counter::new()).unwrap()
}

fn pow(x: &BigInt, e: &BigInt) -> BigInt {
    x.pow(e, &mut Counter::new()).unwrap()
}

fn from_u128(value: u128) -> BigInt {
    from_limbs(&[value as u64, (value >> 64) as u64], false)
}

fn to_i128(x: &BigInt) -> i128 {
    pairs::to_i128(x).unwrap()
}

fn bits_i128(v: i128) -> u32 {
    128 - v.unsigned_abs().leading_zeros()
}

fn limbs_of(x: &BigInt) -> u64 {
    x.limbs().len() as u64
}

/// The bases of the first test: −20 to 20 and three long ones (2, 7 and 30 limbs, the last at
/// or above the Karatsuba threshold).
fn bases() -> Vec<BigInt> {
    let mut lcg = Lcg::new(0xb16);
    let mut list: Vec<BigInt> = (-20..=20).map(from_i128).collect();
    list.push(operand(&mut lcg, 2, false));
    list.push(operand(&mut lcg, 7, true));
    list.push(operand(&mut lcg, 30, false));
    list
}

#[test]
fn pow_agrees_with_repeated_multiplication() {
    for base in bases() {
        let mut expected = big(1);
        for e in 0..=70u64 {
            assert_eq!(pow(&base, &big(e)), expected, "{base:?} ** {e}");
            expected = mul(&expected, &base);
        }
    }
    assert_eq!(pow(&BigInt::zero(), &BigInt::zero()), big(1), "0n ** 0n");
    // Bases 0, 1 and −1 are answered without a loop, whatever the exponent.
    let e70 = pow2(70, false);
    let odd = add(&e70, &big(1));
    for (base, e, expected) in [(-1, &e70, 1), (-1, &odd, -1), (0, &e70, 0), (1, &odd, 1)] {
        let mut c = Counter::new();
        let r = from_i128(base).pow(e, &mut c).unwrap();
        assert_eq!(r, from_i128(expected), "{base}n ** {e:?}");
        assert!(
            c.limb_ops() <= 4,
            "{base}n ** {e:?}: {} limb ops",
            c.limb_ops()
        );
    }
}

#[test]
fn pow_bits_refuse_before_computing() {
    let two = big(2);
    let e = pow2(40, false);
    let (lower, upper) = pow_bits(&two, &e);
    assert!(lower > 1 << 20, "lower bound {lower}");
    assert_eq!((lower, upper), ((1 << 40) + 1, 1 << 41));
    let cost = pow_cost(&two, &e);
    assert!(cost.result_limbs >= (1 << 41) / 64, "{cost:?}");
    // A negative exponent is the engine's RangeError, for every base.
    for base in [0i128, 1, -1, 2, -7] {
        let mut c = Counter::new();
        let negative = from_i128(-1);
        assert_eq!(
            from_i128(base).pow(&negative, &mut c),
            Err(Power::NegativeExponent),
            "{base}n ** -1n"
        );
        assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0));
        assert_eq!(pow_bits(&from_i128(base), &negative), (0, 0));
        assert_eq!(pow_cost(&from_i128(base), &negative), Cost::default());
    }
    // An exponent longer than 64 bits with a base of 2 or more: no result can be addressed.
    let mut c = Counter::new();
    assert_eq!(two.pow(&pow2(64, false), &mut c), Err(Power::Alloc));
    assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0));
}

#[test]
fn pow_bits_and_pow_cost_of_bases_0_1_and_minus_1_ignore_the_exponent_length() {
    let exponents = [
        pow2(64, false),
        add(&pow2(999, false), &big(1)),
        big(0),
        big(1),
        big(2),
        big(3),
    ];
    for base in [0i128, 1, -1] {
        let base = from_i128(base);
        for e in &exponents {
            assert_eq!(
                pow_bits(&base, e),
                (0, 1),
                "{base:?} ** {} bits",
                e.bit_len()
            );
            let cost = pow_cost(&base, e);
            assert!(cost.limb_ops <= 1, "{cost:?}");
            assert!(
                cost.result_limbs <= 1 && cost.scratch_limbs == 0,
                "{cost:?}"
            );
        }
    }
    let e65 = pow2(64, false);
    assert_eq!(e65.bit_len(), 65);
    assert_eq!(pow_bits(&big(2), &e65), (MAX, MAX));
    assert_eq!(
        pow_cost(&big(2), &e65),
        Cost {
            limb_ops: MAX,
            scratch_limbs: MAX,
            result_limbs: MAX
        }
    );
}

/// v shifted left by s (right for a negative s), when the result fits an `i128`.
fn shifted(v: i128, s: i64) -> Option<i128> {
    if s >= 0 {
        if v == 0 {
            Some(0)
        } else if bits_i128(v) as i64 + s <= 126 {
            Some(v << s)
        } else {
            None
        }
    } else {
        let r = -s;
        if r >= 127 {
            Some(if v < 0 { -1 } else { 0 })
        } else {
            Some(v >> r)
        }
    }
}

#[test]
fn shifts_agree_with_i128_for_both_signs() {
    for v in -200i128..=200 {
        let x = from_i128(v);
        for s in -200i64..=200 {
            let shift = from_i128(i128::from(s));
            for (left, r) in [
                (true, x.shl(&shift, &mut Counter::new()).unwrap()),
                (false, x.shr(&shift, &mut Counter::new()).unwrap()),
            ] {
                let by = if left { s } else { -s };
                match shifted(v, by) {
                    Some(expected) => assert_eq!(to_i128(&r), expected, "{v} shifted by {by}"),
                    None => assert_eq!(r, mul(&x, &pow2(by as u32, false)), "{v} << {by}"),
                }
            }
        }
    }
    let r = from_i128(-5).shr(&big(1), &mut Counter::new()).unwrap();
    assert_eq!(r, from_i128(-3), "-5n >> 1n");
}

#[test]
fn a_left_shift_longer_than_64_bits_is_err_alloc() {
    let long = pow2(64, false);
    let longer = add(&pow2(64, false), &big(5));
    for (x, shift, left) in [
        (big(1), &long, true),
        (from_i128(-1), &longer, true),
        (big(1), &long.neg(&mut Counter::new()).unwrap(), false),
    ] {
        let mut c = Counter::new();
        let r = if left {
            x.shl(shift, &mut c)
        } else {
            x.shr(shift, &mut c)
        };
        assert_eq!(r.err(), Some(Alloc), "{x:?} by {shift:?}");
        assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0), "nothing reserved");
        assert_eq!(shift_bits(&x, shift, left), (MAX, MAX));
        assert_eq!(
            shift_cost(&x, shift, left),
            Cost {
                limb_ops: MAX,
                scratch_limbs: MAX,
                result_limbs: MAX
            }
        );
    }
    // A zero shifted by any amount is zero; a right shift past the bit length is 0n or −1n with
    // no loop over the shift.
    assert_eq!(
        BigInt::zero().shl(&long, &mut Counter::new()),
        Ok(BigInt::zero())
    );
    for (v, expected) in [(5i128, 0i128), (-5, -1)] {
        let mut c = Counter::new();
        let r = from_i128(v).shr(&long, &mut c).unwrap();
        assert_eq!(r, from_i128(expected));
        assert!(c.limb_ops() <= 1);
    }
}

/// The pairs of the bitwise tests: 2,000 of `support/pairs.rs` and, so that each bound of
/// `bitwise_bits` is reached, small pairs at its edges.
fn bitwise_pairs() -> Vec<(i128, i128)> {
    let mut list: Vec<(i128, i128)> = pairs::i128_pairs(4, 2_000)
        .into_iter()
        .map(|(_, _, x, y)| (x, y))
        .collect();
    list.extend([
        (0, 0),
        (1, 2),
        (3, 3),
        (1, 1),
        (-2, 1),
        (1, -2),
        (-1, 5),
        (5, -1),
        (-1, -1),
        (-3, -2),
        (-1, 1),
        (1, -1),
        (-4, 0),
        (0, -4),
        (-4, 3),
        (3, -4),
        (-4, -3),
        (-2, -3),
        (-3, 1),
        (1, -3),
        (-1, -5),
        (-1, 0),
        (2, -3),
        (-1, 2),
        (-2, -2),
    ]);
    list
}

#[test]
fn bitwise_operations_agree_with_i128_twos_complement() {
    for (x, y) in bitwise_pairs() {
        let (a, b) = (from_i128(x), from_i128(y));
        let c = &mut Counter::new();
        assert_eq!(to_i128(&a.and(&b, c).unwrap()), x & y, "{x} & {y}");
        assert_eq!(to_i128(&a.or(&b, c).unwrap()), x | y, "{x} | {y}");
        assert_eq!(to_i128(&a.xor(&b, c).unwrap()), x ^ y, "{x} ^ {y}");
        assert_eq!(to_i128(&a.not(c).unwrap()), !x, "~{x}");
    }
}

/// The two's complement of `x` over `n` limbs.
fn twos(x: &BigInt, n: usize) -> Vec<u64> {
    let mut limbs = x.limbs().to_vec();
    limbs.resize(n, 0);
    if x.is_negative() {
        let mut carry = true;
        for limb in &mut limbs {
            let (sum, c) = (!*limb).overflowing_add(u64::from(carry));
            *limb = sum;
            carry = c;
        }
    }
    limbs
}

#[test]
fn bitwise_operations_of_long_operands_of_mixed_sign() {
    let mut lcg = Lcg::new(0xb17);
    for la in 1..=40usize {
        for lb in [1, la / 2 + 1, la, 40] {
            for (sa, sb) in [(false, false), (false, true), (true, false), (true, true)] {
                let x = operand(&mut lcg, la, sa);
                let y = operand(&mut lcg, lb, sb);
                let n = la.max(lb) + 1;
                let (tx, ty) = (twos(&x, n), twos(&y, n));
                let c = &mut Counter::new();
                for (name, r, op) in [
                    (
                        "and",
                        x.and(&y, c).unwrap(),
                        (|p, q| p & q) as fn(u64, u64) -> u64,
                    ),
                    ("or", x.or(&y, c).unwrap(), |p, q| p | q),
                    ("xor", x.xor(&y, c).unwrap(), |p, q| p ^ q),
                ] {
                    let expected: Vec<u64> = tx.iter().zip(&ty).map(|(&p, &q)| op(p, q)).collect();
                    assert_eq!(
                        twos(&r, n),
                        expected,
                        "{name} of {la} and {lb} limbs, {sa} {sb}"
                    );
                }
                let expected: Vec<u64> = tx.iter().map(|&p| !p).collect();
                assert_eq!(
                    twos(&x.not(c).unwrap(), n),
                    expected,
                    "not of {la} limbs, {sa}"
                );
            }
        }
    }
}

/// The values of the `asIntN` and `asUintN` tests: ±2^k and ±(2^k − 1) for k from 0 to 126,
/// −2^127, 2^127 − 1, and 150 values of `support/pairs.rs`.
fn as_n_values() -> Vec<i128> {
    let mut list = vec![0, i128::MIN, i128::MAX];
    for k in 0..=126u32 {
        let p = 1i128 << k;
        list.extend([p, -p, p - 1, 1 - p]);
    }
    list.extend(pairs::i128_pairs(5, 150).into_iter().map(|(_, _, x, _)| x));
    list
}

fn mask(n: u32) -> u128 {
    if n >= 128 {
        u128::MAX
    } else {
        (1u128 << n) - 1
    }
}

/// x modulo 2^n.
fn as_uint_reference(n: u32, x: i128) -> BigInt {
    if n <= 128 {
        from_u128(x as u128 & mask(n))
    } else if x >= 0 {
        from_i128(x)
    } else {
        add(&pow2(n, false), &from_i128(x))
    }
}

/// x modulo 2^n, less 2^n when it is at least 2^(n − 1).
fn as_int_reference(n: u32, x: i128) -> BigInt {
    if n == 0 {
        return BigInt::zero();
    }
    if n >= 128 {
        return from_i128(x);
    }
    let w = x as u128 & mask(n);
    if (w >> (n - 1)) & 1 == 0 {
        from_u128(w)
    } else if n == 127 {
        from_i128(w as i128 + i128::MIN)
    } else {
        from_i128(w as i128 - (1i128 << n))
    }
}

#[test]
fn as_int_n_and_as_uint_n_agree_with_i128_for_bits_0_to_130() {
    for x in as_n_values() {
        let value = from_i128(x);
        for n in 0..=130u32 {
            let c = &mut Counter::new();
            let signed = as_int_n(u64::from(n), &value, c).unwrap();
            assert_eq!(signed, as_int_reference(n, x), "asIntN({n}, {x})");
            let unsigned = as_uint_n(u64::from(n), &value, c).unwrap();
            assert_eq!(unsigned, as_uint_reference(n, x), "asUintN({n}, {x})");
        }
    }
}

#[test]
fn as_uint_n_of_a_negative_value_has_bits_bits() {
    let minus_one = from_i128(-1);
    let r = as_uint_n(200, &minus_one, &mut Counter::new()).unwrap();
    assert_eq!(
        r,
        from_limbs(&[MAX, MAX, MAX, 0xff], false),
        "asUintN(200, -1n)"
    );
    assert_eq!(r.bit_len(), 200);
    assert_eq!(as_n_bits(200, 1, true, false), (200, 200));
    assert_eq!(
        as_int_n(1, &minus_one, &mut Counter::new()),
        Ok(from_i128(-1))
    );
    for x in [
        big(0),
        big(1),
        minus_one.try_clone().unwrap(),
        pow2(100, false),
        pow2(100, true),
    ] {
        assert_eq!(as_int_n(0, &x, &mut Counter::new()), Ok(BigInt::zero()));
        assert_eq!(as_uint_n(0, &x, &mut Counter::new()), Ok(BigInt::zero()));
    }
    // The bound the engine compares with its limit before computing: 2^40 bits.
    assert_eq!(as_n_bits(1 << 40, 1, true, false), (1 << 40, 1 << 40));
    // 2^64 − 1 bits are 2^58 limbs: refused by the allocator, nothing told to the counter.
    let mut c = Counter::new();
    assert_eq!(as_uint_n(MAX, &minus_one, &mut c), Err(Alloc));
    assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0));
    // asIntN of a value shorter than the bits, and asUintN of a non-negative one, copy it.
    assert_eq!(
        as_int_n(MAX, &minus_one, &mut Counter::new()),
        Ok(from_i128(-1))
    );
    assert_eq!(as_uint_n(MAX, &big(5), &mut Counter::new()), Ok(big(5)));
}

/// One operation against its cost, as `tests/bigint.rs` checks those of the core: counted ≤
/// limb_ops ≤ 2 × counted + 64; peak ≤ scratch_limbs + result_limbs ≤ 2 × peak + 64; the
/// result's limbs and room within `result_limbs`.
fn assert_within(what: &str, counter: &Counter, cost: Cost, value: &BigInt) {
    let counted = counter.limb_ops();
    assert!(
        counted <= cost.limb_ops,
        "{what}: counted {counted} > cost {cost:?}"
    );
    assert!(
        cost.limb_ops <= 2 * counted + 64,
        "{what}: cost {cost:?} > 2 × counted {counted} + 64"
    );
    let peak = counter.peak_limbs();
    let held = cost.scratch_limbs + cost.result_limbs;
    assert!(peak <= held, "{what}: peak {peak} > {cost:?}");
    assert!(
        held <= 2 * peak + 64,
        "{what}: {cost:?} > 2 × peak {peak} + 64"
    );
    assert!(
        limbs_of(value) <= cost.result_limbs,
        "{what}: {value:?} > {cost:?}"
    );
    assert!(
        value.room() <= cost.result_limbs,
        "{what}: room {} > {cost:?}",
        value.room()
    );
}

/// [`assert_within`] of an operation of one buffer, the result's, which counts the limbs it
/// writes or reads: the counter is `limb_ops` (or `ops` where the operation stopped after one of
/// its two passes) and the peak `result_limbs`, so a charge left out of the count or of the
/// counter's limbs fails here even where the bounds above leave room for it.
fn assert_exact(what: &str, counter: &Counter, cost: Cost, value: &BigInt, ops: u64) {
    assert_within(what, counter, cost, value);
    assert_eq!(counter.limb_ops(), ops, "{what}: counted, against {cost:?}");
    assert_eq!(
        counter.peak_limbs(),
        cost.scratch_limbs + cost.result_limbs,
        "{what}: peak, against {cost:?}"
    );
}

/// The products left-to-right binary exponentiation of a base of `b` bits by `e` (≥ 2)
/// performs, written from the bits of `e`: a squaring for each bit below the top, then a
/// multiplication by the base where the bit is 1. Each operand of base^k has the limbs of the
/// upper bound b·k bits; `(x, y, square)`.
fn products(b: u64, e: u64) -> Vec<(u128, u128, bool)> {
    let n = |k: u128| (u128::from(b) * k).div_ceil(64);
    let digits = format!("{e:b}");
    let mut k = 1u128;
    let mut list = Vec::new();
    for digit in digits.chars().skip(1) {
        list.push((n(k), n(k), true));
        k *= 2;
        if digit == '1' {
            list.push((n(k), n(1), false));
            k += 1;
        }
    }
    list
}

fn sat(x: u128) -> u64 {
    u64::try_from(x).unwrap_or(MAX)
}

/// The cost the exponentiation's products add up to: the limb operations of each product's
/// `mul_cost`; the result the buffer of the last (and largest) product; and, besides it, the
/// second buffer of the two the products write in turn (when there are two products or more)
/// and the most scratch of one product.
fn cost_of_products(list: &[(u128, u128, bool)]) -> Cost {
    let largest = list.iter().map(|&(x, y, _)| x + y).max().unwrap();
    let (mut ops, mut scratch) = (0u64, 0u64);
    for &(x, y, _) in list {
        let cost = mul_cost(sat(x), sat(y));
        ops = ops.saturating_add(cost.limb_ops);
        scratch = scratch.max(cost.scratch_limbs);
    }
    let result = sat(largest);
    let other = if list.len() >= 2 { result } else { 0 };
    Cost {
        limb_ops: ops,
        scratch_limbs: other.saturating_add(scratch),
        result_limbs: result,
    }
}

/// The most steps a product of the core evaluates whose longer operand has L bits
/// (`tests/bigint.rs`, `product_steps`).
fn product_steps(l: u64) -> u64 {
    (0..=l)
        .map(|j| 1 + 5 * (l - j).saturating_sub(3).max(1))
        .sum()
}

fn bit_length(n: u64) -> u64 {
    u64::from(64 - n.leading_zeros())
}

#[test]
fn costs_bound_the_counted_limb_operations() {
    // Powers: each against its cost, which is the counter exactly for a base of 2 or more, and
    // equals the sum the products give.
    for base in bases() {
        let b = base.bit_len();
        for e in 0..=70u64 {
            let exponent = big(e);
            let mut c = Counter::new();
            let r = base.pow(&exponent, &mut c).unwrap();
            let cost = pow_cost(&base, &exponent);
            assert_within(&format!("{base:?} ** {e}"), &c, cost, &r);
            if b < 2 {
                continue;
            }
            let expected = match e {
                0 => Cost {
                    limb_ops: 1,
                    scratch_limbs: 0,
                    result_limbs: 1,
                },
                1 => Cost {
                    limb_ops: limbs_of(&base),
                    scratch_limbs: 0,
                    result_limbs: limbs_of(&base),
                },
                _ => cost_of_products(&products(b, e)),
            };
            assert_eq!(cost, expected, "pow_cost of {b} bits ** {e}");
            assert_eq!(c.limb_ops(), cost.limb_ops, "{b} bits ** {e}: counted");
            assert_eq!(
                c.peak_limbs(),
                cost.scratch_limbs + cost.result_limbs,
                "{b} bits ** {e}"
            );
        }
    }
    // The peak of a power, buffer by buffer: a base of 30 full limbs cubed squares it (30 × 30
    // into 60 limbs) and multiplies the square by it (60 × 30 into 90). Both buffers have the
    // 90 limbs of the last product, and beside them the scratch of the larger product.
    let mut limbs = operand(&mut Lcg::new(0xb18), 30, false).limbs().to_vec();
    *limbs.last_mut().unwrap() |= 1 << 63;
    let base = from_limbs(&limbs, false);
    let mut c = Counter::new();
    let _ = base.pow(&big(3), &mut c).unwrap();
    let scratch = mul_cost(30, 30)
        .scratch_limbs
        .max(mul_cost(60, 30).scratch_limbs);
    assert_eq!(
        c.peak_limbs(),
        90 + 90 + scratch,
        "the peak of a 30-limb base cubed"
    );
    // The steps of pow_cost: one, and one for each product with the steps of its mul_cost; at
    // most two products for each bit of the exponent below the top, each within the core's
    // bound of a product.
    for b in [2u64, 3, 64, 65, 1 << 20, 1 << 40, MAX] {
        for e in [2u64, 3, 70, 1 << 20, (1 << 40) + 1, (1 << 63) + 1, MAX] {
            let list = products(b, e);
            assert!(list.len() as u64 <= 2 * (bit_length(e) - 1));
            let mut expected = 1u64;
            for &(x, y, _) in &list {
                let mut steps = 0;
                let _ = bigint::mul_cost_with_steps(sat(x), sat(y), &mut steps);
                assert!(steps <= product_steps(bit_length(sat(x.max(y)))));
                expected += 1 + steps;
            }
            let mut steps = 0;
            let cost = pow_cost_with_steps(b, Some(e), &mut steps);
            assert_eq!(steps, expected, "pow_cost of {b} bits ** {e}: steps");
            assert_eq!(cost, cost_of_products(&list), "pow_cost of {b} bits ** {e}");
        }
    }
    // Shifts of operands of 0 to 12 limbs, both signs, both directions.
    let mut lcg = Lcg::new(0xb19);
    for la in 0..=12usize {
        for negative in [false, true] {
            let x = operand(&mut lcg, la, negative);
            let l = 64 * la as u64;
            for s in [
                0u64,
                1,
                63,
                64,
                65,
                127,
                200,
                l,
                l + 5,
                l.saturating_sub(3),
                1_000,
            ] {
                for left in [true, false] {
                    let shift = big(s);
                    let mut c = Counter::new();
                    let r = if left {
                        x.shl(&shift, &mut c).unwrap()
                    } else {
                        x.shr(&shift, &mut c).unwrap()
                    };
                    let what = format!("{x:?} shifted by {s}, left {left}");
                    let cost = shift_cost(&x, &shift, left);
                    assert_exact(&what, &c, cost, &r, cost.limb_ops);
                }
            }
        }
    }
    // The bitwise operations, and not, of 0 to 40 limbs.
    for la in [0usize, 1, 2, 5, 23, 24, 40] {
        for lb in [0usize, 1, 3, 24, 40] {
            for (sa, sb) in [(false, false), (false, true), (true, false), (true, true)] {
                let x = operand(&mut lcg, la, sa);
                let y = operand(&mut lcg, lb, sb);
                let cost = bitwise_cost(la as u64, lb as u64);
                for (name, run) in [
                    (
                        "and",
                        BigInt::and as fn(&BigInt, &BigInt, &mut Counter) -> Result<BigInt, Alloc>,
                    ),
                    ("or", BigInt::or),
                    ("xor", BigInt::xor),
                ] {
                    let mut c = Counter::new();
                    let r = run(&x, &y, &mut c).unwrap();
                    let what = format!("{name} of {la} and {lb} limbs");
                    assert_exact(&what, &c, cost, &r, cost.limb_ops);
                }
                let mut c = Counter::new();
                let r = x.not(&mut c).unwrap();
                let cost = bitwise_cost(la as u64, 0);
                assert_exact(&format!("not of {la} limbs"), &c, cost, &r, cost.limb_ops);
            }
        }
    }
    // asIntN and asUintN of 0 to 12 limbs at bits around the operand's length.
    for la in 0..=12usize {
        for negative in [false, true] {
            let x = operand(&mut lcg, la, negative);
            let a = x.bit_len();
            let l = 64 * la as u64;
            for n in [
                0u64,
                1,
                63,
                64,
                65,
                100,
                640,
                1_000,
                l,
                l + 1,
                l.saturating_sub(1),
                a,
            ] {
                for signed in [true, false] {
                    let mut c = Counter::new();
                    let r = if signed {
                        as_int_n(n, &x, &mut c).unwrap()
                    } else {
                        as_uint_n(n, &x, &mut c).unwrap()
                    };
                    let what = format!("as_n({n}, {la} limbs), signed {signed}");
                    let cost = as_n_cost(n, a, negative, signed);
                    // asIntN of a value of at least `n` bits negates the bits it read only
                    // for a negative result.
                    let one_pass = signed && a >= n && !r.is_negative();
                    let ops = if one_pass {
                        cost.limb_ops / 2
                    } else {
                        cost.limb_ops
                    };
                    assert_exact(&what, &c, cost, &r, ops);
                }
            }
        }
    }
    // At the ends of u64: no panic, and the counts saturate.
    let ends = [0u64, 1, 1 << 63, MAX];
    let mut failures = Vec::new();
    for &a in &ends {
        for &b in &ends {
            for flag in [false, true] {
                let probe = move || {
                    std::hint::black_box((
                        pow_bits_of(a, Some(b)),
                        pow_bits_of(a, None),
                        pow_cost_with_steps(a, Some(b), &mut 0),
                        pow_cost_with_steps(a, None, &mut 0),
                        shift_bits_of(a, flag, true, Some(b)),
                        shift_bits_of(a, flag, false, Some(b)),
                        shift_bits_of(a, flag, !flag, None),
                        shift_cost_of(a, flag, true, Some(b)),
                        shift_cost_of(a, flag, false, Some(b)),
                        shift_cost_of(a, flag, !flag, None),
                        bitwise_cost(a, b),
                        as_n_cost(a, b, flag, true),
                        as_n_cost(a, b, flag, false),
                        as_n_bits(a, b, flag, true),
                        as_n_bits(a, b, flag, false),
                    ));
                    for op in [Bitwise::And, Bitwise::Or, Bitwise::Xor, Bitwise::Not] {
                        std::hint::black_box(bitwise_bits(op, a, flag, b, !flag));
                    }
                };
                if std::panic::catch_unwind(probe).is_err() {
                    failures.push((a, b, flag));
                }
            }
        }
    }
    assert!(failures.is_empty(), "panicked at {failures:?}");
    assert_eq!(pow_cost_with_steps(MAX, Some(MAX), &mut 0).limb_ops, MAX);
    assert_eq!(
        pow_cost_with_steps(MAX, Some(MAX), &mut 0).result_limbs,
        MAX
    );
    assert_eq!(pow_cost_with_steps(2, Some(MAX), &mut 0).limb_ops, MAX);
    assert_eq!(shift_cost_of(MAX, false, true, Some(MAX)).result_limbs, MAX);
    assert_eq!(
        shift_cost_of(2, false, true, Some(MAX)).result_limbs,
        2 + MAX / 64 + 1
    );
    assert_eq!(bitwise_cost(MAX, MAX).limb_ops, MAX);
    assert_eq!(
        as_n_cost(MAX, 1, true, false).result_limbs,
        MAX.div_ceil(64)
    );
    assert_eq!(
        as_n_cost(MAX, MAX, false, true).limb_ops,
        2 * MAX.div_ceil(64)
    );
}

/// Each case of a bit function, by a name the test gives it, and whether a result reached its
/// lower and its upper bound.
#[derive(Default)]
struct Reached(HashMap<String, (bool, bool)>);

impl Reached {
    fn see(&mut self, case: String, bits: u64, (low, high): (u64, u64)) {
        assert!(
            low <= bits && bits <= high,
            "{case}: {bits} not in {low}..={high}"
        );
        let slot = self.0.entry(case).or_default();
        slot.0 |= bits == low;
        slot.1 |= bits == high;
    }

    fn assert_all(&self, cases: usize) {
        let mut missed: Vec<(&String, &(bool, bool))> = self
            .0
            .iter()
            .filter(|(_, flags)| !(flags.0 && flags.1))
            .collect();
        missed.sort();
        assert!(missed.is_empty(), "bounds no result reached: {missed:?}");
        assert_eq!(self.0.len(), cases, "cases: {:?}", self.0.keys());
    }
}

fn sign(x: &BigInt) -> &'static str {
    if x.is_negative() { "-" } else { "+" }
}

#[test]
fn bit_bounds_enclose_the_result() {
    let mut reached = Reached::default();
    // Powers.
    for base in bases() {
        let small = base.bit_len() < 2;
        for e in 0..=70u64 {
            let exponent = big(e);
            let r = pow(&base, &exponent);
            let case = if small { "pow of 0, 1, -1" } else { "pow" };
            reached.see(case.into(), r.bit_len(), pow_bits(&base, &exponent));
        }
    }
    // Shifts.
    for v in -200i128..=200 {
        let x = from_i128(v);
        for s in -200i64..=200 {
            let shift = from_i128(i128::from(s));
            for left in [true, false] {
                let r = if left {
                    x.shl(&shift, &mut Counter::new()).unwrap()
                } else {
                    x.shr(&shift, &mut Counter::new()).unwrap()
                };
                let to_left = left == (s >= 0);
                let case = match (x.is_zero(), to_left, x.is_negative()) {
                    (true, _, _) => "shift of 0".to_string(),
                    (false, true, _) => format!("left {}", sign(&x)),
                    (false, false, false) => "right +".to_string(),
                    (false, false, true) if s.unsigned_abs() >= x.bit_len() => {
                        "right - past".to_string()
                    }
                    (false, false, true) => "right -".to_string(),
                };
                reached.see(case, r.bit_len(), shift_bits(&x, &shift, left));
            }
        }
    }
    // The bitwise operations.
    for (x, y) in bitwise_pairs() {
        let (p, q) = (from_i128(x), from_i128(y));
        let (a, b) = (p.bit_len(), q.bit_len());
        let (pn, qn) = (p.is_negative(), q.is_negative());
        let c = &mut Counter::new();
        for (name, op, r) in [
            ("and", Bitwise::And, p.and(&q, c).unwrap()),
            ("or", Bitwise::Or, p.or(&q, c).unwrap()),
            ("xor", Bitwise::Xor, p.xor(&q, c).unwrap()),
        ] {
            let case = format!("{name} {}{}", sign(&p), sign(&q));
            reached.see(case, r.bit_len(), bitwise_bits(op, a, pn, b, qn));
        }
        let r = p.not(c).unwrap();
        let case = if p.is_zero() {
            "not 0".into()
        } else {
            format!("not {}", sign(&p))
        };
        reached.see(
            case,
            r.bit_len(),
            bitwise_bits(Bitwise::Not, a, pn, 0, false),
        );
    }
    // asIntN and asUintN.
    for x in as_n_values() {
        let value = from_i128(x);
        let a = value.bit_len();
        for n in 0..=130u64 {
            let order = match a.cmp(&n) {
                std::cmp::Ordering::Less => "a < n",
                std::cmp::Ordering::Equal => "a = n",
                std::cmp::Ordering::Greater => "a > n",
            };
            let zero = n == 0 || a == 0;
            let c = &mut Counter::new();
            let r = as_int_n(n, &value, c).unwrap();
            let case = if zero {
                "asIntN 0".into()
            } else {
                format!("asIntN {order}")
            };
            reached.see(
                case,
                r.bit_len(),
                as_n_bits(n, a, value.is_negative(), true),
            );
            let r = as_uint_n(n, &value, c).unwrap();
            let case = match (zero, value.is_negative()) {
                (true, _) => "asUintN 0".into(),
                (false, false) if a <= n => "asUintN + a <= n".into(),
                (false, false) => "asUintN + a > n".into(),
                (false, true) => format!("asUintN - {order}"),
            };
            reached.see(
                case,
                r.bit_len(),
                as_n_bits(n, a, value.is_negative(), false),
            );
        }
    }
    // 2 of powers, 6 of shifts, 15 of the bitwise operations and 10 of asIntN and asUintN.
    reached.assert_all(2 + 6 + 15 + 10);
    // At the ends of u64 the bounds saturate.
    assert_eq!(pow_bits_of(MAX, Some(MAX)), (MAX, MAX));
    assert_eq!(pow_bits_of(2, None), (MAX, MAX));
    assert_eq!(pow_bits_of(1 << 63, Some(2)), (MAX, MAX));
    assert_eq!(shift_bits_of(MAX, false, true, Some(1)), (MAX, MAX));
    assert_eq!(shift_bits_of(1, true, false, None), (1, 1));
    assert_eq!(shift_bits_of(1, false, false, None), (0, 0));
    assert_eq!(bitwise_bits(Bitwise::And, MAX, true, MAX, true), (MAX, MAX));
    assert_eq!(bitwise_bits(Bitwise::Not, MAX, false, 0, false), (MAX, MAX));
    assert_eq!(as_n_bits(MAX, 1, true, false), (MAX, MAX));
}
