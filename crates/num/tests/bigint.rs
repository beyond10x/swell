//! The signed big integer of `swell_num::bigint` (`story:swell-num-bigint-core`): the
//! arithmetic of `#sec-ecmascript-language-types-bigint-type` (`BigInt::add`, `subtract`,
//! `multiply`, `divide` and `remainder`), the text both ways (`BigInt::toString`,
//! `#sec-stringtobigint`, the BigInt rows of `#sec-numericvalue`), the Numbers
//! (`#sec-numbertobigint`, 𝔽(ℝ(x)), the comparisons of `#sec-islessthan` and
//! `#sec-islooselyequal`), the counts of multiplication and the threshold they decide, the costs
//! the engine charges before it computes, and the refusal of a reservation.
//!
//! The expected values come from `i128` arithmetic, from identities (q × d + r = n, a text read
//! back), from the hexadecimal and binary digits of the limbs, and from the clauses. The
//! operands come from `support/pairs.rs`, a fixed linear congruential generator.

#![cfg(test)]

#[allow(clippy::duplicate_mod)]
#[path = "support/pairs.rs"]
mod pairs;

use std::cmp::Ordering;

use pairs::{Lcg, from_i128, from_limbs, operand, pair, to_i128};
use swell_num::bigint::{
    self, Alloc, BigInt, Cost, Counter, Division, KARATSUBA_THRESHOLD, Method, add_bits, add_cost,
    div_bits, div_cost, from_radix_digits_bits, from_radix_digits_cost, karatsuba_mul_count,
    limbs_with_capacity, literal_value_cost, mul_bits, mul_cost, mul_with, neg_cost, rem_bits,
    rem_cost, schoolbook_mul_count, string_to_bigint_cost, sub_bits, sub_cost, to_radix_cost,
    to_radix_len, zeroed,
};

/// Whether the lane `slow` asked for the full counts (`SWELL_FULL_COUNTS=1`).
fn full_counts() -> bool {
    std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

fn threshold() -> usize {
    usize::try_from(KARATSUBA_THRESHOLD).unwrap()
}

/// |x|.
fn abs(x: &BigInt) -> BigInt {
    from_limbs(x.limbs(), false)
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

fn sub(a: &BigInt, b: &BigInt) -> BigInt {
    a.sub(b, &mut Counter::new()).unwrap()
}

fn mul(a: &BigInt, b: &BigInt) -> BigInt {
    a.mul(b, &mut Counter::new()).unwrap()
}

fn text(x: &BigInt, radix: u32) -> String {
    String::from_utf8(x.to_radix(radix, &mut Counter::new()).unwrap()).unwrap()
}

/// The digit values of a text without a sign, `0` to `9` and `a` to `z`.
fn digit_values(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| u8::try_from(c.to_digit(36).unwrap()).unwrap())
        .collect()
}

fn from_digits(radix: u32, text: &str) -> BigInt {
    BigInt::from_radix_digits(radix, &digit_values(text), &mut Counter::new()).unwrap()
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn string_to_bigint(text: &str) -> Option<BigInt> {
    bigint::string_to_bigint(&units(text), &mut Counter::new()).unwrap()
}

fn literal(text: &str) -> Option<BigInt> {
    bigint::literal_value(text.as_bytes(), &mut Counter::new()).unwrap()
}

/// The pairs of the first test (2,000 of `i128` values) and of the second (200 of 1 to 300
/// limbs), as BigInts.
fn long_pairs(seed: u64, count: usize) -> Vec<(BigInt, BigInt)> {
    let mut lcg = Lcg::new(seed);
    (0..count)
        .map(|_| {
            let a = lcg.length(1, 300);
            let b = lcg.length(1, 300);
            pair(&mut lcg, a, b)
        })
        .collect()
}

#[test]
fn add_sub_mul_div_agree_with_i128_for_2000_pairs() {
    let mut compared = 0u32;
    for (a, b, x, y) in pairs::i128_pairs(1, 2_000) {
        let mut counter = Counter::new();
        let mut check = |name: &str, got: BigInt, expected: Option<i128>| {
            if let Some(expected) = expected {
                assert_eq!(got, from_i128(expected), "{x} {name} {y}");
                compared += 1;
            }
        };
        check("+", a.add(&b, &mut counter).unwrap(), x.checked_add(y));
        check("-", a.sub(&b, &mut counter).unwrap(), x.checked_sub(y));
        check("×", a.mul(&b, &mut counter).unwrap(), x.checked_mul(y));
        check("neg", a.neg(&mut counter).unwrap(), x.checked_neg());
        if y == 0 {
            assert_eq!(a.div(&b, &mut counter), Err(Division::ByZero), "{x} / 0");
            assert_eq!(a.rem(&b, &mut counter), Err(Division::ByZero), "{x} % 0");
        } else {
            // `/` and `%` of i128 truncate toward zero; the remainder takes the dividend's sign.
            check("/", a.div(&b, &mut counter).unwrap(), x.checked_div(y));
            check("%", a.rem(&b, &mut counter).unwrap(), x.checked_rem(y));
        }
        assert_eq!(a.cmp(&b), x.cmp(&y), "{x} cmp {y}");
        assert_eq!(a == b, x == y, "{x} == {y}");
        assert_eq!(a.is_zero(), x == 0);
        assert_eq!(a.is_negative(), x < 0, "{x}: zero is never negative");
        assert_eq!(to_i128(&a), Some(x));
        assert_eq!(
            a.bit_len(),
            u64::from(128 - x.unsigned_abs().leading_zeros())
        );
    }
    for (value, expected) in [(0i64, 0i128), (-1, -1), (i64::MIN, i128::from(i64::MIN))] {
        assert_eq!(BigInt::from_i64(value).unwrap(), from_i128(expected));
    }
    assert_eq!(
        BigInt::from_u64(u64::MAX).unwrap(),
        from_i128(u64::MAX.into())
    );
    assert_eq!(BigInt::zero(), from_i128(0));
    // A zero limb at the top is trimmed, and a negative zero is zero.
    assert_eq!(from_limbs(&[5, 0, 0], true), from_i128(-5));
    assert_eq!(from_limbs(&[0, 0], true), BigInt::zero());
    assert!(!from_limbs(&[0], true).is_negative());
    assert!(compared > 9_000, "{compared} results compared");
}

#[test]
fn division_satisfies_q_times_d_plus_r_for_long_operands() {
    for (n, d) in long_pairs(2, 200) {
        let mut counter = Counter::new();
        let q = n.div(&d, &mut counter).unwrap();
        let r = n.rem(&d, &mut counter).unwrap();
        assert_eq!(add(&mul(&q, &d), &r), n, "q × d + r = n");
        assert_eq!(abs(&r).cmp(&abs(&d)), Ordering::Less, "|r| < |d|");
        // 6.1.6.2.5: the quotient truncated toward zero, so its sign is the product of the
        // signs; 6.1.6.2.6: the remainder has the sign of the dividend.
        if !q.is_zero() {
            assert_eq!(q.is_negative(), n.is_negative() != d.is_negative());
        }
        if !r.is_zero() {
            assert_eq!(r.is_negative(), n.is_negative());
        }
        if n.limbs().len() < d.limbs().len() {
            assert!(q.is_zero());
            assert_eq!(r, n);
        }
    }
}

#[test]
fn knuth_d_reaches_its_add_back_step() {
    // v = 2^63·B² + B − 1 (B = 2^64) is normalized (its top bit is set), and u = 3 · 2^63·B²·B
    // is three times v with its lowest limb B − 1 taken as 0. The estimate from the top two
    // limbs of u, 3, survives the correction by the third (v's second limb is 0), but 3v > u:
    // the digit is one too large and the step adds v back once. The quotient is 2 and the
    // remainder u − 2v = (2^63 − 1)·B² + (B − 2)·B + 2.
    let u_limbs = [0, 0, 1 << 63, 1];
    let v_limbs = [u64::MAX, 0, 1 << 63];
    for (un, vn) in [(false, false), (true, false), (false, true), (true, true)] {
        let (u, v) = (from_limbs(&u_limbs, un), from_limbs(&v_limbs, vn));
        let mut counter = Counter::new();
        let q = u.div(&v, &mut counter).unwrap();
        assert!(
            counter.add_backs() >= 1,
            "add-back steps {}",
            counter.add_backs()
        );
        assert_eq!(q, from_limbs(&[2], un != vn));
        let r = u.rem(&v, &mut Counter::new()).unwrap();
        assert_eq!(r, from_limbs(&[2, u64::MAX - 1, (1 << 63) - 1], un));
        assert_eq!(add(&mul(&q, &v), &r), u);
    }
    // A division whose digits need no add-back counts none.
    let mut counter = Counter::new();
    let _ = from_limbs(&[1, 2, 3, 4], false)
        .div(&from_limbs(&[5, 1 << 63], false), &mut counter)
        .unwrap();
    assert_eq!(counter.add_backs(), 0);
}

#[test]
fn karatsuba_agrees_with_schoolbook_around_the_threshold() {
    let t = threshold();
    let mut lcg = Lcg::new(4);
    for n in t - 1..=4 * t {
        for (a, b) in [(n, n), (n, n / 3 + 1), (n / 2 + 1, n), (n, 2 * n + 5)] {
            let (x, y) = pair(&mut lcg, a, b);
            let school = mul_with(Method::Schoolbook, &x, &y, &mut Counter::new()).unwrap();
            let kara = mul_with(Method::Karatsuba, &x, &y, &mut Counter::new()).unwrap();
            assert_eq!(kara, school, "{a} × {b} limbs");
            assert_eq!(mul(&x, &y), school, "{a} × {b} limbs");
            assert_eq!(school.is_negative(), x.is_negative() != y.is_negative());
        }
    }
}

/// The counter after one `mul_with` of `method` against the count function of that method.
fn counted_product(method: Method, x: &BigInt, y: &BigInt) -> (BigInt, u64) {
    let mut counter = Counter::new();
    let product = mul_with(method, x, y, &mut counter).unwrap();
    (product, counter.limb_ops())
}

fn assert_counts_equal_the_counter(lcg: &mut Lcg, a: usize, b: usize) {
    let (x, y) = pair(lcg, a, b);
    let (school, school_ops) = counted_product(Method::Schoolbook, &x, &y);
    let (kara, kara_ops) = counted_product(Method::Karatsuba, &x, &y);
    let (a64, b64) = (a as u64, b as u64);
    assert_eq!(
        school_ops,
        schoolbook_mul_count(a64, b64),
        "schoolbook {a} × {b}"
    );
    assert_eq!(
        kara_ops,
        karatsuba_mul_count(a64, b64),
        "Karatsuba {a} × {b}"
    );
    assert_eq!(school, kara, "{a} × {b}");
    let mut counter = Counter::new();
    assert_eq!(x.mul(&y, &mut counter).unwrap(), school);
    assert_eq!(
        mul_cost(a64, b64).limb_ops,
        counter.limb_ops(),
        "mul {a} × {b}"
    );
}

#[test]
fn the_count_functions_equal_the_counter() {
    let t = threshold();
    let mut lcg = Lcg::new(5);
    for n in 1..=4 * t {
        assert_counts_equal_the_counter(&mut lcg, n, n);
    }
    for _ in 0..20 {
        let (a, b) = (lcg.length(1, 4 * t), lcg.length(1, 4 * t));
        assert_counts_equal_the_counter(&mut lcg, a, b);
    }
    // A zero operand: no limb operation, and the product is zero.
    let (zero, ops) = counted_product(Method::Karatsuba, &BigInt::zero(), &pow2(70, true));
    assert!(zero.is_zero());
    assert_eq!(
        (ops, karatsuba_mul_count(0, 2), schoolbook_mul_count(2, 0)),
        (0, 0, 0)
    );
}

#[test]
fn the_karatsuba_threshold_is_where_its_count_falls_below_schoolbook() {
    let t = KARATSUBA_THRESHOLD;
    let first = (1..)
        .find(|&n| karatsuba_mul_count(n, n) < schoolbook_mul_count(n, n))
        .unwrap();
    assert_eq!(
        first, t,
        "the first length where Karatsuba counts fewer limb operations"
    );
    // The first, not one after which Karatsuba always counts fewer: at 25 limbs it counts more,
    // and `mul` takes it there all the same.
    assert!(karatsuba_mul_count(t + 1, t + 1) > schoolbook_mul_count(t + 1, t + 1));
    assert!(karatsuba_mul_count(t + 2, t + 2) < schoolbook_mul_count(t + 2, t + 2));
    // The counts are what the code performs, at every length the search passed and beyond.
    let mut lcg = Lcg::new(6);
    for n in 1..=4 * threshold() {
        assert_counts_equal_the_counter(&mut lcg, n, n);
    }
    // Both stay at most 2·a·b + 64: every length 1 to 4,096 in steps of 127 against the same,
    // and the shortest second operands, 1 to 4 limbs, against every 31st length.
    let bound = |a: u64, b: u64| 2 * a * b + 64;
    let steps: Vec<u64> = (1..=4_096).step_by(127).chain([4_096]).collect();
    let pairs = steps
        .iter()
        .flat_map(|&a| steps.iter().map(move |&b| (a, b)))
        .chain(
            (1..=4_096)
                .step_by(31)
                .flat_map(|a| (1..=4).map(move |b| (a, b))),
        );
    for (a, b) in pairs {
        assert!(
            schoolbook_mul_count(a, b) <= bound(a, b),
            "schoolbook {a} × {b}"
        );
        assert!(
            karatsuba_mul_count(a, b) <= bound(a, b),
            "Karatsuba {a} × {b}"
        );
    }
}

#[test]
fn radix_round_trips_in_every_radix_from_2_to_36() {
    // Gate count: lengths 1 to 24 and six longer ones in every radix. Full count: every length 1
    // to 200 in radices 2, 10, 16 and 36, and every seventh in the others (all of them took
    // 4.95 CPU seconds alone, over the 2.5 of a full count). The gate count holds both paths
    // of each direction, below the threshold (24 chunks of digits, about as many limbs) and
    // from it, in every radix; what the full count adds is the lengths in between, where the
    // cut of divide and conquer moves.
    let gate: Vec<usize> = (1..=24).chain([31, 47, 64, 100, 150, 200]).collect();
    let every: Vec<usize> = (1..=200).collect();
    let seventh: Vec<usize> = (1..=200).step_by(7).chain([200]).collect();
    let mut lcg = Lcg::new(7);
    for radix in 2..=36u32 {
        let lengths = match (full_counts(), radix) {
            (false, _) => &gate,
            (true, 2 | 10 | 16 | 36) => &every,
            (true, _) => &seventh,
        };
        for &n in lengths {
            let negative = lcg.coin();
            let x = operand(&mut lcg, n, negative);
            let s = text(&x, radix);
            let digits = s.strip_prefix('-').unwrap_or(&s);
            assert_eq!(s.starts_with('-'), negative, "radix {radix}, {n} limbs");
            assert!(
                !digits.starts_with('0'),
                "radix {radix}, {n} limbs: a leading zero"
            );
            assert!(
                digits
                    .chars()
                    .all(|c| c.to_digit(36).is_some_and(|d| d < radix) && !c.is_uppercase()),
                "radix {radix}: {s}"
            );
            let back = from_digits(radix, digits);
            assert_eq!(back, abs(&x), "radix {radix}, {n} limbs");
            // Radices 2 and 16 against the bits of the limbs.
            let width = match radix {
                2 => 64,
                16 => 16,
                _ => continue,
            };
            let mut bits = String::new();
            for (i, limb) in x.limbs().iter().rev().enumerate() {
                let limb = if radix == 2 {
                    format!("{limb:0width$b}")
                } else {
                    format!("{limb:0width$x}")
                };
                bits.push_str(if i == 0 {
                    limb.trim_start_matches('0')
                } else {
                    &limb
                });
            }
            assert_eq!(digits, bits, "radix {radix}, {n} limbs");
        }
    }
    assert_eq!(text(&BigInt::zero(), 7), "0");
    assert!(from_digits(10, "").is_zero());
    assert_eq!(from_digits(10, "000123"), from_i128(123));
    assert_eq!(from_digits(36, "zz"), from_i128(36 * 36 - 1));
}

#[test]
fn decimal_text_of_powers_of_ten_and_limb_edges() {
    let ten = from_i128(10);
    let one = from_i128(1);
    let mut power = one.try_clone().unwrap();
    for k in 0..=400usize {
        let expected = format!("1{}", "0".repeat(k));
        assert_eq!(text(&power, 10), expected, "10^{k}");
        assert_eq!(
            text(&power.neg(&mut Counter::new()).unwrap(), 10),
            format!("-{expected}")
        );
        if k > 0 {
            assert_eq!(text(&sub(&power, &one), 10), "9".repeat(k), "10^{k} − 1");
        }
        assert_eq!(from_digits(10, &expected), power, "10^{k} read back");
        power = mul(&power, &ten);
    }
    let two64 = pow2(64, false);
    for (x, expected) in [
        (two64.try_clone().unwrap(), "18446744073709551616"),
        (pow2(64, true), "-18446744073709551616"),
        (sub(&two64, &one), "18446744073709551615"),
        (from_limbs(&[u64::MAX], true), "-18446744073709551615"),
        (pow2(63, true), "-9223372036854775808"),
        (
            from_i128(i128::MIN),
            "-170141183460469231731687303715884105728",
        ),
    ] {
        assert_eq!(text(&x, 10), expected);
    }
}

#[test]
fn string_to_bigint_follows_string_integer_literal() {
    for (s, expected) in [
        ("", 0i128),
        ("   ", 0),
        ("0", 0),
        ("-0", 0),
        ("+0", 0),
        ("000123", 123),
        ("123", 123),
        ("+123", 123),
        ("-123", -123),
        ("0x1F", 31),
        ("0X1f", 31),
        ("0o17", 15),
        ("0O17", 15),
        ("0b101", 5),
        ("0B101", 5),
        ("0x000", 0),
        (
            " \t\n\u{b}\u{c}\r123\u{a0}\u{feff}\u{2028}\u{2029}\u{3000}",
            123,
        ),
        ("\u{2029}-9223372036854775808 ", -9_223_372_036_854_775_808),
        ("170141183460469231731687303715884105727", i128::MAX),
    ] {
        assert_eq!(string_to_bigint(s), Some(from_i128(expected)), "{s:?}");
    }
    let long = "98765432109876543210".repeat(20);
    assert_eq!(string_to_bigint(&long), Some(from_digits(10, &long)));
    // Each refusal of the grammar: the suffix n, an exponent, a fraction, a sign before a
    // prefix, a prefix without digits, a separator, Infinity, a sign alone, inner white space,
    // a digit outside the radix and a digit that is not ASCII.
    for s in [
        "1n",
        "1e3",
        "1.0",
        "1.",
        ".5",
        "-0x1",
        "+0x1",
        "0x",
        "0b",
        "0o",
        "1_0",
        "0x1_0",
        "Infinity",
        "-Infinity",
        "+",
        "-",
        "--1",
        "1 2",
        "0x1g",
        "0b2",
        "0o8",
        "12a",
        "\u{661}",
        "\u{ff11}",
        "0x\u{0}",
        "\u{0}1",
    ] {
        assert_eq!(string_to_bigint(s), None, "{s:?}");
    }
}

#[test]
fn literal_value_of_every_form() {
    for (s, expected) in [
        ("0", 0i128),
        ("7", 7),
        ("123", 123),
        ("1_000_000", 1_000_000),
        ("9_8_7", 987),
        ("0xff", 255),
        ("0XFF_ff", 65_535),
        ("0o7_7", 63),
        ("0O17", 15),
        ("0b1_0", 2),
        ("0B11", 3),
        ("0x0", 0),
        ("0b0_0", 0),
    ] {
        assert_eq!(literal(s), Some(from_i128(expected)), "{s:?}");
    }
    let hex = format!("0x{}", "f".repeat(64));
    assert_eq!(literal(&hex), Some(sub(&pow2(256, false), &from_i128(1))));
    let decimal = "1234567890_".repeat(10) + "1";
    assert_eq!(
        literal(&decimal),
        Some(from_digits(10, &decimal.replace('_', "")))
    );
    // Not a BigInt literal: a leading zero (no legacy octal form takes the suffix), a separator
    // that is doubled, first, last or after the prefix, an empty text, a fraction, an exponent,
    // a sign, a prefix without digits, a digit outside the radix, and the suffix itself.
    for s in [
        "01", "00", "0_1", "08", "1__0", "1_", "_1", "0x_1", "0b1__0", "", "1.5", "1e3", "-1",
        "+1", "0x", "0xg", "0b2", "0o8", "1n", " 1",
    ] {
        assert_eq!(literal(s), None, "{s:?}");
    }
}

#[test]
fn to_f64_rounds_to_nearest_ties_to_even() {
    let one = from_i128(1);
    let two53 = pow2(53, false);
    let cases = [
        (from_i128((1 << 53) + 1), 9_007_199_254_740_992.0),
        (from_i128((1 << 53) + 2), 9_007_199_254_740_994.0),
        (from_i128((1 << 53) + 3), 9_007_199_254_740_996.0),
        (from_i128((1 << 54) + 2), 18_014_398_509_481_984.0),
        (from_i128((1 << 54) + 6), 18_014_398_509_481_992.0),
        (from_i128(u64::MAX.into()), 18_446_744_073_709_551_616.0),
        (from_i128(-((1 << 53) + 1)), -9_007_199_254_740_992.0),
        (from_i128(-((1 << 53) + 3)), -9_007_199_254_740_996.0),
        (from_i128(-12_345), -12_345.0),
    ];
    for (x, expected) in cases {
        assert_eq!(x.to_f64().to_bits(), f64::to_bits(expected), "{x:?}");
    }
    assert_eq!(
        BigInt::zero().to_f64().to_bits(),
        0f64.to_bits(),
        "0n is +0"
    );
    // A tie in the top bits broken by a bit three limbs below: 2^128 + 2^75 is half way
    // between 2^128 and 2^128 + 2^76, and goes to the even one; one more goes up.
    let two128 = pow2(128, false);
    let tie = add(&two128, &pow2(75, false));
    assert_eq!(tie.to_f64(), 2f64.powi(128));
    assert_eq!(add(&tie, &one).to_f64(), 2f64.powi(128) + 2f64.powi(76));
    // The boundary to +∞ is 2^1024 − 2^970: below it the largest finite Number, from it ∞.
    let top = pow2(1024, false);
    let boundary = sub(&top, &pow2(970, false));
    assert_eq!(sub(&top, &pow2(971, false)).to_f64(), f64::MAX);
    assert_eq!(sub(&boundary, &one).to_f64(), f64::MAX);
    assert_eq!(boundary.to_f64(), f64::INFINITY);
    assert_eq!(top.to_f64(), f64::INFINITY);
    assert_eq!(pow2(5_000, false).to_f64(), f64::INFINITY);
    let negative = boundary.neg(&mut Counter::new()).unwrap();
    assert_eq!(negative.to_f64(), f64::NEG_INFINITY);
    assert_eq!(sub(&one, &boundary).to_f64(), -f64::MAX);
    assert_eq!(two53.to_f64(), 9_007_199_254_740_992.0);
}

#[test]
fn from_f64_is_exact_for_integral_numbers_and_refuses_the_rest() {
    let max = sub(&pow2(1024, false), &pow2(971, false));
    let from = |value: f64| BigInt::from_f64(value).unwrap();
    assert_eq!(from(f64::MAX), Some(max.try_clone().unwrap()));
    assert_eq!(from(-f64::MAX), Some(max.neg(&mut Counter::new()).unwrap()));
    let zero = from(-0.0).unwrap();
    assert!(zero.is_zero() && !zero.is_negative(), "-0 is 0n");
    assert_eq!(from(0.0), Some(BigInt::zero()));
    assert_eq!(from(-3.0), Some(from_i128(-3)));
    assert_eq!(from(9_007_199_254_740_993.0), Some(pow2(53, false)));
    assert_eq!(from(2f64.powi(64)), Some(pow2(64, false)));
    assert_eq!(from(-2f64.powi(63)), Some(pow2(63, true)));
    for value in [
        0.5,
        -0.5,
        1.5,
        4_503_599_627_370_495.5,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(from(value), None, "{value:e}");
    }
    // Every integral Number from 2^52 up, read back by `to_f64`, is the same Number.
    let mut lcg = Lcg::new(8);
    for _ in 0..2_000 {
        let exponent = 1_075 + lcg.below(2_047 - 1_075);
        let bits = (exponent << 52) | (lcg.next() >> 12) | (lcg.next() & (1 << 63));
        let value = f64::from_bits(bits);
        let x = from(value).unwrap();
        assert_eq!(x.to_f64().to_bits(), bits, "{value:e}");
    }
}

#[test]
fn cmp_f64_is_exact() {
    let two53 = 9_007_199_254_740_992.0;
    let above = from_i128((1 << 53) + 1);
    assert_eq!(above.to_f64(), two53, "the BigInt rounds to the Number");
    assert_eq!(above.cmp_f64(two53), Some(Ordering::Greater));
    assert_eq!(from_i128(1 << 53).cmp_f64(two53), Some(Ordering::Equal));
    assert_eq!(
        from_i128(-(1 << 53) - 1).cmp_f64(-two53),
        Some(Ordering::Less)
    );
    let huge = pow2(1024, false);
    assert_eq!(huge.cmp_f64(f64::MAX), Some(Ordering::Greater));
    assert_eq!(huge.cmp_f64(f64::INFINITY), Some(Ordering::Less));
    assert_eq!(pow2(1024, true).cmp_f64(-f64::MAX), Some(Ordering::Less));
    assert_eq!(
        pow2(1024, true).cmp_f64(f64::NEG_INFINITY),
        Some(Ordering::Greater)
    );
    let max = sub(&huge, &pow2(971, false));
    assert_eq!(max.cmp_f64(f64::MAX), Some(Ordering::Equal));
    assert_eq!(
        sub(&max, &from_i128(1)).cmp_f64(f64::MAX),
        Some(Ordering::Less)
    );
    for (x, value, expected) in [
        (0i128, -0.0, Some(Ordering::Equal)),
        (0, 0.0, Some(Ordering::Equal)),
        (0, 0.5, Some(Ordering::Less)),
        (0, -0.5, Some(Ordering::Greater)),
        (0, f64::from_bits(1), Some(Ordering::Less)),
        (1, 0.5, Some(Ordering::Greater)),
        (1, 1.5, Some(Ordering::Less)),
        (1, 1.0, Some(Ordering::Equal)),
        (-1, -0.5, Some(Ordering::Less)),
        (-1, -1.5, Some(Ordering::Greater)),
        (-1, 0.0, Some(Ordering::Less)),
        (2, -1.0, Some(Ordering::Greater)),
        (7, f64::NAN, None),
        (0, f64::NAN, None),
        (-7, f64::INFINITY, Some(Ordering::Less)),
        (7, f64::NEG_INFINITY, Some(Ordering::Greater)),
        (i128::MAX, 2f64.powi(127), Some(Ordering::Less)),
        (i128::MIN, -(2f64.powi(127)), Some(Ordering::Equal)),
        (u64::MAX.into(), 2f64.powi(64), Some(Ordering::Less)),
        (1 << 64, 2f64.powi(64), Some(Ordering::Equal)),
        ((1 << 64) + 1, 2f64.powi(64), Some(Ordering::Greater)),
    ] {
        assert_eq!(
            from_i128(x).cmp_f64(value),
            expected,
            "{x} against {value:e}"
        );
    }
}

/// One operation's count against its cost: counted ≤ limb_ops ≤ 2 × counted + 64, and the
/// result's limbs within `result_limbs`.
fn assert_within(what: &str, counted: u64, cost: Cost, result_limbs: u64) {
    assert!(
        counted <= cost.limb_ops,
        "{what}: counted {counted} > cost {}",
        cost.limb_ops
    );
    assert!(
        cost.limb_ops <= 2 * counted + 64,
        "{what}: cost {} > 2 × counted {counted} + 64",
        cost.limb_ops
    );
    assert!(
        result_limbs <= cost.result_limbs,
        "{what}: result {result_limbs} limbs > {}",
        cost.result_limbs
    );
}

fn limbs_of(x: &BigInt) -> u64 {
    x.limbs().len() as u64
}

/// The costs of the arithmetic of a pair of `a` and `b` limbs, and of the text of its first
/// operand in each of `radices` (both ways, and decimal through `string_to_bigint` and
/// `literal_value`).
fn assert_costs_bound(lcg: &mut Lcg, a: usize, b: usize, radices: &[u32]) {
    let (x, y) = pair(lcg, a, b);
    let (la, lb) = (a as u64, b as u64);
    let what = |op: &str| format!("{op} of {a} and {b} limbs");
    let mut c = Counter::new();
    let r = x.add(&y, &mut c).unwrap();
    assert_within(&what("add"), c.limb_ops(), add_cost(la, lb), limbs_of(&r));
    let mut c = Counter::new();
    let r = x.sub(&y, &mut c).unwrap();
    assert_within(&what("sub"), c.limb_ops(), sub_cost(la, lb), limbs_of(&r));
    let mut c = Counter::new();
    let r = x.mul(&y, &mut c).unwrap();
    assert_within(&what("mul"), c.limb_ops(), mul_cost(la, lb), limbs_of(&r));
    let mut c = Counter::new();
    let r = x.div(&y, &mut c).unwrap();
    assert_within(&what("div"), c.limb_ops(), div_cost(la, lb), limbs_of(&r));
    let mut c = Counter::new();
    let r = x.rem(&y, &mut c).unwrap();
    assert_within(&what("rem"), c.limb_ops(), rem_cost(la, lb), limbs_of(&r));
    let mut c = Counter::new();
    let r = x.neg(&mut c).unwrap();
    assert_within(&what("neg"), c.limb_ops(), neg_cost(la), limbs_of(&r));
    for &radix in radices {
        let mut c = Counter::new();
        let s = x.to_radix(radix, &mut c).unwrap();
        let length = s.len() as u64;
        assert!(length <= to_radix_len(la, radix), "{}", what("to_radix"));
        let what_radix = format!("{} radix {radix}", what("to_radix"));
        assert_within(
            &what_radix,
            c.limb_ops(),
            to_radix_cost(la, radix),
            length.div_ceil(8),
        );
        let digits = digit_values(std::str::from_utf8(&s).unwrap().trim_start_matches('-'));
        let mut c = Counter::new();
        let back = BigInt::from_radix_digits(radix, &digits, &mut c).unwrap();
        let what_radix = format!(
            "from_radix_digits of {} digits, radix {radix}",
            digits.len()
        );
        let cost = from_radix_digits_cost(digits.len() as u64, radix);
        assert_within(&what_radix, c.limb_ops(), cost, limbs_of(&back));
        if radix == 10 {
            let mut c = Counter::new();
            let read = bigint::string_to_bigint(
                &s.iter().map(|&b| u16::from(b)).collect::<Vec<_>>(),
                &mut c,
            )
            .unwrap()
            .unwrap();
            assert_eq!(read, x);
            let cost = string_to_bigint_cost(length);
            assert_within(
                &what("string_to_bigint"),
                c.limb_ops(),
                cost,
                limbs_of(&read),
            );
            let unsigned: Vec<u8> = s.iter().copied().filter(|&b| b != b'-').collect();
            let mut c = Counter::new();
            let read = bigint::literal_value(&unsigned, &mut c).unwrap().unwrap();
            let cost = literal_value_cost(unsigned.len() as u64);
            assert_within(&what("literal_value"), c.limb_ops(), cost, limbs_of(&read));
        }
    }
}

#[test]
fn costs_bound_the_counted_limb_operations() {
    let mut lcg = Lcg::new(9);
    let all = [2, 10, 36];
    for n in 1..=64 {
        assert_costs_bound(&mut lcg, n, n, &all);
        assert_costs_bound(&mut lcg, n, n / 2 + 1, &[]);
        assert_costs_bound(&mut lcg, n / 3 + 1, n, &[]);
    }
    // The text of the long operands in radix 10 and, for the two shorter, 2 and 36 too.
    for (n, radices) in [
        (300, &all[..]),
        (700, &all[..]),
        (1_300, &[10][..]),
        (2_000, &[10][..]),
    ] {
        assert_costs_bound(&mut lcg, n, n, radices);
        assert_costs_bound(&mut lcg, n, n / 2, &[]);
    }
    // The cost of reading digits is not monotone in their number (1,974 octal digits cost more
    // than 1,975), so a text with fewer digits than units (white space, a sign, a prefix,
    // separators) is still bounded by the cost of its length: it reads as many digits as it
    // has units.
    for (pad, digits) in [(0, 1_972), (1, 1_972), (3, 1_000), (300, 100), (7, 2_500)] {
        for (prefix, digit) in [("-", '7'), ("0o", '5'), ("0x", 'f'), ("+", '9')] {
            let text = format!(
                "{}{prefix}{}{}",
                " ".repeat(pad),
                digit.to_string().repeat(digits),
                "\t".repeat(pad)
            );
            let mut c = Counter::new();
            let read = bigint::string_to_bigint(&units(&text), &mut c)
                .unwrap()
                .unwrap();
            let cost = string_to_bigint_cost(text.len() as u64);
            let what = format!("string_to_bigint of {pad} spaces, {prefix} and {digits} digits");
            assert_within(&what, c.limb_ops(), cost, limbs_of(&read));
        }
        let separated = "1_2".repeat(digits / 2);
        let mut c = Counter::new();
        let read = literal(&separated).unwrap();
        let _ = bigint::literal_value(separated.as_bytes(), &mut c).unwrap();
        let cost = literal_value_cost(separated.len() as u64);
        assert_within(
            &format!("literal_value of {} bytes", separated.len()),
            c.limb_ops(),
            cost,
            limbs_of(&read),
        );
    }
    assert!(from_radix_digits_cost(1_974, 8).limb_ops > from_radix_digits_cost(1_975, 8).limb_ops);
    // A zero operand and a zero divisor.
    let mut c = Counter::new();
    let _ = BigInt::zero().add(&BigInt::zero(), &mut c).unwrap();
    assert_within("add of zeros", c.limb_ops(), add_cost(0, 0), 0);
    let mut c = Counter::new();
    assert_eq!(
        pow2(100, false).div(&BigInt::zero(), &mut c),
        Err(Division::ByZero)
    );
    assert_within("div by zero", c.limb_ops(), div_cost(2, 0), 0);
}

#[test]
fn bit_bounds_enclose_the_result() {
    let first = pairs::i128_pairs(1, 2_000)
        .into_iter()
        .map(|(a, b, _, _)| (a, b));
    for (x, y) in first.chain(long_pairs(2, 200)) {
        let (a, b) = (x.bit_len(), y.bit_len());
        let same = x.is_negative() == y.is_negative();
        let mut c = Counter::new();
        let check = |what: &str, r: &BigInt, (low, high): (u64, u64)| {
            let bits = r.bit_len();
            assert!(
                low <= bits && bits <= high,
                "{what} of {a} and {b} bits: {bits} not in {low}..={high}"
            );
        };
        check("add", &x.add(&y, &mut c).unwrap(), add_bits(a, b, same));
        check("sub", &x.sub(&y, &mut c).unwrap(), sub_bits(a, b, same));
        check("mul", &x.mul(&y, &mut c).unwrap(), mul_bits(a, b));
        if !y.is_zero() {
            check("div", &x.div(&y, &mut c).unwrap(), div_bits(a, b));
            check("rem", &x.rem(&y, &mut c).unwrap(), rem_bits(a, b));
        }
        if !x.is_zero() {
            for radix in [3, 10, 32] {
                let s = text(&abs(&x), radix);
                let r = from_digits(radix, &s);
                check(
                    "from_radix_digits",
                    &r,
                    from_radix_digits_bits(s.len() as u64, radix),
                );
            }
        }
    }
}

#[test]
fn a_reservation_that_cannot_be_met_is_err_alloc() {
    // 2^61 limbs are 2^64 bytes and 2^63 bytes are more than isize::MAX: the reservation is
    // refused as a capacity overflow before the allocator is asked, the same on every run.
    assert_eq!(limbs_with_capacity(1 << 61), Err(Alloc));
    assert_eq!(zeroed::<u8>(1 << 63), Err(Alloc));
    assert_eq!(zeroed::<u64>(u64::MAX), Err(Alloc));
    let three = zeroed::<u8>(3).unwrap();
    assert_eq!((three.as_slice(), three.capacity()), (&[0u8, 0, 0][..], 3));
    let none = limbs_with_capacity(0).unwrap();
    assert!(none.is_empty());
}
