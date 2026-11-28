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
                    None => assert_eq!(r, mul(&x, &pow2(by as u64, false)), "{v} << {by}"),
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
/// `bitwise_bits` is reached and checked at every small shape, every pair from −32 to 32.
fn bitwise_pairs() -> Vec<(i128, i128)> {
    let mut list: Vec<(i128, i128)> = pairs::i128_pairs(4, 2_000)
        .into_iter()
        .map(|(_, _, x, y)| (x, y))
        .collect();
    for x in -32i128..=32 {
        list.extend((-32i128..=32).map(|y| (x, y)));
    }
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
        add(&pow2(u64::from(n), false), &from_i128(x))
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

/// The order of a against b, for the keys of [`Reached`].
fn order(a: u64, b: u64) -> &'static str {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => "<",
        std::cmp::Ordering::Equal => "=",
        std::cmp::Ordering::Greater => ">",
    }
}

/// The bit bounds of powers and of `asIntN` and `asUintN` enclose each result, and each bound
/// is reached. The shifts and the bitwise operations have tests of their own:
/// `shift_bits_enclose_the_result` and `bitwise_bits_enclose_the_result`.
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
    // asIntN and asUintN, keyed by the order of the value's bits a and n.
    for x in as_n_values() {
        let value = from_i128(x);
        let a = value.bit_len();
        for n in 0..=130u64 {
            let zero = n == 0 || a == 0;
            let c = &mut Counter::new();
            let r = as_int_n(n, &value, c).unwrap();
            let case = if zero {
                "asIntN 0".into()
            } else {
                format!("asIntN a {} n", order(a, n))
            };
            let negative = value.is_negative();
            reached.see(case, r.bit_len(), as_n_bits(n, a, negative, true));
            let r = as_uint_n(n, &value, c).unwrap();
            let case = match (zero, negative) {
                (true, _) => "asUintN 0".into(),
                (false, false) if a <= n => "asUintN + a <= n".into(),
                (false, false) => "asUintN + a > n".into(),
                (false, true) => format!("asUintN - a {} n", order(a, n)),
            };
            reached.see(case, r.bit_len(), as_n_bits(n, a, negative, false));
        }
    }
    // 2 of powers and 10 of asIntN and asUintN.
    reached.assert_all(2 + 10);
}

/// The bit bounds of the shifts enclose each result, and each bound is reached, keyed by the
/// direction the shift takes, the value's sign and the shift s against the value's bit length a:
/// below, equal to and above it apart, as a negative value shifted right has the exact bounds
/// (1, 1) from s = a on.
#[test]
fn shift_bits_enclose_the_result() {
    let mut reached = Reached::default();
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
                let to_left = if left == (s >= 0) { "left" } else { "right" };
                let case = if x.is_zero() {
                    "shift of 0".to_string()
                } else {
                    let s_to_a = order(s.unsigned_abs(), x.bit_len());
                    format!("{to_left} {} s {s_to_a} a", sign(&x))
                };
                let bounds = shift_bits(&x, &shift, left);
                if x.is_negative() && left != (s >= 0) && s.unsigned_abs() >= x.bit_len() {
                    assert_eq!(bounds, (1, 1), "{v} >> {}", s.unsigned_abs());
                }
                reached.see(case, r.bit_len(), bounds);
            }
        }
    }
    // The value 0, and 2 directions × 2 signs × 3 orders of s and a.
    reached.assert_all(1 + 12);
}

/// The bit bounds of the bitwise operations enclose each result, and each bound is reached,
/// keyed by the operation, the signs and the order of the operands' bit lengths a and b (the
/// pair (0, 0) apart), over the pairs of the bitwise tests and every pair of [`carry_shapes`].
/// `bitwise_bits_hold_for_every_pair_of_values_of_up_to_9_bits` holds each (a, b).
#[test]
fn bitwise_bits_enclose_the_result() {
    let mut operands: Vec<(BigInt, BigInt)> = bitwise_pairs()
        .into_iter()
        .map(|(x, y)| (from_i128(x), from_i128(y)))
        .collect();
    let shapes = carry_shapes();
    for x in &shapes {
        for y in &shapes {
            operands.push((x.try_clone().unwrap(), y.try_clone().unwrap()));
        }
    }
    let mut reached = Reached::default();
    for (p, q) in &operands {
        let (a, b) = (p.bit_len(), q.bit_len());
        let (pn, qn) = (p.is_negative(), q.is_negative());
        let c = &mut Counter::new();
        for (name, op, r) in [
            ("and", Bitwise::And, p.and(q, c).unwrap()),
            ("or", Bitwise::Or, p.or(q, c).unwrap()),
            ("xor", Bitwise::Xor, p.xor(q, c).unwrap()),
        ] {
            // The pair (0, 0) is a key of its own: the key a = b is reached only by operands
            // that have bits, so a bound of a = b loosened to what 0 reaches stays unreached.
            let case = if a == 0 && b == 0 {
                format!("{name} 0 0")
            } else {
                format!("{name} {}{} a {} b", sign(p), sign(q), order(a, b))
            };
            reached.see(case, r.bit_len(), bitwise_bits(op, a, pn, b, qn));
        }
        let r = p.not(c).unwrap();
        let case = if p.is_zero() {
            "not 0".into()
        } else {
            format!("not {}", sign(p))
        };
        let bounds = bitwise_bits(Bitwise::Not, a, pn, 0, false);
        reached.see(case, r.bit_len(), bounds);
    }
    // 3 operations × 4 sign pairs × 3 orders of a and b, the 3 operations of (0, 0), and not of
    // 0, of a positive and of a negative value.
    reached.assert_all(3 * 4 * 3 + 3 + 3);
}

/// The most limbs an operation holds at once, read from a new counter, equals the sum of its
/// buffers, each written from the lengths and named by its buffer. The cost test holds the
/// two-sided bound beside it.
#[test]
fn the_peak_of_an_operation_is_the_sum_of_its_buffers() {
    let peak = |run: &mut dyn FnMut(&mut Counter)| {
        let mut c = Counter::new();
        run(&mut c);
        c.peak_limbs()
    };
    let mut lcg = Lcg::new(0xbea);
    // Powers of a base of 30 limbs with its top bit set: 1,920 bits, so base^k is held in
    // ⌈1920·k / 64⌉ = 30·k limbs.
    let mut limbs = operand(&mut lcg, 30, true).limbs().to_vec();
    *limbs.last_mut().unwrap() |= 1 << 63;
    let base = from_limbs(&limbs, true);
    let scratch = |x: u64, y: u64| mul_cost(x, y).scratch_limbs;
    for (e, buffers) in [
        // The power 0: the buffer of 1n.
        (0u64, 1),
        // The power 1: the copy of the base.
        (1, 30),
        // One product, 30 × 30: its buffer of 60 limbs and its scratch.
        (2, 60 + scratch(30, 30)),
        // Two products, 30 × 30 and 60 × 30: two buffers of the last one's 90 limbs and the
        // larger scratch.
        (3, 90 + 90 + scratch(30, 30).max(scratch(60, 30))),
        // Three products, 30 × 30, 60 × 60 and 120 × 30: two buffers of 150 limbs and the
        // largest scratch.
        (
            5,
            150 + 150 + scratch(30, 30).max(scratch(60, 60)).max(scratch(120, 30)),
        ),
    ] {
        let held = peak(&mut |c| {
            let _ = base.pow(&big(e), c).unwrap();
        });
        assert_eq!(held, buffers, "a base of 30 limbs to the power {e}");
    }
    // Bases 0, 1 and −1 to the power 3: 0n has no buffer, 1n and −1n one limb.
    for (b, buffers) in [(0i128, 0u64), (1, 1), (-1, 1)] {
        let held = peak(&mut |c| {
            let _ = from_i128(b).pow(&big(3), c).unwrap();
        });
        assert_eq!(held, buffers, "{b}n ** 3n");
    }
    // Shifts of 5 limbs by 130 bits (q = 2): a left shift writes 5 + 2 + 1 limbs; a right shift
    // of a non-negative value 5 − 2, of a negative one 5 − 2 + 1; by 1,000 bits, past the
    // value's limbs, nothing for a non-negative value and the limb of −1n for a negative one.
    for negative in [false, true] {
        let x = operand(&mut lcg, 5, negative);
        for (s, left, buffers) in [
            (130u64, true, 5 + 2 + 1),
            (130, false, if negative { 5 - 2 + 1 } else { 5 - 2 }),
            (1_000, false, u64::from(negative)),
        ] {
            let held = peak(&mut |c| {
                let shift = big(s);
                let _ = if left {
                    x.shl(&shift, c).unwrap()
                } else {
                    x.shr(&shift, c).unwrap()
                };
            });
            assert_eq!(held, buffers, "{x:?} shifted by {s}, left {left}");
        }
    }
    // The bitwise operations of 5 and 3 limbs: the result's buffer of 5 + 1 limbs; not of 5
    // limbs, 5 + 1.
    for (sa, sb) in [(false, true), (true, false), (true, true)] {
        let x = operand(&mut lcg, 5, sa);
        let y = operand(&mut lcg, 3, sb);
        for (name, run) in [
            ("and", BigInt::and as Binary),
            ("or", BigInt::or),
            ("xor", BigInt::xor),
        ] {
            let held = peak(&mut |c| {
                let _ = run(&x, &y, c).unwrap();
            });
            assert_eq!(held, 5 + 1, "{name} of 5 and 3 limbs, {sa} {sb}");
        }
        let held = peak(&mut |c| {
            let _ = x.not(c).unwrap();
        });
        assert_eq!(held, 5 + 1, "not of 5 limbs, {sa}");
    }
    // asIntN and asUintN of a value of 5 limbs: asIntN of 1,000 bits (more than the value's)
    // copies its 5 limbs, of 100 bits reads ⌈100 / 64⌉ = 2; asUintN of a non-negative value
    // keeps min(5, ⌈n / 64⌉) limbs, of a negative one ⌈n / 64⌉ (16 for 1,000 bits).
    for negative in [false, true] {
        let x = operand(&mut lcg, 5, negative);
        for (n, signed, buffers) in [
            (1_000u64, true, 5u64),
            (100, true, 2),
            (100, false, 2),
            (1_000, false, if negative { 16 } else { 5 }),
        ] {
            let held = peak(&mut |c| {
                let _ = if signed {
                    as_int_n(n, &x, c).unwrap()
                } else {
                    as_uint_n(n, &x, c).unwrap()
                };
            });
            assert_eq!(held, buffers, "as_n({n}, {x:?}), signed {signed}");
        }
    }
}

// The references from here on are written from the clauses and share no code with `pow.rs`,
// `shift.rs` or `bitwise.rs` (`twos` serves the tests above too): the two's complement is
// 2^(64·n) − |x| by a subtraction with borrow from zero, a shift is a product with 2^s and the
// floor of a quotient by 2^s, x modulo 2^n is a mask of |x| and a subtraction from 2^n, with the
// core's `add`, `sub`, `mul` and order.

/// ±2^k for any k.
fn pow2(k: u64, negative: bool) -> BigInt {
    let mut limbs = vec![0u64; (k / 64) as usize + 1];
    *limbs.last_mut().unwrap() = 1 << (k % 64);
    from_limbs(&limbs, negative)
}

/// ±(2^k − 1).
fn ones(k: u64, negative: bool) -> BigInt {
    let mut limbs = vec![MAX; k.div_ceil(64) as usize];
    if !k.is_multiple_of(64) {
        *limbs.last_mut().unwrap() = (1 << (k % 64)) - 1;
    }
    from_limbs(&limbs, negative)
}

fn sub(a: &BigInt, b: &BigInt) -> BigInt {
    a.sub(b, &mut Counter::new()).unwrap()
}

/// A result is trimmed and a zero is not negative.
fn assert_form(what: &str, r: &BigInt) {
    assert!(
        r.limbs().last().is_none_or(|&top| top != 0),
        "{what}: {r:?} untrimmed"
    );
    assert!(!(r.is_zero() && r.is_negative()), "{what}: negative zero");
}

/// Operands whose negation carries through limbs: for 1 to 3 limbs and both signs 2^(64k),
/// 2^(64k) − 1 (all ones), 2^(64k − 1), a value whose low k limbs are zero and a random one;
/// and the small values from −3 to 3.
fn carry_shapes() -> Vec<BigInt> {
    let mut lcg = Lcg::new(0xad5);
    let mut list: Vec<BigInt> = (-3i128..=3).map(from_i128).collect();
    for k in 1..=3u64 {
        for negative in [false, true] {
            list.push(pow2(64 * k, negative));
            list.push(ones(64 * k, negative));
            list.push(pow2(64 * k - 1, negative));
            let mut low_zero = vec![0u64; k as usize];
            low_zero.push(lcg.next() | 1);
            list.push(from_limbs(&low_zero, negative));
            list.push(operand(&mut lcg, k as usize, negative));
        }
    }
    list
}

/// 0 − `limbs` over their length, with a borrow: 2^(64·n) − v.
fn negate(limbs: &mut [u64]) {
    let mut borrow = 0u128;
    for limb in limbs {
        let v = u128::from(*limb) + borrow;
        *limb = ((1u128 << 64) - v) as u64;
        borrow = u128::from(v != 0);
    }
}

/// The two's complement of `x` over `n` limbs.
fn twos(x: &BigInt, n: usize) -> Vec<u64> {
    let mut out = vec![0u64; n];
    for (slot, &limb) in out.iter_mut().zip(x.limbs()) {
        *slot = limb;
    }
    if x.is_negative() {
        negate(&mut out);
    }
    out
}

/// The value of a two's complement of any number of limbs.
fn from_twos(t: &[u64]) -> BigInt {
    let negative = t.last().is_some_and(|&top| top >> 63 == 1);
    let mut limbs = t.to_vec();
    if negative {
        negate(&mut limbs);
    }
    from_limbs(&limbs, negative)
}

type Binary = fn(&BigInt, &BigInt, &mut Counter) -> Result<BigInt, Alloc>;
type Op = (&'static str, Bitwise, Binary, fn(u64, u64) -> u64);

#[test]
fn bitwise_operations_on_carry_shapes_agree_with_a_twos_complement_by_subtraction() {
    let shapes = carry_shapes();
    let minus_one = from_i128(-1);
    let ops: [Op; 3] = [
        ("and", Bitwise::And, BigInt::and, |p, q| p & q),
        ("or", Bitwise::Or, BigInt::or, |p, q| p | q),
        ("xor", Bitwise::Xor, BigInt::xor, |p, q| p ^ q),
    ];
    // Whether each bound is reached, by operation, signs and the order of the operands' bit
    // lengths, is read over these pairs in `bitwise_bits_enclose_the_result`.
    for x in &shapes {
        for y in &shapes {
            // One limb more than the result needs: the sign limb is read as well.
            let n = x.limbs().len().max(y.limbs().len()) + 2;
            let (tx, ty) = (twos(x, n), twos(y, n));
            for (name, op, run, f) in ops {
                let what = format!("{x:?} {name} {y:?}");
                let mut c = Counter::new();
                let r = run(x, y, &mut c).unwrap();
                let expected: Vec<u64> = tx.iter().zip(&ty).map(|(&p, &q)| f(p, q)).collect();
                assert_eq!(r, from_twos(&expected), "{what}");
                assert_form(&what, &r);
                let (low, high) = bitwise_bits(
                    op,
                    x.bit_len(),
                    x.is_negative(),
                    y.bit_len(),
                    y.is_negative(),
                );
                assert!(
                    low <= r.bit_len() && r.bit_len() <= high,
                    "{what}: {} bits not in {low}..={high}",
                    r.bit_len()
                );
                let cost = bitwise_cost(limbs_of(x), limbs_of(y));
                assert_exact(&what, &c, cost, &r, cost.limb_ops);
                // The sign limbs of a negative operand shorter than a non-negative one keep the
                // latter's top bit: the result has exactly its bits, and so do both bounds.
                let (a, b) = (x.bit_len(), y.bit_len());
                if name == "and" && x.is_negative() != y.is_negative() {
                    let (short, long) = if x.is_negative() { (a, b) } else { (b, a) };
                    if short < long {
                        assert_eq!(r.bit_len(), long, "{what}: exact bits");
                        assert_eq!((low, high), (long, long), "{what}: the bounds");
                    }
                }
            }
        }
        let what = format!("not {x:?}");
        let n = x.limbs().len() + 2;
        let mut c = Counter::new();
        let r = x.not(&mut c).unwrap();
        let expected: Vec<u64> = twos(x, n).iter().map(|&p| !p).collect();
        assert_eq!(r, from_twos(&expected), "{what}");
        assert_form(&what, &r);
        let cost = bitwise_cost(limbs_of(x), 0);
        assert_exact(&what, &c, cost, &r, cost.limb_ops);
        let (low, high) = bitwise_bits(Bitwise::Not, x.bit_len(), x.is_negative(), 0, false);
        assert!(low <= r.bit_len() && r.bit_len() <= high, "{what}");
        // The identities.
        let c = &mut Counter::new();
        assert_eq!(r, sub(&sub(&BigInt::zero(), x), &big(1)), "~x = -x - 1");
        assert_eq!(&x.and(&minus_one, c).unwrap(), x, "x & -1");
        assert_eq!(x.xor(x, c).unwrap(), BigInt::zero(), "x ^ x");
        assert_eq!(x.or(&r, c).unwrap(), minus_one, "x | ~x");
        assert_eq!(&r.not(c).unwrap(), x, "~~x");
    }
}

#[test]
fn shifts_of_long_values_agree_with_a_product_and_the_floor() {
    for x in carry_shapes() {
        let l = 64 * limbs_of(&x);
        let a = x.bit_len();
        let mut shifts = vec![0u64, 1, 63, 64, 65, 127, 128, 129, 191, 192];
        shifts.extend([l.saturating_sub(1), l, l + 1, l + 64, l + 128, l + 200, a]);
        shifts.extend([a.saturating_sub(1), a + 1]);
        for s in shifts {
            let p = pow2(s, false);
            let shift = big(s);
            let minus = shift.neg(&mut Counter::new()).unwrap();
            let what = format!("{x:?} << {s}");
            let mut c = Counter::new();
            let left = x.shl(&shift, &mut c).unwrap();
            assert_eq!(left, mul(&x, &p), "{what}");
            assert_form(&what, &left);
            let cost = shift_cost(&x, &shift, true);
            assert_exact(&what, &c, cost, &left, cost.limb_ops);
            let (low, high) = shift_bits(&x, &shift, true);
            assert!(low <= left.bit_len() && left.bit_len() <= high, "{what}");
            assert_eq!(
                x.shr(&minus, &mut Counter::new()).unwrap(),
                left,
                "{what} as >> -{s}"
            );
            let what = format!("{x:?} >> {s}");
            let mut c = Counter::new();
            let right = x.shr(&shift, &mut c).unwrap();
            // floor(x / 2^s): right × 2^s ≤ x < (right + 1) × 2^s.
            let below = mul(&right, &p);
            let above = mul(&add(&right, &big(1)), &p);
            assert!(below <= x && x < above, "{what} = {right:?}");
            assert_form(&what, &right);
            let cost = shift_cost(&x, &shift, false);
            assert_exact(&what, &c, cost, &right, cost.limb_ops);
            let (low, high) = shift_bits(&x, &shift, false);
            assert!(
                low <= right.bit_len() && right.bit_len() <= high,
                "{what}: {} bits not in {low}..={high}",
                right.bit_len()
            );
            if x.is_negative() && s >= a {
                // −⌈|x| / 2^s⌉ is −1n once s ≥ a: its bounds are exact.
                assert_eq!((low, high), (1, 1), "{what}: bounds");
            }
            assert_eq!(
                x.shl(&minus, &mut Counter::new()).unwrap(),
                right,
                "{what} as << -{s}"
            );
            assert_eq!(
                left.shr(&shift, &mut Counter::new()).unwrap(),
                x,
                "({x:?} << {s}) >> {s}"
            );
        }
    }
}

#[test]
fn huge_shifts_and_exponents_answer_without_a_loop_or_a_reservation() {
    let one_more = add(&pow2(64, false), &big(1));
    let huge = [
        big(MAX),
        big(MAX - 1),
        big(1 << 63),
        pow2(64, false),
        one_more.try_clone().unwrap(),
        pow2(1_000, false),
    ];
    let values = [
        BigInt::zero(),
        big(5),
        from_i128(-5),
        pow2(200, false),
        pow2(200, true),
        ones(192, true),
    ];
    for s in &huge {
        let minus = s.neg(&mut Counter::new()).unwrap();
        for x in &values {
            // (shift to the left?, call shl?, the shift)
            for (to_left, call_shl, shift) in [
                (true, true, s),
                (true, false, &minus),
                (false, false, s),
                (false, true, &minus),
            ] {
                let what = format!("{x:?} by {shift:?}, shl {call_shl}");
                let mut c = Counter::new();
                let r = if call_shl {
                    x.shl(shift, &mut c)
                } else {
                    x.shr(shift, &mut c)
                };
                if x.is_zero() {
                    assert_eq!(r, Ok(BigInt::zero()), "{what}");
                    assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0), "{what}");
                } else if to_left {
                    // The result has at least 2^63 bits: the allocator refuses it.
                    assert_eq!(r.err(), Some(Alloc), "{what}");
                    assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0), "{what}");
                    let (low, _) = shift_bits(x, shift, call_shl);
                    assert!(low >= 1 << 63, "{what}: lower bound {low}");
                } else {
                    let expected = from_i128(if x.is_negative() { -1 } else { 0 });
                    assert_eq!(r, Ok(expected), "{what}");
                    assert!(c.limb_ops() <= 1 && c.peak_limbs() <= 1, "{what}");
                }
            }
        }
    }
    // Exponents of 65 and 1,000 bits, even and odd, and negative exponents of every length.
    let exponents = [
        pow2(64, false),
        one_more,
        pow2(999, false),
        add(&pow2(999, false), &big(1)),
    ];
    for base in [0i128, 1, -1, 2, -2] {
        let base = from_i128(base);
        for e in &exponents {
            let what = format!("{base:?} ** {e:?}");
            let odd = e.limbs().first().is_some_and(|limb| limb & 1 == 1);
            let mut c = Counter::new();
            let r = base.pow(e, &mut c);
            if base.bit_len() >= 2 {
                assert_eq!(r, Err(Power::Alloc), "{what}");
                assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0), "{what}");
                assert_eq!(pow_bits(&base, e), (MAX, MAX), "{what}");
            } else {
                let expected = if base.is_zero() {
                    0
                } else if base.is_negative() && odd {
                    -1
                } else {
                    1
                };
                assert_eq!(r, Ok(from_i128(expected)), "{what}");
                assert!(c.limb_ops() <= 1 && c.peak_limbs() <= 1, "{what}");
            }
            for negative in [e.neg(&mut Counter::new()).unwrap(), from_i128(-1)] {
                let what = format!("{base:?} ** {negative:?}");
                let mut c = Counter::new();
                assert_eq!(
                    base.pow(&negative, &mut c),
                    Err(Power::NegativeExponent),
                    "{what}"
                );
                assert_eq!((c.limb_ops(), c.peak_limbs()), (0, 0), "{what}");
                assert_eq!(pow_bits(&base, &negative), (0, 0), "{what}");
                assert_eq!(pow_cost(&base, &negative), Cost::default(), "{what}");
            }
        }
    }
}

#[test]
fn powers_of_0_1_and_minus_1_count_their_limb_and_hold_their_buffer() {
    let exponents = [
        big(0),
        big(1),
        big(2),
        big(3),
        pow2(64, false),
        add(&pow2(999, false), &big(1)),
    ];
    for base in [0i128, 1, -1, 2, -7] {
        let base = from_i128(base);
        for e in &exponents {
            if base.bit_len() >= 2 && !e.is_zero() {
                continue;
            }
            let what = format!("{base:?} ** {e:?}");
            let mut c = Counter::new();
            let r = base.pow(e, &mut c).unwrap();
            let cost = pow_cost(&base, e);
            let one = Cost {
                limb_ops: 1,
                scratch_limbs: 0,
                result_limbs: 1,
            };
            assert_eq!(cost, one, "{what}");
            // The one limb read or written, which the cost charges, is counted.
            assert_eq!(c.limb_ops(), 1, "{what}: counted");
            // The buffer of 1n or −1n is told to the counter; 0n has none.
            let held = u64::from(!r.is_zero());
            assert_eq!(c.peak_limbs(), held, "{what}: peak");
            assert!(r.room() <= cost.result_limbs, "{what}: room");
        }
    }
}

#[test]
fn pow_agrees_with_repeated_multiplication_at_exponents_to_1024() {
    let mut lcg = Lcg::new(0xad6);
    let bases = [
        big(2),
        from_i128(-2),
        big(3),
        from_i128(-3),
        big(1 << 63),
        pow2(64, false),
        big(MAX),
        operand(&mut lcg, 2, true),
    ];
    let read: Vec<u64> = (71..=200)
        .step_by(3)
        .chain([127, 128, 255, 256, 511, 512, 1023, 1024])
        .collect();
    let last = 1024;
    for base in &bases {
        let b = base.bit_len();
        let mut expected = big(1);
        for e in 0..=last {
            if read.contains(&e) {
                let what = format!("{base:?} ** {e}");
                let exponent = big(e);
                let mut c = Counter::new();
                let r = base.pow(&exponent, &mut c).unwrap();
                assert_eq!(r, expected, "{what}");
                assert_form(&what, &r);
                let cost = pow_cost(base, &exponent);
                assert_eq!(cost, cost_of_products(&products(b, e)), "{what}: cost");
                assert_eq!(c.limb_ops(), cost.limb_ops, "{what}: counted");
                assert_eq!(
                    c.peak_limbs(),
                    cost.scratch_limbs + cost.result_limbs,
                    "{what}: peak"
                );
                assert!(r.room() <= cost.result_limbs, "{what}: room");
                let (low, high) = pow_bits(base, &exponent);
                assert!(low <= r.bit_len() && r.bit_len() <= high, "{what}: bits");
            }
            expected = mul(&expected, base);
        }
    }
    // A power of a power of two is a 1 and zeros.
    for m in [1u64, 5, 63, 64, 65] {
        for e in [71u64, 200, 255, 1024] {
            for negative in [false, true] {
                let r = pow(&pow2(m, negative), &big(e));
                assert_eq!(r, pow2(m * e, negative && e % 2 == 1), "2^{m} ** {e}");
            }
        }
    }
}

/// x modulo 2^n: the low n bits of |x|, and for a negative x with those bits not all zero,
/// 2^n less them.
fn mod_pow2(n: u64, x: &BigInt) -> BigInt {
    if n == 0 {
        return BigInt::zero();
    }
    let keep = n.div_ceil(64) as usize;
    let mut limbs: Vec<u64> = x.limbs().iter().copied().take(keep).collect();
    if limbs.len() == keep && !n.is_multiple_of(64) {
        *limbs.last_mut().unwrap() &= (1 << (n % 64)) - 1;
    }
    let low = from_limbs(&limbs, false);
    if !x.is_negative() || low.is_zero() {
        low
    } else {
        sub(&pow2(n, false), &low)
    }
}

/// x modulo 2^n, less 2^n when it is at least 2^(n − 1).
fn as_int_mod(n: u64, x: &BigInt) -> BigInt {
    let w = mod_pow2(n, x);
    if n >= 1 && w >= pow2(n - 1, false) {
        sub(&w, &pow2(n, false))
    } else {
        w
    }
}

#[test]
fn as_int_n_and_as_uint_n_of_long_values_at_their_edges() {
    let widths = [1u64, 2, 63, 64, 65, 127, 128, 129, 191, 192, 193, 200, 640];
    let mut values = carry_shapes();
    for &b in &widths {
        for negative in [false, true] {
            values.push(pow2(b - 1, negative));
            values.push(pow2(b, negative));
            values.push(ones(b, negative));
        }
    }
    for x in &values {
        let a = x.bit_len();
        let mut bits = vec![0u64];
        bits.extend(widths);
        bits.extend([a.saturating_sub(1), a, a + 1, 1_000]);
        for n in bits {
            for signed in [true, false] {
                let what = format!("as_n({n}, {x:?}), signed {signed}");
                let mut c = Counter::new();
                let (r, expected) = if signed {
                    (as_int_n(n, x, &mut c).unwrap(), as_int_mod(n, x))
                } else {
                    (as_uint_n(n, x, &mut c).unwrap(), mod_pow2(n, x))
                };
                assert_eq!(r, expected, "{what}");
                assert_form(&what, &r);
                let cost = as_n_cost(n, a, x.is_negative(), signed);
                assert_within(&what, &c, cost, &r);
                assert_eq!(c.peak_limbs(), cost.result_limbs, "{what}: peak");
                let (low, high) = as_n_bits(n, a, x.is_negative(), signed);
                assert!(
                    low <= r.bit_len() && r.bit_len() <= high,
                    "{what}: {} bits not in {low}..={high}",
                    r.bit_len()
                );
            }
            // asIntN(n, asUintN(n, x)) = asIntN(n, x), and the other way round.
            let c = &mut Counter::new();
            let unsigned = as_uint_n(n, x, c).unwrap();
            let signed = as_int_n(n, x, c).unwrap();
            assert_eq!(as_int_n(n, &unsigned, c).unwrap(), signed, "{n} {x:?}");
            assert_eq!(as_uint_n(n, &signed, c).unwrap(), unsigned, "{n} {x:?}");
        }
    }
}

#[test]
fn cost_and_bit_functions_at_the_ends_of_u64() {
    let ends = [0u64, 1, 2, 63, 64, 65, 1 << 32, 1 << 63, MAX - 1, MAX];
    let all = Cost {
        limb_ops: MAX,
        scratch_limbs: MAX,
        result_limbs: MAX,
    };
    let only = |n: u128| Cost {
        limb_ops: sat(n),
        scratch_limbs: 0,
        result_limbs: sat(n),
    };
    // The most steps of one product (`product_steps` at 64 bits) times at most two products a
    // bit of the exponent.
    let most_steps = 1 + 126 * (1 + product_steps(64));
    for &a in &ends {
        for &b in &ends {
            let (wa, wb) = (u128::from(a), u128::from(b));
            let what = format!("({a}, {b})");
            // Powers: a base of a bits to the power b.
            let expected = if a <= 1 {
                (0, 1)
            } else {
                (sat((wa - 1) * wb + 1), sat((wa * wb).max(1)))
            };
            assert_eq!(pow_bits_of(a, Some(b)), expected, "pow_bits {what}");
            let expected = if a <= 1 { (0, 1) } else { (MAX, MAX) };
            assert_eq!(pow_bits_of(a, None), expected, "pow_bits {what} None");
            let mut steps = 0;
            let cost = pow_cost_with_steps(a, Some(b), &mut steps);
            assert!(steps <= most_steps, "pow_cost {what}: {steps} steps");
            if a >= 2 && b >= 2 {
                // The result buffer holds at least the result's limbs, and a buffer that passes
                // u64 makes every part u64::MAX.
                let least = ((wa - 1) * wb + 1).div_ceil(64);
                assert!(cost.result_limbs >= sat(least), "pow_cost {what}: {cost:?}");
                if (wa * wb).div_ceil(64) > u128::from(MAX) {
                    assert_eq!(cost, all, "pow_cost {what}");
                }
                assert!(
                    cost.limb_ops >= cost.result_limbs / 2,
                    "pow_cost {what}: {cost:?}"
                );
            }
            assert_eq!(
                pow_cost_with_steps(a, None, &mut 0).limb_ops,
                if a <= 1 { 1 } else { MAX }
            );
            for negative in [false, true] {
                let what = format!("{what}, negative {negative}");
                // Shifts of a value of a bits (a limbs for the cost) by b.
                let left = if a == 0 {
                    (0, 0)
                } else {
                    (sat(wa + wb), sat(wa + wb))
                };
                assert_eq!(
                    shift_bits_of(a, negative, true, Some(b)),
                    left,
                    "shl bits {what}"
                );
                let right = match (a == 0, negative) {
                    (true, _) => (0, 0),
                    (false, false) => (a.saturating_sub(b), a.saturating_sub(b)),
                    (false, true) if b >= a => (1, 1),
                    (false, true) => (a - b, sat(wa - wb + 1)),
                };
                assert_eq!(
                    shift_bits_of(a, negative, false, Some(b)),
                    right,
                    "shr bits {what}"
                );
                let left = if a == 0 {
                    Cost::default()
                } else {
                    only(wa + wb / 64 + 1)
                };
                assert_eq!(
                    shift_cost_of(a, negative, true, Some(b)),
                    left,
                    "shl cost {what}"
                );
                let q = wb / 64;
                let right = match (a == 0 || q >= wa, negative) {
                    (true, _) if a == 0 => Cost::default(),
                    (true, false) => Cost::default(),
                    (true, true) => only(1),
                    (false, false) => only(wa - q),
                    (false, true) => Cost {
                        limb_ops: sat(wa + 1),
                        scratch_limbs: 0,
                        result_limbs: sat(wa - q + 1),
                    },
                };
                assert_eq!(
                    shift_cost_of(a, negative, false, Some(b)),
                    right,
                    "shr cost {what}"
                );
                let none = if a == 0 { Cost::default() } else { all };
                assert_eq!(
                    shift_cost_of(a, negative, true, None),
                    none,
                    "shl cost {what}"
                );
                // By a shift longer than 64 bits: u64::MAX to the left; to the right 0 bits, or
                // the 1 bit of −1n, and the cost of nothing or of that one limb.
                let left = if a == 0 { (0, 0) } else { (MAX, MAX) };
                assert_eq!(shift_bits_of(a, negative, true, None), left, "{what}");
                let right = match (a == 0, negative) {
                    (false, true) => (1, 1),
                    _ => (0, 0),
                };
                assert_eq!(shift_bits_of(a, negative, false, None), right, "{what}");
                let right = match (a == 0, negative) {
                    (false, true) => only(1),
                    _ => Cost::default(),
                };
                assert_eq!(shift_cost_of(a, negative, false, None), right, "{what}");
                // asIntN and asUintN of b bits of a value of a bits.
                let (l, n) = (wa.div_ceil(64), wb.div_ceil(64));
                let expected = if b == 0 || a == 0 {
                    Cost::default()
                } else if a < b {
                    only(l)
                } else {
                    Cost {
                        limb_ops: sat(2 * n),
                        scratch_limbs: 0,
                        result_limbs: sat(n),
                    }
                };
                assert_eq!(
                    as_n_cost(b, a, negative, true),
                    expected,
                    "asIntN cost {what}"
                );
                let expected = match (b == 0 || a == 0, negative) {
                    (true, _) => Cost::default(),
                    (false, false) => only(l.min(n)),
                    (false, true) => only(n),
                };
                assert_eq!(
                    as_n_cost(b, a, negative, false),
                    expected,
                    "asUintN cost {what}"
                );
                // The bounds of asUintN of a negative value: 2^b − |x| has b bits for a < b.
                if a > 0 && b > a && negative {
                    assert_eq!(as_n_bits(b, a, true, false), (b, b), "asUintN bits {what}");
                }
                // Bitwise results are at most one limb (bit) longer than the longer operand.
                for op in [Bitwise::And, Bitwise::Or, Bitwise::Xor, Bitwise::Not] {
                    for other in [false, true] {
                        // A negative operand of 0 bits does not exist.
                        if (negative && a == 0) || (other && b == 0) {
                            continue;
                        }
                        let (low, high) = bitwise_bits(op, a, negative, b, other);
                        assert!(low <= high, "{op:?} bits {what}");
                        assert!(high <= sat(wa.max(wb) + 1), "{op:?} bits {what}");
                    }
                }
            }
            assert_eq!(
                bitwise_cost(a, b),
                only(wa.max(wb) + 1),
                "bitwise cost {what}"
            );
        }
    }
    // The public forms with values at the ends.
    let two = big(2);
    assert_eq!(pow_bits(&two, &big(1 << 63)), ((1 << 63) + 1, MAX));
    assert_eq!(pow_bits(&two, &big(MAX)), (MAX, MAX));
    assert_eq!(pow_bits(&big(3), &big(1 << 32)), ((1 << 32) + 1, 1 << 33));
    assert_eq!(shift_bits(&big(1), &big(MAX), true), (MAX, MAX));
    assert_eq!(shift_bits(&big(1), &big(MAX - 1), true), (MAX, MAX));
    assert_eq!(shift_bits(&big(1), &big(MAX - 2), true), (MAX - 1, MAX - 1));
    assert_eq!(
        shift_cost(&big(1), &big(MAX), true),
        only(1 + u128::from(MAX) / 64 + 1)
    );
    assert_eq!(as_n_bits(MAX, MAX, true, false), (1, MAX));
    assert_eq!(as_n_bits(MAX, MAX, false, true), (1, MAX));
    // The counts and bounds saturate where they pass u64.
    assert_eq!(pow_cost_with_steps(MAX, Some(MAX), &mut 0), all);
    assert_eq!(pow_cost_with_steps(2, Some(MAX), &mut 0).limb_ops, MAX);
    assert_eq!(pow_bits_of(1 << 63, Some(2)), (MAX, MAX));
    assert_eq!(
        shift_cost_of(2, false, true, Some(MAX)).result_limbs,
        2 + MAX / 64 + 1
    );
    assert_eq!(shift_bits_of(MAX, false, true, Some(1)), (MAX, MAX));
    assert_eq!(bitwise_bits(Bitwise::And, MAX, true, MAX, true), (MAX, MAX));
    assert_eq!(bitwise_bits(Bitwise::Not, MAX, false, 0, false), (MAX, MAX));
    assert_eq!(
        as_n_cost(MAX, MAX, false, true).limb_ops,
        2 * MAX.div_ceil(64)
    );
}

// Each pair of bit lengths, a counter used twice, a power of 2 and `as_n_bits` at the ends.

type I128Op = (&'static str, Bitwise, fn(i128, i128) -> i128);
type Lengths = (usize, bool, bool, u64, u64);

/// The bounds of `bitwise_bits` that the doc says no result reaches at the lengths (a, b), as
/// (lower, upper), for the operation `name` on x of a bits and y of b bits of the given signs.
/// Every other bound is reached at every (a, b).
fn unreached_by_doc(name: &str, xn: bool, yn: bool, a: u64, b: u64) -> (bool, bool) {
    // Mirror a mixed pair so that x is the non-negative operand.
    let (xn, yn, a, b) = if xn && !yn {
        (false, true, b, a)
    } else {
        (xn, yn, a, b)
    };
    match (name, xn, yn) {
        // 1 & −1 = 1.
        ("and", false, true) => (a == 1 && b == 1, false),
        // An operand −1: the result is the other one, m bits.
        ("and", true, true) => (false, a == 1 || b == 1),
        // −1 needs the shorter operand to fill the 0s of the negative one's two's complement.
        ("or", false, true) => (a < b && b >= a + 2, false),
        // The lower bound 1 only for b = a + 1 and a = b ≥ 2; the upper not for x = 0.
        ("xor", false, true) => ((a < b && b >= a + 2) || (a == 1 && b == 1), a == 0),
        // From |a − b| ≥ 2 every result has at least m − 1 bits; −1 ^ −1 = 0.
        ("xor", true, true) => (a.abs_diff(b) >= 2, a == 1 && b == 1),
        _ => (false, false),
    }
}

/// Every pair of values of at most 9 bits, of both signs, zero and −1 included: for each
/// operation, pair of signs and pair of bit lengths (a, b) the smallest and the largest bit
/// length of a result, computed in `i128`, against `bitwise_bits`. No result lies outside its
/// bounds (the test that no pair passes a bound); each key of operation, signs and order of a
/// and b reaches both bounds; the keys the corrections tightened are exact at every (a, b); and
/// at each (a, b) a bound is unreached exactly where the doc of `bitwise_bits` says so.
#[test]
fn bitwise_bits_hold_for_every_pair_of_values_of_up_to_9_bits() {
    let ops: [I128Op; 3] = [
        ("and", Bitwise::And, |p, q| p & q),
        ("or", Bitwise::Or, |p, q| p | q),
        ("xor", Bitwise::Xor, |p, q| p ^ q),
    ];
    let bits = |v: i128| u64::from(bits_i128(v));
    // (operation, x < 0, y < 0, a, b) → (fewest, most) bits of a result.
    let index = |i: usize, xn: bool, yn: bool, a: u64, b: u64| {
        (((i * 2 + usize::from(xn)) * 2 + usize::from(yn)) * 10 + a as usize) * 10 + b as usize
    };
    let mut table = vec![(MAX, 0u64); 3 * 2 * 2 * 10 * 10];
    for x in -511i128..=511 {
        let a = bits(x);
        for y in -511i128..=511 {
            let b = bits(y);
            for (i, &(_, _, f)) in ops.iter().enumerate() {
                let r = bits(f(x, y));
                let slot = &mut table[index(i, x < 0, y < 0, a, b)];
                slot.0 = slot.0.min(r);
                slot.1 = slot.1.max(r);
            }
        }
    }
    let mut groups: HashMap<Lengths, (u64, u64)> = HashMap::new();
    for i in 0..3 {
        for xn in [false, true] {
            for yn in [false, true] {
                for a in 0..10u64 {
                    for b in 0..10u64 {
                        let slot = table[index(i, xn, yn, a, b)];
                        if slot.1 >= slot.0 {
                            groups.insert((i, xn, yn, a, b), slot);
                        }
                    }
                }
            }
        }
    }
    let s = |negative: bool| if negative { "-" } else { "+" };
    let mut outside = Vec::new();
    let mut tight_but_loose = Vec::new();
    let mut keys: HashMap<String, (bool, bool)> = HashMap::new();
    // The (a, b) whose unreached bounds are not the ones the doc names.
    let mut against_doc = Vec::new();
    for (&(i, xn, yn, a, b), &(fewest, most)) in &groups {
        let (name, op, _) = ops[i];
        let (low, high) = bitwise_bits(op, a, xn, b, yn);
        let key = format!("{name} {}{} a {} b", s(xn), s(yn), order(a, b));
        let what = format!("{name} {}{} a={a} b={b}", s(xn), s(yn));
        if fewest < low || most > high {
            outside.push(format!(
                "{what}: results {fewest}..={most}, bounds {low}..={high}"
            ));
        }
        let slot = keys.entry(key.clone()).or_default();
        slot.0 |= fewest == low;
        slot.1 |= most == high;
        // The keys of the correction: and of two non-negatives of equal bits, and of mixed signs
        // with the negative shorter, xor of two non-negatives, xor of mixed signs with the
        // non-negative longer. xor of two negatives of unequal bits, (1, m), is exact only for
        // |a − b| = 1: from |a − b| ≥ 2 every result has at least m − 1 bits.
        let negative_shorter = (xn && !yn && a < b) || (!xn && yn && b < a);
        let tightened = match name {
            "and" => (!xn && !yn && a == b) || negative_shorter,
            "xor" => (!xn && !yn) || negative_shorter,
            _ => false,
        };
        if tightened && (fewest != low || most != high) {
            tight_but_loose.push(format!(
                "{what}: results {fewest}..={most}, bounds {low}..={high}"
            ));
        }
        let unreached = (fewest != low, most != high);
        let named = unreached_by_doc(name, xn, yn, a, b);
        if unreached != named {
            against_doc.push(format!(
                "{what}: results {fewest}..={most}, bounds {low}..={high}, the doc {named:?}"
            ));
        }
    }
    // xor of two negatives with |a − b| ≥ 2: the fewest bits are m − 1, where the bound says 1.
    for (&(i, xn, yn, a, b), &(fewest, _)) in &groups {
        if ops[i].0 == "xor" && xn && yn && a.abs_diff(b) >= 2 {
            assert_eq!(fewest, a.max(b) - 1, "xor -- a={a} b={b}");
            assert_eq!(bitwise_bits(Bitwise::Xor, a, true, b, true).0, 1);
        }
    }
    outside.sort();
    assert!(
        outside.is_empty(),
        "results outside their bounds: {outside:?}"
    );
    tight_but_loose.sort();
    assert!(
        tight_but_loose.is_empty(),
        "tightened bounds not exact: {tight_but_loose:?}"
    );
    let mut missed: Vec<(&String, &(bool, bool))> = keys
        .iter()
        .filter(|(_, reached)| !(reached.0 && reached.1))
        .collect();
    missed.sort();
    assert!(
        missed.is_empty(),
        "keys with a bound never reached: {missed:?}"
    );
    assert_eq!(keys.len(), 3 * 4 * 3, "keys");
    against_doc.sort();
    assert!(
        against_doc.is_empty(),
        "unreached bounds the doc does not name: {against_doc:?}"
    );
    // `not`, over the same values: every bound reached at each length and sign, but the lower
    // bound of x = 1 (the result −2) and the upper bound of x = −1 (the result 0).
    let mut not: HashMap<(u64, bool), (u64, u64)> = HashMap::new();
    for x in -511i128..=511 {
        let (low, high) = bitwise_bits(Bitwise::Not, bits(x), x < 0, 0, false);
        let r = bits(!x);
        assert!(low <= r && r <= high, "not {x}: {r} not in {low}..={high}");
        let slot = not.entry((bits(x), x < 0)).or_insert((MAX, 0));
        slot.0 = slot.0.min(r);
        slot.1 = slot.1.max(r);
    }
    for (&(a, negative), &(fewest, most)) in &not {
        let (low, high) = bitwise_bits(Bitwise::Not, a, negative, 0, false);
        let named = (!negative && a == 1, negative && a == 1);
        assert_eq!(
            (fewest != low, most != high),
            named,
            "not of {a} bits, negative {negative}: results {fewest}..={most}, bounds {low}..={high}"
        );
    }
}

/// One run of an operation for [`an_operation_run_twice_on_one_counter_peaks_as_once`]: its name,
/// whether it holds a buffer, and the run.
struct Run {
    what: String,
    holds: bool,
    run: Box<dyn Fn(&mut Counter)>,
}

impl Run {
    fn new(what: String, holds: bool, run: impl Fn(&mut Counter) + 'static) -> Run {
        Run {
            what,
            holds,
            run: Box::new(run),
        }
    }
}

/// An operation tells the counter of every buffer it drops or hands over: a counter used for
/// the same operation twice reads the peak of one, not of two. A `free` left out holds the
/// limbs as alive, and the second run's peak is then the sum. The runs hold every public
/// operation of `pow.rs`, `shift.rs` and `bitwise.rs` and every path of each that holds a
/// buffer, each alone, and the test names every run whose peak differs.
#[test]
fn an_operation_run_twice_on_one_counter_peaks_as_once() {
    let mut lcg = Lcg::new(0xad7);
    let mut runs: Vec<Run> = Vec::new();
    // pow: the exponent 0 of a long base, the exponent 1 (the copy of the base), one product,
    // two products and more; the bases 0 (no buffer), 1 and −1 whatever the exponent.
    let long = operand(&mut lcg, 30, true);
    for (base, e) in [(long, 0u64), (operand(&mut lcg, 30, false), 1), (big(3), 2)] {
        runs.push(Run::new(format!("pow, exponent {e}"), true, move |c| {
            let _ = base.pow(&big(e), c).unwrap();
        }));
    }
    for e in [3u64, 5, 70] {
        let base = operand(&mut lcg, 30, true);
        runs.push(Run::new(format!("pow, 30 limbs ** {e}"), true, move |c| {
            let _ = base.pow(&big(e), c).unwrap();
        }));
    }
    for b in [0i128, 1, -1] {
        runs.push(Run::new(format!("pow, {b}n ** 3n"), b != 0, move |c| {
            let _ = from_i128(b).pow(&big(3), c).unwrap();
        }));
    }
    // shl and shr of 5 limbs of each sign, each direction by a positive and a negative shift,
    // a right shift past the value's limbs (−1n for a negative value, nothing otherwise), by 0,
    // and a shift of 0n (no buffer).
    for negative in [false, true] {
        for (s, left) in [
            (130i128, true),
            (-130, true),
            (130, false),
            (-130, false),
            (1_000, false),
            (-1_000, true),
            (0, false),
            (0, true),
        ] {
            let x = operand(&mut lcg, 5, negative);
            let past = s.unsigned_abs() >= 5 * 64 && left != (s >= 0);
            let holds = negative || !past;
            let name = if left { "shl" } else { "shr" };
            let what = format!("{name}, negative {negative}, by {s}");
            runs.push(Run::new(what, holds, move |c| {
                let shift = from_i128(s);
                let _ = if left {
                    x.shl(&shift, c).unwrap()
                } else {
                    x.shr(&shift, c).unwrap()
                };
            }));
        }
    }
    for left in [true, false] {
        runs.push(Run::new(
            format!("0n shifted, left {left}"),
            false,
            move |c| {
                let _ = if left {
                    BigInt::zero().shl(&big(7), c).unwrap()
                } else {
                    BigInt::zero().shr(&big(7), c).unwrap()
                };
            },
        ));
    }
    // as_int_n (the copy of a shorter value, and the low bits read and negated) and as_uint_n
    // (a non-negative value's low bits, a negative value's two's complement).
    for negative in [false, true] {
        for (n, signed) in [(1_000u64, true), (100, true), (100, false), (1_000, false)] {
            let x = operand(&mut lcg, 5, negative);
            let what = format!("as_n({n}), negative {negative}, signed {signed}");
            runs.push(Run::new(what, true, move |c| {
                let _ = if signed {
                    as_int_n(n, &x, c).unwrap()
                } else {
                    as_uint_n(n, &x, c).unwrap()
                };
            }));
        }
    }
    // and, or, xor of 5 and 3 limbs of every pair of signs, and not of each sign and of 0n.
    for (sa, sb) in [(false, false), (false, true), (true, false), (true, true)] {
        for (name, run) in [
            ("and", BigInt::and as Binary),
            ("or", BigInt::or),
            ("xor", BigInt::xor),
        ] {
            let x = operand(&mut lcg, 5, sa);
            let y = operand(&mut lcg, 3, sb);
            let what = format!("{name} of 5 and 3 limbs, {sa} {sb}");
            runs.push(Run::new(what, true, move |c| {
                let _ = run(&x, &y, c).unwrap();
            }));
        }
    }
    for negative in [false, true] {
        let x = operand(&mut lcg, 5, negative);
        runs.push(Run::new(
            format!("not, negative {negative}"),
            true,
            move |c| {
                let _ = x.not(c).unwrap();
            },
        ));
    }
    runs.push(Run::new("not of 0n".into(), true, |c| {
        let _ = BigInt::zero().not(c).unwrap();
    }));
    let mut differ = Vec::new();
    for Run { what, holds, run } in &runs {
        let mut once = Counter::new();
        run(&mut once);
        assert_eq!(once.peak_limbs() > 0, *holds, "{what}: holds a buffer");
        let mut twice = Counter::new();
        run(&mut twice);
        run(&mut twice);
        if twice.peak_limbs() != once.peak_limbs() {
            differ.push(format!(
                "{what}: once {}, twice {}",
                once.peak_limbs(),
                twice.peak_limbs()
            ));
        }
    }
    assert!(
        differ.is_empty(),
        "the peak of two runs on one counter: {differ:?}"
    );
}

/// The doc of `pow.rs`: for a base of 2 each operand has about twice the limbs of the value, a
/// schoolbook product about four times its limb operations, and the result about twice the
/// room its limbs need. 2n ** 1000n has 1,001 bits, 16 limbs.
#[test]
fn a_power_of_2_works_on_twice_the_limbs_of_its_value() {
    let mut c = Counter::new();
    let r = big(2).pow(&big(1_000), &mut c).unwrap();
    assert_eq!(r, pow2(1_000, false));
    assert_eq!(limbs_of(&r), 16);
    assert_eq!(r.room(), 32, "room");
    // The same products on the value's own lengths: base^k has k + 1 bits.
    let length = |k: u64| (k + 1).div_ceil(64);
    let (mut k, mut trimmed) = (1u64, 0u64);
    for digit in format!("{:b}", 1_000u64).chars().skip(1) {
        trimmed += mul_cost(length(k), length(k)).limb_ops;
        k *= 2;
        if digit == '1' {
            trimmed += mul_cost(length(k), 1).limb_ops;
            k += 1;
        }
    }
    let counted = c.limb_ops();
    assert!(
        3 * trimmed <= counted && counted <= 5 * trimmed,
        "counted {counted}, on the value's lengths {trimmed}"
    );
}

/// `as_n_bits` at the ends of `u64`, every combination of `bits`, the value's bits, signed and
/// sign, against its doc (`cost_and_bit_functions_at_the_ends_of_u64` calls it there only for
/// a negative value and `bits` above its length).
#[test]
fn as_n_bits_at_the_ends_of_u64_for_both_functions_and_both_signs() {
    let ends = [0u64, 1, 2, 63, 64, 65, 1 << 32, 1 << 63, MAX - 1, MAX];
    for &n in &ends {
        for &a in &ends {
            for negative in [false, true] {
                for signed in [false, true] {
                    let expected = if n == 0 || a == 0 {
                        (0, 0)
                    } else if a > n {
                        (0, n)
                    } else if a == n && (signed || negative) {
                        (1, n)
                    } else if signed || !negative {
                        (a, a)
                    } else {
                        (n, n)
                    };
                    assert_eq!(
                        as_n_bits(n, a, negative, signed),
                        expected,
                        "as_n_bits({n}, {a}, {negative}, {signed})"
                    );
                }
            }
        }
    }
}
