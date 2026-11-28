//! The signed big integer of `swell_num::bigint` (`story:swell-num-bigint-core`): the
//! arithmetic of `#sec-ecmascript-language-types-bigint-type` (`BigInt::add`, `subtract`,
//! `multiply`, `divide` and `remainder`), the text both ways (`BigInt::toString`,
//! `#sec-stringtobigint`, the BigInt rows of `#sec-numericvalue`), the Numbers
//! (`#sec-numbertobigint`, 𝔽(ℝ(x)), the comparisons of `#sec-islessthan` and
//! `#sec-islooselyequal`), the counts of multiplication and the threshold they decide, the costs
//! the engine charges before it computes, and the refusal of a reservation.
//!
//! The expected values come from `i128` arithmetic, from identities (q × d + r = n, a text read
//! back), from the hexadecimal and binary digits of the limbs, from the clauses, and from an
//! oracle of its own on 32-bit digits (`support/oracle.rs`). The operands come from
//! `support/pairs.rs`, a fixed linear congruential generator, and from shapes of limbs at the
//! edges (all ones, zeros under a top limb, a top limb of 1 or 2^63).

#![cfg(test)]

#[allow(clippy::duplicate_mod)]
#[path = "support/pairs.rs"]
mod pairs;

#[path = "support/oracle.rs"]
mod o;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Instant;

use pairs::{Lcg, from_i128, from_limbs, operand, pair, to_i128};
use swell_num::bigint::{
    self, Alloc, BigInt, Cost, Counter, Division, KARATSUBA_THRESHOLD, Method, Scanned, add_bits,
    add_cost, cmp_f64_cost, div_bits, div_cost, from_f64_cost, from_radix_digits_bits,
    from_radix_digits_cost, karatsuba_mul_count, limbs_with_capacity, mul_bits, mul_cost, mul_with,
    neg_cost, rem_bits, rem_cost, scan_literal, scan_string, scanned_value, schoolbook_mul_count,
    sub_bits, sub_cost, to_f64_cost, to_radix_cost, to_radix_len, zeroed,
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

/// `StringToBigInt` of the units, through both forms: the one call, and the scan then the value,
/// which agree, with the same count.
fn read_units(units: &[u16]) -> Option<BigInt> {
    let mut one_call = Counter::new();
    let value = bigint::string_to_bigint(units, &mut one_call).unwrap();
    let mut two_calls = Counter::new();
    let scanned =
        scan_string(units).map(|scanned| scanned_value(scanned, units, &mut two_calls).unwrap());
    assert_eq!(value, scanned, "{units:x?}: the two forms");
    assert_eq!(one_call.limb_ops(), two_calls.limb_ops(), "{units:x?}");
    value
}

fn string_to_bigint(text: &str) -> Option<BigInt> {
    read_units(&units(text))
}

/// The value of a literal, through both forms, as [`read_units`].
fn literal(text: &str) -> Option<BigInt> {
    let bytes = text.as_bytes();
    let mut one_call = Counter::new();
    let value = bigint::literal_value(bytes, &mut one_call).unwrap();
    let mut two_calls = Counter::new();
    let scanned =
        scan_literal(bytes).map(|scanned| scanned_value(scanned, bytes, &mut two_calls).unwrap());
    assert_eq!(value, scanned, "{text:?}: the two forms");
    assert_eq!(one_call.limb_ops(), two_calls.limb_ops(), "{text:?}");
    value
}

fn to_f64(x: &BigInt) -> f64 {
    x.to_f64(&mut Counter::new())
}

fn from_f64(value: f64) -> Option<BigInt> {
    BigInt::from_f64(value, &mut Counter::new()).unwrap()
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
    // Balanced lengths to 1,000: every 53rd from 97 and 1,000 itself.
    for n in (97..=1_000).step_by(53).chain([1_000]) {
        assert_counts_equal_the_counter(&mut lcg, n, n);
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
        assert_eq!(
            x.to_f64(&mut Counter::new()).to_bits(),
            f64::to_bits(expected),
            "{x:?}"
        );
    }
    assert_eq!(
        BigInt::zero().to_f64(&mut Counter::new()).to_bits(),
        0f64.to_bits(),
        "0n is +0"
    );
    // A tie in the top bits broken by a bit three limbs below: 2^128 + 2^75 is half way
    // between 2^128 and 2^128 + 2^76, and goes to the even one; one more goes up.
    let two128 = pow2(128, false);
    let tie = add(&two128, &pow2(75, false));
    assert_eq!(tie.to_f64(&mut Counter::new()), 2f64.powi(128));
    assert_eq!(
        add(&tie, &one).to_f64(&mut Counter::new()),
        2f64.powi(128) + 2f64.powi(76)
    );
    // The boundary to +∞ is 2^1024 − 2^970: below it the largest finite Number, from it ∞.
    let top = pow2(1024, false);
    let boundary = sub(&top, &pow2(970, false));
    assert_eq!(
        sub(&top, &pow2(971, false)).to_f64(&mut Counter::new()),
        f64::MAX
    );
    assert_eq!(sub(&boundary, &one).to_f64(&mut Counter::new()), f64::MAX);
    assert_eq!(boundary.to_f64(&mut Counter::new()), f64::INFINITY);
    assert_eq!(top.to_f64(&mut Counter::new()), f64::INFINITY);
    assert_eq!(
        pow2(5_000, false).to_f64(&mut Counter::new()),
        f64::INFINITY
    );
    let negative = boundary.neg(&mut Counter::new()).unwrap();
    assert_eq!(negative.to_f64(&mut Counter::new()), f64::NEG_INFINITY);
    assert_eq!(sub(&one, &boundary).to_f64(&mut Counter::new()), -f64::MAX);
    assert_eq!(two53.to_f64(&mut Counter::new()), 9_007_199_254_740_992.0);
}

#[test]
fn from_f64_is_exact_for_integral_numbers_and_refuses_the_rest() {
    let max = sub(&pow2(1024, false), &pow2(971, false));
    let from = |value: f64| BigInt::from_f64(value, &mut Counter::new()).unwrap();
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
        assert_eq!(x.to_f64(&mut Counter::new()).to_bits(), bits, "{value:e}");
    }
}

#[test]
fn cmp_f64_is_exact() {
    let two53 = 9_007_199_254_740_992.0;
    let above = from_i128((1 << 53) + 1);
    assert_eq!(
        above.to_f64(&mut Counter::new()),
        two53,
        "the BigInt rounds to the Number"
    );
    assert_eq!(
        above.cmp_f64(two53, &mut Counter::new()),
        Some(Ordering::Greater)
    );
    assert_eq!(
        from_i128(1 << 53).cmp_f64(two53, &mut Counter::new()),
        Some(Ordering::Equal)
    );
    assert_eq!(
        from_i128(-(1 << 53) - 1).cmp_f64(-two53, &mut Counter::new()),
        Some(Ordering::Less)
    );
    let huge = pow2(1024, false);
    assert_eq!(
        huge.cmp_f64(f64::MAX, &mut Counter::new()),
        Some(Ordering::Greater)
    );
    assert_eq!(
        huge.cmp_f64(f64::INFINITY, &mut Counter::new()),
        Some(Ordering::Less)
    );
    assert_eq!(
        pow2(1024, true).cmp_f64(-f64::MAX, &mut Counter::new()),
        Some(Ordering::Less)
    );
    assert_eq!(
        pow2(1024, true).cmp_f64(f64::NEG_INFINITY, &mut Counter::new()),
        Some(Ordering::Greater)
    );
    let max = sub(&huge, &pow2(971, false));
    assert_eq!(
        max.cmp_f64(f64::MAX, &mut Counter::new()),
        Some(Ordering::Equal)
    );
    assert_eq!(
        sub(&max, &from_i128(1)).cmp_f64(f64::MAX, &mut Counter::new()),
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
            from_i128(x).cmp_f64(value, &mut Counter::new()),
            expected,
            "{x} against {value:e}"
        );
    }
}

/// One operation against its cost: counted ≤ limb_ops ≤ 2 × counted + 64; the most limbs it
/// held at once, `peak`, with peak ≤ scratch_limbs + result_limbs ≤ 2 × peak + 64; and the
/// result's limbs and room within `result_limbs`.
fn assert_within(what: &str, counter: &Counter, cost: Cost, limbs: u64, room: u64) {
    let counted = counter.limb_ops();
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
    let peak = counter.peak_limbs();
    let held = cost.scratch_limbs + cost.result_limbs;
    assert!(
        peak <= held,
        "{what}: peak {peak} limbs > scratch {} + result {}",
        cost.scratch_limbs,
        cost.result_limbs
    );
    assert!(
        held <= 2 * peak + 64,
        "{what}: scratch {} + result {} > 2 × peak {peak} + 64",
        cost.scratch_limbs,
        cost.result_limbs
    );
    assert!(
        limbs <= cost.result_limbs,
        "{what}: result {limbs} limbs > {}",
        cost.result_limbs
    );
    assert!(
        room <= cost.result_limbs,
        "{what}: room {room} limbs > {}",
        cost.result_limbs
    );
}

fn limbs_of(x: &BigInt) -> u64 {
    x.limbs().len() as u64
}

/// [`assert_within`] of an operation whose result is a BigInt.
fn assert_value_within(what: &str, counter: &Counter, cost: Cost, value: &BigInt) {
    assert_within(what, counter, cost, limbs_of(value), value.room());
}

/// A String read by its scan and the value of what the scan found, equal to `expected`, against
/// the cost of its significant digits.
fn assert_string_within(text: &str, expected: &BigInt) {
    let units = units(text);
    let scanned = scan_string(&units).unwrap();
    let mut c = Counter::new();
    let value = scanned_value(scanned, &units, &mut c).unwrap();
    assert_eq!(&value, expected, "{:.60}", text);
    let what = format!(
        "the value of a String of {} units, {} digits in radix {}",
        units.len(),
        scanned.digits,
        scanned.radix
    );
    let cost = from_radix_digits_cost(scanned.digits, scanned.radix);
    assert_value_within(&what, &c, cost, &value);
}

/// A literal read by its scan and the value of what the scan found, as [`assert_string_within`].
fn assert_literal_within(text: &str, expected: &BigInt) {
    let bytes = text.as_bytes();
    let scanned = scan_literal(bytes).unwrap();
    let mut c = Counter::new();
    let value = scanned_value(scanned, bytes, &mut c).unwrap();
    assert_eq!(&value, expected, "{:.60}", text);
    let what = format!(
        "the value of a literal of {} bytes, {} digits in radix {}",
        bytes.len(),
        scanned.digits,
        scanned.radix
    );
    let cost = from_radix_digits_cost(scanned.digits, scanned.radix);
    assert_value_within(&what, &c, cost, &value);
}

/// The cost functions the cost test holds, by name. The test
/// `every_cost_function_is_held_by_the_cost_test` reads the module for every other.
const HELD_COSTS: [&str; 11] = [
    "add_cost",
    "cmp_f64_cost",
    "div_cost",
    "from_f64_cost",
    "from_radix_digits_cost",
    "mul_cost",
    "neg_cost",
    "rem_cost",
    "sub_cost",
    "to_f64_cost",
    "to_radix_cost",
];

/// The costs of the arithmetic of a pair of `a` and `b` limbs, of the Numbers of its first
/// operand, and of the text of its first operand in each of `radices`: both ways, and, in
/// radices 2 and 10, read back as a String and as a literal by a scan and its value.
fn assert_costs_bound(lcg: &mut Lcg, a: usize, b: usize, radices: &[u32]) {
    let (x, y) = pair(lcg, a, b);
    let (la, lb) = (a as u64, b as u64);
    let what = |op: &str| format!("{op} of {a} and {b} limbs");
    let mut c = Counter::new();
    let r = x.add(&y, &mut c).unwrap();
    assert_value_within(&what("add"), &c, add_cost(la, lb), &r);
    let mut c = Counter::new();
    let r = x.sub(&y, &mut c).unwrap();
    assert_value_within(&what("sub"), &c, sub_cost(la, lb), &r);
    let mut c = Counter::new();
    let r = x.mul(&y, &mut c).unwrap();
    assert_value_within(&what("mul"), &c, mul_cost(la, lb), &r);
    let mut c = Counter::new();
    let r = x.div(&y, &mut c).unwrap();
    assert_value_within(&what("div"), &c, div_cost(la, lb), &r);
    let mut c = Counter::new();
    let r = x.rem(&y, &mut c).unwrap();
    assert_value_within(&what("rem"), &c, rem_cost(la, lb), &r);
    let mut c = Counter::new();
    let r = x.neg(&mut c).unwrap();
    assert_value_within(&what("neg"), &c, neg_cost(la), &r);
    // The Numbers: 𝔽(ℝ(x)), the comparison with it and with Numbers whose bit length differs,
    // and NumberToBigInt of it.
    let mut c = Counter::new();
    let f = x.to_f64(&mut c);
    assert_within(&what("to_f64"), &c, to_f64_cost(la), 0, 0);
    for value in [f, -f, 1.0, f64::MAX, f64::MIN_POSITIVE, f64::NAN] {
        let mut c = Counter::new();
        let _ = x.cmp_f64(value, &mut c);
        assert_within(&what("cmp_f64"), &c, cmp_f64_cost(la), 0, 0);
    }
    if f.is_finite() {
        let mut c = Counter::new();
        let back = BigInt::from_f64(f, &mut c).unwrap().unwrap();
        assert_value_within(&what("from_f64"), &c, from_f64_cost(), &back);
    }
    for &radix in radices {
        let mut c = Counter::new();
        let s = x.to_radix(radix, &mut c).unwrap();
        let length = s.len() as u64;
        assert!(length <= to_radix_len(la, radix), "{}", what("to_radix"));
        let what_radix = format!("{} radix {radix}", what("to_radix"));
        let room = (s.capacity() as u64).div_ceil(8);
        assert_within(
            &what_radix,
            &c,
            to_radix_cost(la, radix),
            length.div_ceil(8),
            room,
        );
        let text = std::str::from_utf8(&s).unwrap();
        let unsigned = text.trim_start_matches('-');
        let digits = digit_values(unsigned);
        let mut c = Counter::new();
        let back = BigInt::from_radix_digits(radix, &digits, &mut c).unwrap();
        let what_radix = format!(
            "from_radix_digits of {} digits, radix {radix}",
            digits.len()
        );
        let cost = from_radix_digits_cost(digits.len() as u64, radix);
        assert_value_within(&what_radix, &c, cost, &back);
        match radix {
            10 => {
                assert_string_within(&format!("  {text}\t"), &x);
                assert_literal_within(unsigned, &abs(&x));
            }
            2 => {
                assert_string_within(&format!("\u{feff}0b{unsigned}"), &abs(&x));
                assert_literal_within(&format!("0B000{unsigned}"), &abs(&x));
            }
            _ => {}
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
    // than 1,975), so a text is charged by its significant digits exactly, never by a bound of
    // its length.
    assert!(from_radix_digits_cost(1_974, 8).limb_ops > from_radix_digits_cost(1_975, 8).limb_ops);
    // A zero operand, a zero divisor, zero in text and the Numbers of zero.
    let mut c = Counter::new();
    let zero = BigInt::zero().add(&BigInt::zero(), &mut c).unwrap();
    assert_value_within("add of zeros", &c, add_cost(0, 0), &zero);
    let mut c = Counter::new();
    let zero = BigInt::zero().mul(&pow2(100, true), &mut c).unwrap();
    assert_value_within("mul by zero", &c, mul_cost(0, 2), &zero);
    let mut c = Counter::new();
    assert_eq!(
        pow2(100, false).div(&BigInt::zero(), &mut c),
        Err(Division::ByZero)
    );
    assert_within("div by zero", &c, div_cost(2, 0), 0, 0);
    let mut c = Counter::new();
    let s = BigInt::zero().to_radix(10, &mut c).unwrap();
    assert_within("to_radix of zero", &c, to_radix_cost(0, 10), 1, 1);
    assert_eq!(s, b"0");
    assert_string_within(" -000 ", &BigInt::zero());
    assert_literal_within("0x0_0", &BigInt::zero());
    let mut c = Counter::new();
    assert_eq!(BigInt::zero().to_f64(&mut c).to_bits(), 0);
    assert_within("to_f64 of zero", &c, to_f64_cost(0), 0, 0);
    let mut c = Counter::new();
    let zero = BigInt::from_f64(-0.0, &mut c).unwrap().unwrap();
    assert_value_within("from_f64 of −0", &c, from_f64_cost(), &zero);
    let mut c = Counter::new();
    let one = BigInt::from_f64(1.0, &mut c).unwrap().unwrap();
    assert_value_within("from_f64 of 1", &c, from_f64_cost(), &one);
    let mut c = Counter::new();
    let max = BigInt::from_f64(f64::MAX, &mut c).unwrap().unwrap();
    assert_value_within("from_f64 of f64::MAX", &c, from_f64_cost(), &max);
}

/// Every `pub fn <name>_cost` of `bigint.rs` and of each file of `bigint/` is one the cost
/// test holds, and each name the cost test lists is such a function: a cost function added
/// later without a test fails here.
#[test]
fn every_cost_function_is_held_by_the_cost_test() {
    let sources = [
        ("bigint.rs", include_str!("../src/bigint.rs")),
        ("bigint/div.rs", include_str!("../src/bigint/div.rs")),
        ("bigint/mul.rs", include_str!("../src/bigint/mul.rs")),
        ("bigint/number.rs", include_str!("../src/bigint/number.rs")),
        ("bigint/radix.rs", include_str!("../src/bigint/radix.rs")),
        ("bigint/text.rs", include_str!("../src/bigint/text.rs")),
    ];
    // The files read above are the files of `bigint/`.
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bigint");
    let mut files: Vec<String> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|entry| format!("bigint/{}", entry.unwrap().file_name().to_str().unwrap()))
        .collect();
    files.sort();
    let read: Vec<&str> = sources.iter().skip(1).map(|&(file, _)| file).collect();
    assert_eq!(files, read, "the files of {}", directory.display());
    let mut found = Vec::new();
    for (file, source) in sources {
        for rest in source.split("pub fn ").skip(1) {
            let name: String = rest
                .chars()
                .take_while(|&c| c.is_ascii_alphanumeric() || c == '_')
                .collect();
            if name.ends_with("_cost") {
                assert!(
                    HELD_COSTS.contains(&name.as_str()),
                    "{file}: `{name}` is held by no test"
                );
                found.push(name);
            }
        }
    }
    found.sort();
    assert_eq!(found, HELD_COSTS, "the cost functions of the module");
}

/// A text costs what its significant digits cost: the white space, the sign, the prefix, the
/// separators and the leading zeros are the scan's, one step a unit, and add nothing to the
/// value's count.
#[test]
fn a_text_is_charged_by_its_significant_digits() {
    let read = |units: &[u16]| {
        let mut c = Counter::new();
        let value = bigint::string_to_bigint(units, &mut c).unwrap().unwrap();
        (value, c.limb_ops(), c.peak_limbs())
    };
    let one = read(&units("1"));
    assert_eq!(one.0, from_i128(1));
    let mut spaces = vec![0x20u16; 99_999];
    spaces.push(u16::from(b'1'));
    assert_eq!(read(&spaces), one, "1 after 99,999 units of white space");
    let mut zeros = vec![u16::from(b'0'); 100_000];
    zeros.push(u16::from(b'1'));
    assert_eq!(read(&zeros), one, "1 after 100,000 zeros");
    let mut c = Counter::new();
    let _ = bigint::literal_value(b"0b1", &mut c).unwrap().unwrap();
    let literal_one = (c.limb_ops(), c.peak_limbs());
    let long = format!("0b{}1", "0_".repeat(50_000));
    let mut c = Counter::new();
    let value = bigint::literal_value(long.as_bytes(), &mut c)
        .unwrap()
        .unwrap();
    assert_eq!(value, from_i128(1));
    assert_eq!(
        (c.limb_ops(), c.peak_limbs()),
        literal_one,
        "0b, 50,000 zeros with separators, 1"
    );
    // 200 texts of white space, a sign or a prefix, leading zeros, separators (literals) and
    // 1 to 2,500 digits: the value's count is at most the cost of the significant digits and
    // at least half of it minus 64.
    let space = [0x20u16, 0x09, 0xA0, 0x2028, 0xFEFF, 0x3000];
    let mut lcg = Lcg::new(10);
    for i in 0..200 {
        let radix = [2u32, 8, 10, 16][lcg.below(4) as usize];
        let n = lcg.length(1, 2_500);
        let digits: String = (0..n)
            .map(|j| {
                let low = u64::from(j == 0);
                let d = low + lcg.below(u64::from(radix) - low);
                char::from_digit(d as u32, radix).unwrap()
            })
            .collect();
        let prefix = match radix {
            2 => "0b",
            8 => "0O",
            16 => "0x",
            _ => "",
        };
        let leading = if radix == 10 && i % 2 == 1 {
            0
        } else {
            lcg.below(40) as usize
        };
        let body = format!("{}{digits}", "0".repeat(leading));
        let negative = radix == 10 && i % 2 == 0 && lcg.coin();
        let magnitude = from_digits(radix, &digits);
        let expected = if negative {
            magnitude.neg(&mut Counter::new()).unwrap()
        } else {
            magnitude
        };
        let (scanned, counted) = if i % 2 == 1 {
            // A literal: a separator between two digits now and then.
            let mut text = String::from(prefix);
            for (j, d) in body.chars().enumerate() {
                if j > 0 && lcg.below(4) == 0 {
                    text.push('_');
                }
                text.push(d);
            }
            let scanned = scan_literal(text.as_bytes()).unwrap();
            let mut c = Counter::new();
            let value = scanned_value(scanned, text.as_bytes(), &mut c).unwrap();
            assert_eq!(value, expected, "text {i}: {:.60}", text);
            (scanned, c.limb_ops())
        } else {
            let mut text: Vec<u16> = (0..lcg.below(5))
                .map(|_| space[lcg.below(6) as usize])
                .collect();
            let sign = match (negative, lcg.coin()) {
                (true, _) => "-",
                (false, true) if radix == 10 => "+",
                _ => "",
            };
            text.extend(units(&format!("{sign}{prefix}{body}")));
            text.extend((0..lcg.below(5)).map(|_| space[lcg.below(6) as usize]));
            let scanned = scan_string(&text).unwrap();
            let mut c = Counter::new();
            let value = scanned_value(scanned, &text, &mut c).unwrap();
            assert_eq!(value, expected, "text {i}");
            (scanned, c.limb_ops())
        };
        assert_eq!(
            (scanned.radix, scanned.digits, scanned.negative),
            (radix, n as u64, negative),
            "text {i}"
        );
        let cost = from_radix_digits_cost(scanned.digits, scanned.radix).limb_ops;
        assert!(counted <= cost, "text {i}: counted {counted} > cost {cost}");
        // counted ≥ cost / 2 − 64.
        assert!(
            2 * counted + 128 >= cost,
            "text {i}: counted {counted} < cost {cost} / 2 − 64"
        );
    }
    // What a scan answers where it stops.
    assert_eq!(scan_string(&units("")).map(|s| s.digits), Some(0));
    assert_eq!(scan_string(&units(" 0x")), None);
    assert_eq!(
        scan_literal(b"0x00f_f"),
        Some(Scanned {
            radix: 16,
            negative: false,
            digits: 2,
            start: 4,
            end: 7
        })
    );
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

/// The room a result keeps is at most the `result_limbs` of its operation's cost, for every
/// operation of the cost test, and a copy keeps room for its limbs alone (none for zero).
#[test]
fn a_result_keeps_no_more_room_than_its_limbs_need() {
    let check = |what: &str, value: &BigInt, cost: Cost| {
        assert!(
            value.room() <= cost.result_limbs,
            "{what}: room {} limbs > {}",
            value.room(),
            cost.result_limbs
        );
        let copy = value.try_clone().unwrap();
        assert_eq!(copy.room(), limbs_of(value), "{what}: the room of a copy");
        assert_eq!(&copy, value, "{what}: the copy");
    };
    // 1n read from 99,999 units of white space and a digit; a − a and a % b of 1,000 limbs.
    let spaced: Vec<u16> = std::iter::repeat_n(u16::from(b' '), 99_999)
        .chain([u16::from(b'1')])
        .collect();
    let scanned = scan_string(&spaced).unwrap();
    let one = scanned_value(scanned, &spaced, &mut Counter::new()).unwrap();
    assert_eq!(one.limbs(), &[1]);
    check(
        "1n read from 100,000 units",
        &one,
        from_radix_digits_cost(scanned.digits, scanned.radix),
    );
    let c = &mut Counter::new();
    let limbs: Vec<u64> = (1..=1_000u64).collect();
    let a = from_limbs(&limbs, false);
    let b = from_limbs(&limbs[..999], false);
    check(
        "a − a of 1,000 limbs",
        &a.sub(&a, c).unwrap(),
        sub_cost(1_000, 1_000),
    );
    check(
        "a % b of 1,000 by 999 limbs",
        &a.rem(&b, c).unwrap(),
        rem_cost(1_000, 999),
    );
    // Every operation of the cost test, for pairs of lengths and signs both ways.
    let mut lcg = Lcg::new(11);
    for (la, lb) in [
        (1, 1),
        (3, 2),
        (24, 24),
        (25, 12),
        (40, 100),
        (300, 150),
        (97, 300),
        (1_000, 999),
    ] {
        let (x, y) = pair(&mut lcg, la, lb);
        let (a, b) = (la as u64, lb as u64);
        for (x, y, a, b) in [(&x, &y, a, b), (&y, &x, b, a)] {
            check("add", &x.add(y, c).unwrap(), add_cost(a, b));
            check("sub", &x.sub(y, c).unwrap(), sub_cost(a, b));
            check("x − x", &x.sub(x, c).unwrap(), sub_cost(a, a));
            check("mul", &x.mul(y, c).unwrap(), mul_cost(a, b));
            check("div", &x.div(y, c).unwrap(), div_cost(a, b));
            check("rem", &x.rem(y, c).unwrap(), rem_cost(a, b));
            check("neg", &x.neg(c).unwrap(), neg_cost(a));
            if let Some(value) = from_f64(to_f64(x)) {
                check("from_f64", &value, from_f64_cost());
            }
            for radix in [2, 10, 36] {
                let s = x.to_radix(radix, c).unwrap();
                let room = (s.capacity() as u64).div_ceil(8);
                assert!(room <= to_radix_cost(a, radix).result_limbs, "to_radix");
                let s = String::from_utf8(s).unwrap();
                let digits = digit_values(s.trim_start_matches('-'));
                let back = BigInt::from_radix_digits(radix, &digits, c).unwrap();
                let cost = from_radix_digits_cost(digits.len() as u64, radix);
                check("from_radix_digits", &back, cost);
                if radix == 10 {
                    let (sign, magnitude) = s.split_at(usize::from(s.starts_with('-')));
                    let units = units(&format!("\t {sign}000{magnitude} "));
                    let scanned = scan_string(&units).unwrap();
                    let value = scanned_value(scanned, &units, c).unwrap();
                    check(
                        "a String's value",
                        &value,
                        from_radix_digits_cost(scanned.digits, 10),
                    );
                    let text = format!("0x0_{}", text(&abs(x), 16));
                    let scanned = scan_literal(text.as_bytes()).unwrap();
                    let value = scanned_value(scanned, text.as_bytes(), c).unwrap();
                    check(
                        "a literal's value",
                        &value,
                        from_radix_digits_cost(scanned.digits, 16),
                    );
                }
            }
        }
    }
    check("0n", &BigInt::zero(), Cost::default());
    assert_eq!(BigInt::zero().try_clone().unwrap().room(), 0);
}

// The cases below check against the oracle of `support/oracle.rs` on 32-bit digits, with
// operands of edge shapes.

#[derive(Clone, Debug, PartialEq, Eq)]
struct S {
    neg: bool,
    mag: o::Mag,
}

fn sg(neg: bool, mag: o::Mag) -> S {
    S {
        neg: neg && !mag.is_empty(),
        mag,
    }
}

/// The oracle's reading of a BigInt, checking its form: trimmed, and zero not negative.
fn s(x: &BigInt) -> S {
    assert_ne!(x.limbs().last(), Some(&0), "a zero limb at the top");
    assert!(!(x.is_zero() && x.is_negative()), "a negative zero");
    assert_eq!(x.is_zero(), x.limbs().is_empty());
    S {
        neg: x.is_negative(),
        mag: o::of_limbs(x.limbs()),
    }
}

fn big(x: &S) -> BigInt {
    from_limbs(&o::limbs(&x.mag), x.neg)
}

fn s_add(a: &S, b: &S) -> S {
    if a.neg == b.neg {
        return sg(a.neg, o::add(&a.mag, &b.mag));
    }
    match o::cmp(&a.mag, &b.mag) {
        Ordering::Less => sg(b.neg, o::sub(&b.mag, &a.mag)),
        _ => sg(a.neg, o::sub(&a.mag, &b.mag)),
    }
}

fn s_neg(a: &S) -> S {
    sg(!a.neg, a.mag.clone())
}

fn s_mul(a: &S, b: &S) -> S {
    sg(a.neg != b.neg, o::mul(&a.mag, &b.mag))
}

fn s_cmp(a: &S, b: &S) -> Ordering {
    match (a.neg, b.neg) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => o::cmp(&a.mag, &b.mag),
        (true, true) => o::cmp(&b.mag, &a.mag),
    }
}

/// Limbs of a kind: 0 all `u64::MAX`; 1 zeros under a top limb; 2 a top limb of 1; 3 a top
/// limb of 2^63; 5 `u64::MAX` and 0 in turn; 6 special limbs mixed with random ones; else
/// random.
fn shape(lcg: &mut Lcg, kind: u32, n: usize) -> Vec<u64> {
    let mut v: Vec<u64> = (0..n)
        .map(|i| match kind {
            0 => u64::MAX,
            1 => 0,
            5 => {
                if i % 2 == 0 {
                    u64::MAX
                } else {
                    0
                }
            }
            6 => match lcg.below(6) {
                0 => 0,
                1 => u64::MAX,
                2 => 1 << 63,
                3 => 1,
                4 => u64::MAX - 1,
                _ => lcg.next(),
            },
            _ => lcg.next(),
        })
        .collect();
    let fresh = lcg.next();
    if let Some(top) = v.last_mut() {
        *top = match kind {
            1 => fresh | 1,
            2 => 1,
            3 => 1 << 63,
            0 | 5 => u64::MAX,
            _ => (*top).max(1),
        };
    }
    v
}

fn shaped_operand(lcg: &mut Lcg, kind: u32, n: usize) -> BigInt {
    let negative = lcg.coin();
    let limbs = shape(lcg, kind, n);
    from_limbs(&limbs, negative)
}

/// One division against the oracle: |q|·|d| + |r| = |n|, |r| < |d|, the signs of 6.1.6.2.5
/// and .6, `div` and `rem` equal to `div_rem`, the count within both costs. Answers the
/// add-back steps and the limb operations counted.
fn check_div(x: &BigInt, y: &BigInt, what: &str) -> (u64, u64) {
    let mut c = Counter::new();
    let (q, r) = x.div_rem(y, &mut c).unwrap();
    let (sq, sr, sx, sy) = (s(&q), s(&r), s(x), s(y));
    assert!(
        o::add(&o::mul(&sq.mag, &sy.mag), &sr.mag) == sx.mag,
        "{what}: |q|·|d| + |r| ≠ |n|"
    );
    assert_eq!(
        o::cmp(&sr.mag, &sy.mag),
        Ordering::Less,
        "{what}: |r| ≥ |d|"
    );
    if !sq.mag.is_empty() {
        assert_eq!(sq.neg, sx.neg != sy.neg, "{what}: the sign of q");
    }
    if !sr.mag.is_empty() {
        assert_eq!(sr.neg, sx.neg, "{what}: the sign of r");
    }
    assert!(x.div(y, &mut Counter::new()).unwrap() == q, "{what}: div");
    assert!(x.rem(y, &mut Counter::new()).unwrap() == r, "{what}: rem");
    let (la, lb) = (x.limbs().len() as u64, y.limbs().len() as u64);
    let (dc, rc) = (bigint::div_cost(la, lb), bigint::rem_cost(la, lb));
    assert!(
        c.limb_ops() <= dc.limb_ops && c.limb_ops() <= rc.limb_ops,
        "{what}: counted {} > cost {}",
        c.limb_ops(),
        dc.limb_ops
    );
    assert!(q.limbs().len() as u64 <= dc.result_limbs, "{what}: q limbs");
    assert!(r.limbs().len() as u64 <= rc.result_limbs, "{what}: r limbs");
    let (qb, rb) = (
        bigint::div_bits(x.bit_len(), y.bit_len()),
        bigint::rem_bits(x.bit_len(), y.bit_len()),
    );
    assert!(
        qb.0 <= q.bit_len() && q.bit_len() <= qb.1,
        "{what}: div_bits"
    );
    assert!(
        rb.0 <= r.bit_len() && r.bit_len() <= rb.1,
        "{what}: rem_bits"
    );
    (c.add_backs(), c.limb_ops())
}

fn check_ops(x: &BigInt, y: &BigInt, what: &str) {
    let (sx, sy) = (s(x), s(y));
    let mut c = Counter::new();
    assert!(
        s(&x.add(y, &mut c).unwrap()) == s_add(&sx, &sy),
        "{what}: add"
    );
    assert!(
        s(&x.sub(y, &mut c).unwrap()) == s_add(&sx, &s_neg(&sy)),
        "{what}: sub"
    );
    assert!(s(&x.neg(&mut c).unwrap()) == s_neg(&sx), "{what}: neg");
    let product = x.mul(y, &mut c).unwrap();
    assert!(s(&product) == s_mul(&sx, &sy), "{what}: mul");
    for method in [Method::Schoolbook, Method::Karatsuba] {
        assert!(
            mul_with(method, x, y, &mut Counter::new()).unwrap() == product,
            "{what}: mul_with {method:?}"
        );
    }
    if !y.is_zero() {
        check_div(x, y, what);
    }
    if !x.is_zero() {
        check_div(y, x, &format!("{what} (swapped)"));
    }
    assert_eq!(x.cmp(y), s_cmp(&sx, &sy), "{what}: cmp");
}

const LENGTHS: [usize; 11] = [1, 2, 3, 23, 24, 25, 47, 48, 49, 96, 97];

#[test]
fn oracle_agrees_on_edge_shapes_and_lengths() {
    // Gate count: every row but the products of 48 and 97 limbs by 5,000 and the squares of
    // 500 limbs, which the full count adds (the operands are made in both, so each row reads
    // the same operands in either count).
    let full = full_counts();
    let mut lcg = Lcg::new(0xad01);
    for &la in &LENGTHS {
        for &lb in &LENGTHS {
            for (ka, kb) in [(0, 0), (1, 1), (2, 3), (3, 2), (4, 5)] {
                let x = shaped_operand(&mut lcg, ka, la);
                let y = shaped_operand(&mut lcg, kb, lb);
                check_ops(&x, &y, &format!("{la} × {lb} limbs, kinds {ka} {kb}"));
            }
        }
    }
    for (la, lb) in [
        (1, 5_000),
        (24, 5_000),
        (23, 5_000),
        (25, 49),
        (48, 5_000),
        (97, 5_000),
    ] {
        for (ka, kb) in [(0, 0), (4, 6), (3, 1)] {
            let x = shaped_operand(&mut lcg, ka, la);
            let y = shaped_operand(&mut lcg, kb, lb);
            if full || !matches!(la, 48 | 97) {
                check_ops(&x, &y, &format!("{la} × {lb} limbs, kinds {ka} {kb}"));
            }
        }
    }
    for n in [23, 24, 25, 47, 48, 49, 96, 97, 200, 500] {
        for kind in [0, 3, 4] {
            let x = shaped_operand(&mut lcg, kind, n);
            if n == 500 && !full {
                continue;
            }
            let square = x.mul(&x, &mut Counter::new()).unwrap();
            assert!(
                s(&square) == s_mul(&s(&x), &s(&x)),
                "square of {n} limbs, kind {kind}"
            );
        }
    }
}

#[test]
fn zero_is_never_negative_after_any_operation() {
    let z = |x: &BigInt, what: &str| {
        assert!(x.is_zero(), "{what}: not zero");
        assert!(!x.is_negative(), "{what}: a negative zero");
        assert!(x.limbs().is_empty(), "{what}: limbs");
        assert!(*x == BigInt::zero(), "{what}");
    };
    let c = &mut Counter::new();
    z(
        &BigInt::from_limbs(&[0, 0], true).unwrap(),
        "from_limbs([0, 0], true)",
    );
    z(
        &BigInt::from_limbs(&[], true).unwrap(),
        "from_limbs([], true)",
    );
    z(&BigInt::from_i64(0).unwrap(), "from_i64(0)");
    z(&BigInt::zero().neg(c).unwrap(), "−0n");
    let long_zero = BigInt::from_limbs(&[0; 100], true).unwrap();
    z(&long_zero, "100 zero limbs, negative");
    z(&long_zero.neg(c).unwrap(), "− of 100 zero limbs");
    let mut lcg = Lcg::new(0xad02);
    for n in [1, 2, 3, 24, 25, 97, 300] {
        for negative in [false, true] {
            let a = from_limbs(&shape(&mut lcg, 4, n), negative);
            let minus = a.neg(c).unwrap();
            z(&a.sub(&a, c).unwrap(), "a − a");
            z(&a.add(&minus, c).unwrap(), "a + (−a)");
            z(&minus.add(&a, c).unwrap(), "(−a) + a");
            z(&minus.sub(&minus, c).unwrap(), "(−a) − (−a)");
            z(&a.mul(&BigInt::zero(), c).unwrap(), "a × 0");
            z(&BigInt::zero().mul(&a, c).unwrap(), "0 × a");
            z(&minus.mul(&long_zero, c).unwrap(), "(−a) × 0");
            for method in [Method::Schoolbook, Method::Karatsuba] {
                z(
                    &mul_with(method, &minus, &long_zero, c).unwrap(),
                    "mul_with of 0",
                );
            }
            let d = from_limbs(&shape(&mut lcg, 4, (n / 2).max(1)), !negative);
            let p = a.mul(&d, c).unwrap();
            z(&p.rem(&d, c).unwrap(), "rem of a multiple, both signs");
            z(&p.rem(&a, c).unwrap(), "rem of a multiple by the other");
            z(
                &p.neg(c).unwrap().rem(&d, c).unwrap(),
                "rem of a negative multiple",
            );
            z(&BigInt::zero().div(&minus, c).unwrap(), "0 / (−a)");
            z(&BigInt::zero().rem(&minus, c).unwrap(), "0 % (−a)");
            let big_d = a
                .mul(&a, c)
                .unwrap()
                .add(&BigInt::from_u64(7).unwrap(), c)
                .unwrap();
            z(
                &minus.div(&big_d, c).unwrap(),
                "(−a) / (a² + 7): quotient 0",
            );
            z(
                &BigInt::from_i64(-1).unwrap().div(&big_d, c).unwrap(),
                "−1 / (a² + 7)",
            );
        }
    }
    z(
        &BigInt::from_f64(-0.0, &mut Counter::new())
            .unwrap()
            .unwrap(),
        "from_f64(−0)",
    );
    for text in [
        "-0",
        "-000",
        "  -0\t",
        "-0000000000000000000000000000000000000000",
    ] {
        z(&string_to_bigint(text).unwrap(), text);
    }
    z(
        &string_to_bigint(&format!("-{}", "0".repeat(2_000))).unwrap(),
        "−(2,000 zeros)",
    );
    for radix in [2, 10, 36] {
        for len in [1, 19, 24 * 19, 25 * 63, 2_000] {
            let zeros = vec![0u8; len];
            z(
                &BigInt::from_radix_digits(radix, &zeros, c).unwrap(),
                "zeros",
            );
        }
    }
    for text in ["0", "0x0", "0b0_0", "0o0"] {
        z(&literal(text).unwrap(), text);
    }
}

#[test]
fn division_corners_of_algorithm_d() {
    let mut lcg = Lcg::new(0xad03);
    let mut divisors: Vec<Vec<u64>> = vec![vec![1], vec![u64::MAX], vec![1 << 63], vec![3]];
    for k in 0..64 {
        divisors.push(vec![1u64 << k]);
    }
    for n in 2..=6 {
        divisors.push(vec![u64::MAX; n]);
        for top in [1, 1 << 63, (1 << 63) | 1, u64::MAX] {
            let mut zeros = vec![0; n];
            zeros[n - 1] = top;
            divisors.push(zeros);
            let mut random: Vec<u64> = (0..n).map(|_| lcg.next()).collect();
            random[n - 1] = top;
            divisors.push(random);
            let mut ones = vec![u64::MAX; n];
            ones[n - 1] = top;
            divisors.push(ones);
            let mut low = vec![0; n];
            low[0] = u64::MAX;
            low[n - 1] = top;
            divisors.push(low);
        }
    }
    let mut most_add_backs = 0;
    for v in &divisors {
        let n = v.len();
        let sv = o::of_limbs(v);
        let mut dividends: Vec<o::Mag> = vec![
            o::of_limbs(&shape(&mut lcg, 4, n.saturating_sub(1))),
            o::sub(&sv, &[1]),
            sv.clone(),
            o::add(&sv, &[1]),
            o::of_limbs(&vec![u64::MAX; n + 3]),
            o::shl_words(&[1], 2 * (n + 4)),
        ];
        for k in [2u64, 3, u64::MAX] {
            dividends.push(o::mul(&sv, &o::of_limbs(&[k])));
        }
        for m in [1, 2, 5] {
            // v·B^m − 1: every digit B − 1 and the remainder v − 1, whose top limb is the
            // divisor's: the estimate is the base before its correction.
            let shifted = o::shl_words(&sv, 2 * m);
            dividends.push(o::sub(&shifted, &[1]));
            dividends.push(o::add(&shifted, &o::sub(&sv, &[1])));
        }
        for extra in 0..=6 {
            dividends.push(o::of_limbs(&shape(&mut lcg, 6, n + extra)));
        }
        for (i, u) in dividends.iter().enumerate() {
            for (un, vn) in [(false, false), (true, false), (false, true), (true, true)] {
                let x = big(&sg(un, u.clone()));
                let y = from_limbs(v, vn);
                let (add_backs, _) =
                    check_div(&x, &y, &format!("{n}-limb divisor {v:x?}, dividend {i}"));
                most_add_backs = most_add_backs.max(add_backs);
            }
        }
    }
    // A divisor of two limbs: the estimate corrected by the third limb is exact, so no
    // digit is added back.
    for i in 0..3_000 {
        let v = shape(&mut lcg, 6, 2);
        let u = shape(&mut lcg, 6, 2 + i % 7);
        let (add_backs, _) = check_div(
            &from_limbs(&u, false),
            &from_limbs(&v, false),
            "two-limb divisor",
        );
        assert_eq!(
            add_backs, 0,
            "an add-back with a two-limb divisor {v:x?}, dividend {u:x?}"
        );
    }
    eprintln!("division corners: at most {most_add_backs} add-back step(s) in one division");
}

/// The dividend limbs, from the top, that make the most add-back steps of a divisor of
/// three limbs: each next limb chosen from a few, by the counter of the division so far.
#[test]
fn add_back_steps_searched_digit_by_digit() {
    let candidates = [0u64, 1, 1 << 63, u64::MAX, (1 << 63) - 1, u64::MAX - 1];
    let mut best = (0u64, 1u64, Vec::new(), Vec::new());
    let mut total = (0u64, 0u64);
    for v0 in [0, 1, 1 << 63, u64::MAX] {
        for v1 in [0, 1, u64::MAX] {
            for v2 in [1 << 63, (1 << 63) + 1, u64::MAX] {
                let v = vec![v0, v1, v2];
                for start in [vec![0, 0, 1 << 63, 1], vec![v0, v1, v2]] {
                    let mut u = start;
                    for _ in 0..40 {
                        let mut pick = (0u64, 0u64);
                        for &cand in &candidates {
                            let mut t = u.clone();
                            t.insert(0, cand);
                            let mut c = Counter::new();
                            let _ = from_limbs(&t, false)
                                .div(&from_limbs(&v, false), &mut c)
                                .unwrap();
                            if c.add_backs() > pick.0 {
                                pick = (c.add_backs(), cand);
                            }
                        }
                        u.insert(0, pick.1);
                    }
                    let x = from_limbs(&u, false);
                    let y = from_limbs(&v, false);
                    let (add_backs, _) =
                        check_div(&x, &y, &format!("searched dividend for {v:x?}"));
                    let digits = (x.limbs().len() - 2) as u64;
                    total = (total.0 + add_backs, total.1 + digits);
                    if add_backs * best.1 > best.0 * digits {
                        best = (add_backs, digits, v.clone(), u.clone());
                    }
                }
            }
        }
    }
    eprintln!(
        "add-back search: best {} of {} digits for divisor {:x?}; {} of {} digits over all",
        best.0, best.1, best.2, total.0, total.1
    );
    assert!(best.0 >= 1, "the search found no add-back step");
}

#[test]
fn division_of_10000_pairs_in_all_four_sign_pairs() {
    let mut lcg = Lcg::new(0xad04);
    let mut add_backs = 0;
    for i in 0..10_000 {
        let nb = lcg.length(1, 10);
        let na = lcg.length(nb.saturating_sub(1).max(1), nb + 8);
        let (un, vn) = [(false, false), (true, false), (false, true), (true, true)][i % 4];
        let x = from_limbs(&shape(&mut lcg, 6, na), un);
        let y = from_limbs(&shape(&mut lcg, 6, nb), vn);
        add_backs += check_div(&x, &y, &format!("pair {i}: {na} by {nb} limbs")).0;
    }
    eprintln!("10,000 pairs: {add_backs} add-back step(s)");
}

fn chunk_digits(radix: u32) -> usize {
    let (mut k, mut big) = (0, 1u64);
    while let Some(next) = big.checked_mul(u64::from(radix)) {
        big = next;
        k += 1;
    }
    k
}

fn digits_text(digits: &[u8]) -> String {
    let first = digits
        .iter()
        .position(|&d| d != 0)
        .unwrap_or(digits.len() - 1);
    digits[first..]
        .iter()
        .map(|&d| char::from_digit(u32::from(d), 36).unwrap())
        .collect()
}

#[test]
fn text_both_ways_across_the_cut_in_every_radix() {
    let mut lcg = Lcg::new(0xad05);
    for radix in 2..=36u32 {
        let k = chunk_digits(radix);
        let r = radix as u8;
        for c in [23usize, 24, 25, 48, 49, 97] {
            let low = 1usize << ((usize::BITS - 1 - c.leading_zeros()) - 1);
            let mut patterns: Vec<Vec<u8>> = Vec::new();
            for len in [(c - 1) * k + 1, c * k] {
                let mut power = vec![0u8; len];
                power[0] = 1;
                patterns.push(power);
                patterns.push(vec![r - 1; len]);
                let mut random: Vec<u8> = (0..len)
                    .map(|_| lcg.below(u64::from(radix)) as u8)
                    .collect();
                random[0] = 1 + lcg.below(u64::from(radix) - 1) as u8;
                patterns.push(random);
            }
            let len = c * k;
            let mut half_zero: Vec<u8> = (0..len)
                .map(|_| lcg.below(u64::from(radix)) as u8)
                .collect();
            half_zero[0] = r - 1;
            for d in &mut half_zero[len - low * k..] {
                *d = 0;
            }
            patterns.push(half_zero.clone());
            *half_zero.last_mut().unwrap() = 1;
            patterns.push(half_zero);
            for (p, digits) in patterns.iter().enumerate() {
                let what = format!("radix {radix}, {c} chunks, pattern {p}");
                let x = big(&sg(false, o::from_digits(radix, digits)));
                let expected = digits_text(digits);
                assert!(text(&x, radix) == expected, "{what}: to_radix");
                let minus = x.neg(&mut Counter::new()).unwrap();
                assert!(
                    text(&minus, radix) == format!("-{expected}"),
                    "{what}: to_radix of −x"
                );
                let back = BigInt::from_radix_digits(radix, digits, &mut Counter::new()).unwrap();
                assert!(back == x, "{what}: from_radix_digits");
                let zeros: Vec<usize> = if c == 24 {
                    vec![1, k + 1, 24 * k]
                } else {
                    vec![1, k + 1]
                };
                for &z in &zeros {
                    let mut padded = vec![0u8; z];
                    padded.extend_from_slice(digits);
                    let back =
                        BigInt::from_radix_digits(radix, &padded, &mut Counter::new()).unwrap();
                    assert!(back == x, "{what}: {z} leading zeros");
                }
            }
        }
        for len in [1, k, 23 * k, 24 * k, 25 * k, 97 * k] {
            let zero =
                BigInt::from_radix_digits(radix, &vec![0; len], &mut Counter::new()).unwrap();
            assert!(
                zero.is_zero() && !zero.is_negative(),
                "radix {radix}: {len} zeros"
            );
        }
        assert!(
            BigInt::from_radix_digits(radix, &[], &mut Counter::new())
                .unwrap()
                .is_zero()
        );
        for d in 0..r {
            let one = BigInt::from_radix_digits(radix, &[d], &mut Counter::new()).unwrap();
            assert!(
                one == BigInt::from_u64(u64::from(d)).unwrap(),
                "radix {radix}, digit {d}"
            );
        }
    }
    // Outside the contract: a digit at or above the radix is read as radix − 1, and a radix
    // outside 2 to 36 is taken as the nearest; neither panics.
    let read = |radix: u32, digits: &[u8]| {
        BigInt::from_radix_digits(radix, digits, &mut Counter::new()).unwrap()
    };
    assert!(read(10, &[10]) == BigInt::from_u64(9).unwrap());
    assert!(read(2, &[35, 0]) == BigInt::from_u64(2).unwrap());
    let seven = BigInt::from_u64(7).unwrap();
    for radix in [0, 1, 37, 255, u32::MAX] {
        let _ = read(radix, &[1, 2, 3]);
        let _ = seven.to_radix(radix, &mut Counter::new()).unwrap();
    }
    assert_eq!(text(&seven, 0), "111");
    assert_eq!(text(&seven, 1), "111");
    assert_eq!(text(&seven, 37), "7");
}

#[test]
fn decimal_text_of_ten_to_the_k_and_its_neighbours_to_20000() {
    let mut ks: Vec<u64> = (0..=60).collect();
    for m in [
        23u64, 24, 25, 31, 32, 33, 47, 48, 49, 63, 64, 65, 96, 97, 127, 128, 129, 255, 256, 257,
        511, 512, 513, 1_023, 1_024, 1_025,
    ] {
        ks.extend([19 * m - 1, 19 * m, 19 * m + 1]);
    }
    // Gate count: k to 19·1,025 + 1 and 10,000; the full count adds 19,999 and 20,000.
    ks.extend([5_000, 10_000]);
    if full_counts() {
        ks.extend([19_999, 20_000]);
    }
    ks.sort_unstable();
    ks.dedup();
    let started = Instant::now();
    let (mut power, mut at) = (vec![1u32], 0u64);
    let one = BigInt::from_u64(1).unwrap();
    for &k in &ks {
        while at + 9 <= k {
            power = o::mul_small_add(&power, 1_000_000_000, 0);
            at += 9;
        }
        while at < k {
            power = o::mul_small_add(&power, 10, 0);
            at += 1;
        }
        let x = big(&sg(false, power.clone()));
        let zeros = "0".repeat(k as usize);
        assert!(text(&x, 10) == format!("1{zeros}"), "10^{k}");
        let read =
            BigInt::from_radix_digits(10, &digit_values(&format!("1{zeros}")), &mut Counter::new())
                .unwrap();
        assert!(read == x, "10^{k} read back");
        if k > 0 {
            let above = x.add(&one, &mut Counter::new()).unwrap();
            assert!(
                text(&above, 10) == format!("1{}1", "0".repeat(k as usize - 1)),
                "10^{k} + 1"
            );
            let below = x.sub(&one, &mut Counter::new()).unwrap();
            assert!(text(&below, 10) == "9".repeat(k as usize), "10^{k} − 1");
        }
    }
    eprintln!(
        "10^k ± 1 for {} values of k to 20,000: {:?}",
        ks.len(),
        started.elapsed()
    );
}

const WHITE_SPACE: [u16; 25] = [
    0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004,
    0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF,
];

#[test]
fn string_to_bigint_against_the_grammar_of_the_draft() {
    let twelve = BigInt::from_u64(12).unwrap();
    let minus_seven = BigInt::from_i64(-7).unwrap();
    let u = |s: &str| units(s);
    for &w in &WHITE_SPACE {
        let mut t = vec![w];
        t.extend(u("12"));
        t.push(w);
        assert!(
            read_units(&t) == Some(twelve.try_clone().unwrap()),
            "{w:#x} at both ends"
        );
        let mut t = vec![w, w];
        t.extend(u("-7"));
        t.extend([w, w]);
        assert!(
            read_units(&t) == Some(minus_seven.try_clone().unwrap()),
            "{w:#x} around −7"
        );
        assert!(read_units(&[w]).unwrap().is_zero(), "{w:#x} alone");
        for inside in [
            vec![u16::from(b'1'), w, u16::from(b'2')],
            vec![u16::from(b'-'), w, u16::from(b'1')],
            vec![u16::from(b'0'), u16::from(b'x'), w, u16::from(b'1')],
        ] {
            assert!(read_units(&inside).is_none(), "{w:#x} inside");
        }
    }
    for not_space in [0x180Eu16, 0x200B, 0x85, 0x1C, 0x1F, 0x2060, 0xFFFE, 0x00] {
        assert!(
            read_units(&[not_space, u16::from(b'1')]).is_none(),
            "{not_space:#x} before"
        );
        assert!(
            read_units(&[u16::from(b'1'), not_space]).is_none(),
            "{not_space:#x} after"
        );
    }
    for (text, expected) in [
        ("0X1F", 31i64),
        ("00", 0),
        ("-0", 0),
        ("+0", 0),
        ("0B1", 1),
        ("0O7", 7),
        ("0xFfFf", 65_535),
        ("-9", -9),
    ] {
        assert!(
            string_to_bigint(text) == Some(BigInt::from_i64(expected).unwrap()),
            "{text:?}"
        );
    }
    for text in [
        "+0x1",
        "0b",
        "0b2",
        "0o8",
        "-",
        "+",
        "- 1",
        "1 2",
        "\u{661}",
        "0x-1",
        "-0x0",
        "0X",
        "+-1",
        "1n",
        "0x 1",
        "00x1",
        "0b1n",
        "1e0",
        "Infinity",
        "+Infinity",
    ] {
        assert!(string_to_bigint(text).is_none(), "{text:?}");
    }
    for lone in [
        vec![0xD800u16],
        vec![0xD800, u16::from(b'1')],
        vec![u16::from(b'1'), 0xDC00],
        vec![0xDFFF],
    ] {
        assert!(read_units(&lone).is_none(), "{lone:x?}");
    }
    // 100,000 units: of white space, of zeros, of ones (9·x + 1 = 10^100,000).
    let n = 100_000;
    assert!(read_units(&vec![0x20; n]).unwrap().is_zero());
    assert!(read_units(&vec![0x3000; n]).unwrap().is_zero());
    assert!(read_units(&vec![u16::from(b'0'); n]).unwrap().is_zero());
    let ones = read_units(&vec![u16::from(b'1'); n]).unwrap();
    let c = &mut Counter::new();
    let mut power = BigInt::from_u64(1).unwrap();
    let mut base = BigInt::from_u64(10).unwrap();
    let mut e = n;
    while e > 0 {
        if e & 1 == 1 {
            power = power.mul(&base, c).unwrap();
        }
        base = base.mul(&base, c).unwrap();
        e >>= 1;
    }
    let nine = BigInt::from_u64(9).unwrap();
    let back = ones
        .mul(&nine, c)
        .unwrap()
        .add(&BigInt::from_u64(1).unwrap(), c)
        .unwrap();
    assert!(back == power, "9 × (100,000 ones) + 1 ≠ 10^100,000");
    // What white space costs: one digit after 99,999 spaces against the digit alone.
    let mut padded = vec![0x20u16; n - 1];
    padded.push(u16::from(b'1'));
    let mut c_padded = Counter::new();
    let one = bigint::string_to_bigint(&padded, &mut c_padded)
        .unwrap()
        .unwrap();
    assert!(one == BigInt::from_u64(1).unwrap());
    let mut c_alone = Counter::new();
    let _ = bigint::string_to_bigint(&u("1"), &mut c_alone).unwrap();
    eprintln!(
        "string_to_bigint: 99,999 spaces and \"1\" counted {} limb operations, \"1\" alone {}",
        c_padded.limb_ops(),
        c_alone.limb_ops()
    );
    assert_eq!(
        c_padded.limb_ops(),
        c_alone.limb_ops(),
        "white space adds no limb operation"
    );
}

#[test]
fn literal_value_of_texts_the_lexer_never_sends() {
    for (text, expected) in [
        ("0", 0u64),
        ("1_000", 1_000),
        ("0X1F", 31),
        ("0B1", 1),
        ("0O7", 7),
        ("0xAbC", 0xabc),
        ("1_0_0", 100),
    ] {
        assert!(
            literal(text) == Some(BigInt::from_u64(expected).unwrap()),
            "{text:?}"
        );
    }
    for text in [
        "00", "08", "0_0", "0x_1", "0X_1", "1__0", "1_", "_", "0b_", "0x1_", "0x", "0X", "0o",
        "_1", "0b12", "0o9", "1a", "0xg", "+1", "-0", " 0", "0 ", "1n", "1.0", "0.5",
    ] {
        assert!(literal(text).is_none(), "{text:?}");
    }
}

fn check_to_f64(x: &BigInt, what: &str) -> f64 {
    let got = x.to_f64(&mut Counter::new());
    let expected = o::to_f64(x.is_negative(), &o::of_limbs(x.limbs()));
    assert!(
        got.to_bits() == expected.to_bits(),
        "{what}: {got:e} against {expected:e}"
    );
    got
}

#[test]
fn to_f64_against_exact_rounding_at_every_binade_edge() {
    let c = &mut Counter::new();
    let p = |k: u64| big(&sg(false, o::pow2(k)));
    let one = BigInt::from_u64(1).unwrap();
    for k in 52..=1_100u64 {
        let two_k = p(k);
        let mut values = vec![
            two_k.try_clone().unwrap(),
            two_k.sub(&one, c).unwrap(),
            two_k.add(&one, c).unwrap(),
        ];
        if k >= 53 {
            let tie = two_k.add(&p(k - 53), c).unwrap();
            values.push(tie.sub(&one, c).unwrap());
            values.push(tie.add(&one, c).unwrap());
            values.push(
                two_k
                    .add(&p(k - 53), c)
                    .unwrap()
                    .add(&p(k - 52), c)
                    .unwrap(),
            );
            values.push(tie);
        }
        for x in values {
            check_to_f64(&x, &format!("near 2^{k}"));
            check_to_f64(&x.neg(c).unwrap(), &format!("near −2^{k}"));
        }
    }
    // The largest that rounds to f64::MAX, the smallest that gives ∞, and a tie whose sticky
    // bit is bit 0 of 2,000 limbs.
    let boundary = p(1024).sub(&p(970), c).unwrap();
    assert_eq!(
        check_to_f64(&boundary.sub(&one, c).unwrap(), "below the boundary"),
        f64::MAX
    );
    assert_eq!(check_to_f64(&boundary, "the boundary"), f64::INFINITY);
    let wide = 64 * 2_000 - 1;
    let tie = p(wide).add(&p(wide - 53), c).unwrap();
    check_to_f64(&tie, "a tie of 2,000 limbs");
    check_to_f64(
        &tie.add(&one, c).unwrap().neg(c).unwrap(),
        "a sticky tie of 2,000 limbs",
    );
    let finite = p(1000).add(&p(1000 - 53), c).unwrap();
    assert_eq!(
        check_to_f64(&finite, "tie at 2^1000"),
        f64::from_bits(2023 << 52)
    );
    let sticky = finite.add(&one, c).unwrap();
    assert_eq!(
        check_to_f64(&sticky, "sticky tie at 2^1000"),
        f64::from_bits((2023 << 52) | 1)
    );
}

#[test]
fn to_f64_from_f64_and_cmp_f64_agree_on_10000_values() {
    let mut lcg = Lcg::new(0xad06);
    for i in 0..10_000 {
        let n = lcg.length(1, 18);
        let kind = [4, 6, 0, 1, 2, 3][i % 6];
        let mut limbs = shape(&mut lcg, kind, n);
        let shift = lcg.below(64) as u32;
        if let Some(top) = limbs.last_mut() {
            *top = (*top >> shift).max(1);
        }
        let x = from_limbs(&limbs, lcg.coin());
        let f = check_to_f64(&x, &format!("value {i}"));
        if f.is_infinite() {
            assert_eq!(
                x.cmp_f64(f, &mut Counter::new()),
                Some(if f > 0.0 {
                    Ordering::Less
                } else {
                    Ordering::Greater
                })
            );
            continue;
        }
        let y = BigInt::from_f64(f, &mut Counter::new())
            .unwrap()
            .expect("an integral Number");
        assert_eq!(
            y.cmp_f64(f, &mut Counter::new()),
            Some(Ordering::Equal),
            "value {i}: from_f64 then cmp_f64"
        );
        assert_eq!(
            y.to_f64(&mut Counter::new()).to_bits(),
            f.to_bits(),
            "value {i}: from_f64 then to_f64"
        );
        assert_eq!(
            x.cmp_f64(f, &mut Counter::new()),
            Some(x.cmp(&y)),
            "value {i}: cmp_f64 against cmp"
        );
    }
}

#[test]
fn from_f64_of_powers_subnormals_and_edges() {
    let p = |k: u64, negative: bool| big(&sg(negative, o::pow2(k)));
    let mut f = 1.0f64;
    for k in 0..=1_023u64 {
        assert!(
            BigInt::from_f64(f, &mut Counter::new()).unwrap() == Some(p(k, false)),
            "2^{k}"
        );
        assert!(
            BigInt::from_f64(-f, &mut Counter::new()).unwrap() == Some(p(k, true)),
            "−2^{k}"
        );
        f *= 2.0;
    }
    let mut f = 0.5f64;
    while f > 0.0 {
        assert!(
            BigInt::from_f64(f, &mut Counter::new()).unwrap().is_none(),
            "{f:e}"
        );
        assert!(
            BigInt::from_f64(-f, &mut Counter::new()).unwrap().is_none(),
            "−{f:e}"
        );
        f /= 2.0;
    }
    for bits in [1u64, 2, 0x000F_FFFF_FFFF_FFFF, 0x0008_0000_0000_0000] {
        assert!(
            BigInt::from_f64(f64::from_bits(bits), &mut Counter::new())
                .unwrap()
                .is_none(),
            "subnormal {bits:#x}"
        );
    }
    let two53 = 9_007_199_254_740_992.0f64;
    assert!(
        BigInt::from_f64(two53 - 1.0, &mut Counter::new()).unwrap()
            == Some(BigInt::from_u64((1 << 53) - 1).unwrap())
    );
    assert!(
        BigInt::from_f64(two53 + 2.0, &mut Counter::new()).unwrap()
            == Some(BigInt::from_u64((1 << 53) + 2).unwrap())
    );
    assert!(
        BigInt::from_f64(2_251_799_813_685_248.5f64, &mut Counter::new())
            .unwrap()
            .is_none()
    );
    let max = BigInt::from_f64(f64::MAX, &mut Counter::new())
        .unwrap()
        .unwrap();
    assert!(s(&max) == sg(false, o::sub(&o::pow2(1024), &o::pow2(971))));
}

#[test]
fn cmp_f64_at_rounding_and_fraction_edges() {
    let c = &mut Counter::new();
    let from = |v: i64| BigInt::from_i64(v).unwrap();
    // 2^53 + 1 rounds down, 2^53 + 3 rounds up.
    let down = BigInt::from_u64((1 << 53) + 1).unwrap();
    let up = BigInt::from_u64((1 << 53) + 3).unwrap();
    assert_eq!(
        down.cmp_f64(down.to_f64(&mut Counter::new()), &mut Counter::new()),
        Some(Ordering::Greater)
    );
    assert_eq!(
        up.cmp_f64(up.to_f64(&mut Counter::new()), &mut Counter::new()),
        Some(Ordering::Less)
    );
    assert_eq!(
        down.neg(c)
            .unwrap()
            .cmp_f64(-down.to_f64(&mut Counter::new()), &mut Counter::new()),
        Some(Ordering::Less)
    );
    assert_eq!(
        up.neg(c)
            .unwrap()
            .cmp_f64(-up.to_f64(&mut Counter::new()), &mut Counter::new()),
        Some(Ordering::Greater)
    );
    let tiny = f64::from_bits(1);
    for (x, value, expected) in [
        (1, 1.5, Some(Ordering::Less)),
        (-1, -0.5, Some(Ordering::Less)),
        (0, -0.0, Some(Ordering::Equal)),
        (0, tiny, Some(Ordering::Less)),
        (0, -tiny, Some(Ordering::Greater)),
        (1, tiny, Some(Ordering::Greater)),
        (-1, -tiny, Some(Ordering::Less)),
        (-1, tiny, Some(Ordering::Less)),
        (2, 2.5, Some(Ordering::Less)),
        (3, 2.5, Some(Ordering::Greater)),
        (-3, -2.5, Some(Ordering::Less)),
        (0, f64::INFINITY, Some(Ordering::Less)),
        (0, f64::NEG_INFINITY, Some(Ordering::Greater)),
        (0, f64::NAN, None),
        (-5, -f64::NAN, None),
    ] {
        assert_eq!(
            from(x).cmp_f64(value, &mut Counter::new()),
            expected,
            "{x} against {value:e}"
        );
    }
    // A value of 2,000 limbs against f64::MAX and ∞, both signs.
    let wide = big(&sg(false, o::pow2(64 * 2_000 - 1)));
    assert_eq!(
        wide.cmp_f64(f64::MAX, &mut Counter::new()),
        Some(Ordering::Greater)
    );
    assert_eq!(
        wide.cmp_f64(f64::INFINITY, &mut Counter::new()),
        Some(Ordering::Less)
    );
    assert_eq!(
        wide.neg(c).unwrap().cmp_f64(-f64::MAX, &mut Counter::new()),
        Some(Ordering::Less)
    );
}

fn mul_counted(x: &BigInt, y: &BigInt) -> u64 {
    let mut c = Counter::new();
    let _ = x.mul(y, &mut c).unwrap();
    c.limb_ops()
}

#[test]
fn costs_bound_long_unbalanced_and_worst_shapes() {
    let mut lcg = Lcg::new(0xad07);
    let ratio = |what: &str, counted: u64, cost: u64| {
        assert!(counted <= cost, "{what}: counted {counted} > cost {cost}");
        if cost > 2 * counted + 64 {
            eprintln!("{what}: cost {cost} > 2 × counted {counted} + 64");
        }
    };
    for (a, b) in [
        (1, 5_000),
        (24, 5_000),
        (25, 49),
        (23, 5_000),
        (200, 200),
        (500, 500),
        (1_000, 1_000),
        (200, 1_000),
        (1_000, 24),
        (4_096, 25),
    ] {
        for kind in [4, 1] {
            let x = shaped_operand(&mut lcg, kind, a);
            let y = shaped_operand(&mut lcg, kind, b);
            let counted = mul_counted(&x, &y);
            let cost = bigint::mul_cost(a as u64, b as u64);
            assert_eq!(counted, cost.limb_ops, "mul {a} × {b}, kind {kind}");
            for (method, count) in [
                (
                    Method::Schoolbook,
                    bigint::schoolbook_mul_count(a as u64, b as u64),
                ),
                (
                    Method::Karatsuba,
                    bigint::karatsuba_mul_count(a as u64, b as u64),
                ),
            ] {
                let mut c = Counter::new();
                let _ = mul_with(method, &x, &y, &mut c).unwrap();
                assert_eq!(c.limb_ops(), count, "{method:?} {a} × {b}");
            }
        }
    }
    for (a, b) in [
        (2_000, 1_000),
        (4_000, 100),
        (3_000, 2_999),
        (2_000, 2),
        (2_000, 1),
    ] {
        let x = shaped_operand(&mut lcg, 0, a);
        let y = shaped_operand(&mut lcg, 3, b);
        let (_, counted) = check_div(&x, &y, &format!("{a} by {b} limbs"));
        ratio(
            &format!("div {a} by {b}"),
            counted,
            bigint::div_cost(a as u64, b as u64).limb_ops,
        );
    }
    for radix in [2, 3, 10, 36] {
        for n in (1..=64).chain([300, 1_000, 2_000]) {
            if n == 2_000 && radix != 10 {
                continue;
            }
            let x = from_limbs(&vec![u64::MAX; n], true);
            let mut c = Counter::new();
            let t = x.to_radix(radix, &mut c).unwrap();
            assert!(t.len() as u64 <= bigint::to_radix_len(n as u64, radix));
            let cost = bigint::to_radix_cost(n as u64, radix);
            ratio(
                &format!("to_radix {n} limbs of u64::MAX, radix {radix}"),
                c.limb_ops(),
                cost.limb_ops,
            );
            assert!((t.len() as u64).div_ceil(8) <= cost.result_limbs);
        }
    }
    // Where the cost of reading digits is not monotone, a text of that length is bounded by
    // the cost of its significant digits for every split into white space and digits, and
    // counts what those digits count alone.
    let mut dips = Vec::new();
    for radix in [2u32, 8, 10, 16] {
        let mut previous = bigint::from_radix_digits_cost(1, radix).limb_ops;
        for d in 2..=5_000u64 {
            let cost = bigint::from_radix_digits_cost(d, radix).limb_ops;
            if cost < previous {
                dips.push((radix, d - 1));
            }
            previous = cost;
        }
    }
    eprintln!(
        "from_radix_digits_cost falls at {} lengths to 5,000; the first {:?}",
        dips.len(),
        &dips[..dips.len().min(8)]
    );
    for &(radix, d) in dips.iter().step_by((dips.len() / 12).max(1)) {
        let len = d as usize;
        let digit = if radix == 16 { b'f' } else { b'1' };
        let prefix = match radix {
            2 => "0b",
            8 => "0o",
            16 => "0x",
            _ => "",
        };
        let mut counts = Vec::new();
        for spaces in [0, 1, len / 2, len - 1] {
            let mut t = vec![0x20u16; spaces];
            if len - spaces < prefix.len() + 1 {
                continue;
            }
            t.extend(units(prefix));
            while t.len() < len {
                t.push(u16::from(digit));
            }
            let mut c = Counter::new();
            let _ = bigint::string_to_bigint(&t, &mut c).unwrap().unwrap();
            let scanned = bigint::scan_string(&t).unwrap();
            ratio(
                &format!("string_to_bigint of {len} units, {spaces} spaces"),
                c.limb_ops(),
                bigint::from_radix_digits_cost(scanned.digits, radix).limb_ops,
            );
            let mut alone = Counter::new();
            let ones = vec![1u8; scanned.digits as usize];
            let _ = BigInt::from_radix_digits(radix, &ones, &mut alone).unwrap();
            counts.push((c.limb_ops(), alone.limb_ops()));
        }
        assert!(
            counts.iter().all(|&(text, digits)| text == digits),
            "radix {radix}, {len} units: a text counts other than its digits {counts:?}"
        );
        let mut c = Counter::new();
        let _ = BigInt::from_radix_digits(radix, &vec![1; len], &mut c).unwrap();
        ratio(
            &format!("from_radix_digits of {len} digits, radix {radix}"),
            c.limb_ops(),
            bigint::from_radix_digits_cost(d, radix).limb_ops,
        );
    }
}

#[test]
fn each_bit_bound_is_reached_on_edge_shapes() {
    // Each bound of each `_bits` function, by name, and whether a result reached it.
    let mut reached: Vec<(&str, bool)> = [
        "add like lower",
        "add like upper",
        "add opposite lower",
        "add opposite upper",
        "sub like lower",
        "sub like upper",
        "sub opposite lower",
        "sub opposite upper",
        "mul lower",
        "mul upper",
        "div lower",
        "div upper",
        "rem lower",
        "rem upper",
        "from_radix_digits lower",
        "from_radix_digits upper",
    ]
    .map(|name| (name, false))
    .to_vec();
    let mut mark = |name: &str, hit: bool| {
        let slot = reached.iter_mut().find(|(n, _)| *n == name).unwrap();
        slot.1 |= hit;
    };
    let mut lcg = Lcg::new(0xad08);
    for &la in &LENGTHS {
        for &lb in &LENGTHS {
            for (ka, kb) in [(0, 0), (1, 1), (2, 3), (3, 2), (4, 5), (0, 2)] {
                for _ in 0..2 {
                    let x = shaped_operand(&mut lcg, ka, la);
                    let y = shaped_operand(&mut lcg, kb, lb);
                    let (a, b) = (x.bit_len(), y.bit_len());
                    let same = x.is_negative() == y.is_negative();
                    let signs = if same { "like" } else { "opposite" };
                    let c = &mut Counter::new();
                    let sum = x.add(&y, c).unwrap().bit_len();
                    let (lo, hi) = bigint::add_bits(a, b, same);
                    assert!(lo <= sum && sum <= hi, "add {a} {b}");
                    mark(&format!("add {signs} lower"), sum == lo);
                    mark(&format!("add {signs} upper"), sum == hi);
                    let difference = x.sub(&y, c).unwrap().bit_len();
                    let (lo, hi) = bigint::sub_bits(a, b, same);
                    assert!(lo <= difference && difference <= hi, "sub {a} {b}");
                    mark(&format!("sub {signs} lower"), difference == lo);
                    mark(&format!("sub {signs} upper"), difference == hi);
                    let product = x.mul(&y, c).unwrap().bit_len();
                    let (lo, hi) = bigint::mul_bits(a, b);
                    assert!(lo <= product && product <= hi, "mul {a} {b}");
                    mark("mul lower", product == lo);
                    mark("mul upper", product == hi);
                    let q = x.div(&y, c).unwrap().bit_len();
                    let (lo, hi) = bigint::div_bits(a, b);
                    assert!(lo <= q && q <= hi);
                    if a >= b {
                        mark("div lower", q == lo);
                        mark("div upper", q == hi);
                    }
                    let r = x.rem(&y, c).unwrap().bit_len();
                    let (lo, hi) = bigint::rem_bits(a, b);
                    assert!(lo <= r && r <= hi);
                    mark("rem lower", r == lo);
                    mark("rem upper", r == hi);
                }
            }
        }
    }
    // The value of digits whose first is not 0: a power of the radix and the largest of as
    // many digits, in radices 2, 10 and 32, at 1 to 200 digits.
    for radix in [2u32, 10, 32] {
        let top = char::from_digit(radix - 1, radix).unwrap();
        for n in 1..=200usize {
            for digits in [format!("1{}", "0".repeat(n - 1)), top.to_string().repeat(n)] {
                let bits = from_digits(radix, &digits).bit_len();
                let (lo, hi) = bigint::from_radix_digits_bits(n as u64, radix);
                assert!(lo <= bits && bits <= hi, "{n} digits in radix {radix}");
                mark("from_radix_digits lower", bits == lo);
                mark("from_radix_digits upper", bits == hi);
            }
        }
    }
    let missed: Vec<&str> = reached
        .iter()
        .filter(|(_, hit)| !hit)
        .map(|&(name, _)| name)
        .collect();
    assert!(missed.is_empty(), "bounds no result reached: {missed:?}");
    // |a − b| is at most the larger: the upper bound of opposite signs is max(a, b).
    for a in 0..=200u64 {
        for b in 0..=200u64 {
            assert_eq!(bigint::add_bits(a, b, false), (0, a.max(b)), "{a} {b}");
            assert_eq!(bigint::sub_bits(a, b, true), (0, a.max(b)), "{a} {b}");
        }
    }
}

type Probe = fn(u64, u64);

/// Each cost, count, length and bit function answers at the ends of `u64` without a panic; one
/// that does not end is stopped by the runner's bound of 60 s.
#[test]
fn cost_and_bit_functions_at_the_ends_of_u64() {
    // Gate count: the ends 0, 1, 2^63 and u64::MAX; the full count adds u64::MAX − 1.
    let ends: &[u64] = if full_counts() {
        &[0, 1, 1 << 63, u64::MAX - 1, u64::MAX]
    } else {
        &[0, 1, 1 << 63, u64::MAX]
    };
    let probes: [(&str, Probe); 22] = [
        ("neg_cost", |a, _| {
            std::hint::black_box(bigint::neg_cost(a));
        }),
        ("add_cost", |a, b| {
            std::hint::black_box(bigint::add_cost(a, b));
        }),
        ("sub_cost", |a, b| {
            std::hint::black_box(bigint::sub_cost(a, b));
        }),
        ("add_bits", |a, b| {
            std::hint::black_box((bigint::add_bits(a, b, true), bigint::add_bits(a, b, false)));
        }),
        ("sub_bits", |a, b| {
            std::hint::black_box((bigint::sub_bits(a, b, true), bigint::sub_bits(a, b, false)));
        }),
        ("mul_bits", |a, b| {
            std::hint::black_box(bigint::mul_bits(a, b));
        }),
        ("schoolbook_mul_count", |a, b| {
            std::hint::black_box(bigint::schoolbook_mul_count(a, b));
        }),
        ("div_cost", |a, b| {
            std::hint::black_box(bigint::div_cost(a, b));
        }),
        ("rem_cost", |a, b| {
            std::hint::black_box(bigint::rem_cost(a, b));
        }),
        ("div_bits", |a, b| {
            std::hint::black_box(bigint::div_bits(a, b));
        }),
        ("rem_bits", |a, b| {
            std::hint::black_box(bigint::rem_bits(a, b));
        }),
        ("to_radix_len", |a, _| {
            std::hint::black_box([2, 10, 36].map(|r| bigint::to_radix_len(a, r)));
        }),
        ("from_radix_digits_bits", |a, _| {
            std::hint::black_box([2, 10, 36].map(|r| bigint::from_radix_digits_bits(a, r)));
        }),
        ("to_f64_cost", |a, _| {
            std::hint::black_box(bigint::to_f64_cost(a));
        }),
        ("cmp_f64_cost", |a, _| {
            std::hint::black_box(bigint::cmp_f64_cost(a));
        }),
        ("from_f64_cost", |_, _| {
            std::hint::black_box(bigint::from_f64_cost());
        }),
        ("mul_cost", |a, b| {
            std::hint::black_box(bigint::mul_cost(a, b));
        }),
        ("karatsuba_mul_count", |a, b| {
            std::hint::black_box(bigint::karatsuba_mul_count(a, b));
        }),
        ("to_radix_cost", |a, _| {
            std::hint::black_box([2, 10, 36].map(|r| bigint::to_radix_cost(a, r)));
        }),
        ("from_radix_digits_cost", |a, _| {
            std::hint::black_box([2, 10, 36].map(|r| bigint::from_radix_digits_cost(a, r)));
        }),
        // The cost of a String's value and of a literal's: their digits in their radices.
        ("from_radix_digits_cost of the text forms", |a, _| {
            std::hint::black_box([8, 16].map(|r| bigint::from_radix_digits_cost(a, r)));
        }),
        ("from_radix_digits_bits of the text forms", |a, _| {
            std::hint::black_box([8, 16].map(|r| bigint::from_radix_digits_bits(a, r)));
        }),
    ];
    let mut failures = Vec::new();
    for (name, probe) in probes {
        for &a in ends {
            for &b in ends {
                if std::panic::catch_unwind(move || probe(a, b)).is_err() {
                    failures.push(format!("{name}({a}, {b}): panicked"));
                }
            }
        }
    }
    for failure in &failures {
        eprintln!("{failure}");
    }
    assert!(
        failures.is_empty(),
        "{} probe(s) failed: {failures:?}",
        failures.len()
    );
    // What they answer there: the counts saturate, they do not wrap.
    let max = u64::MAX;
    assert_eq!(bigint::mul_cost(max, max).limb_ops, max);
    assert_eq!(bigint::karatsuba_mul_count(max, max), max);
    assert_eq!(bigint::karatsuba_mul_count(1 << 63, 2), max);
    assert_eq!(bigint::mul_cost(max, 1).limb_ops, max);
    assert_eq!(bigint::to_radix_cost(max, 10).limb_ops, max);
    assert_eq!(bigint::from_radix_digits_cost(max, 10).limb_ops, max);
    assert_eq!(bigint::div_cost(max, 2).limb_ops, max);
    assert_eq!(bigint::add_bits(max, 1, true), (max, max));
}

#[test]
fn what_a_cost_function_costs_at_large_lengths() {
    // Gate count: the shortest and the longest of each list; the full count adds those between
    // (2^14 and 2^16 limbs for mul_cost, 2^18 for the two text costs).
    let full = full_counts();
    let ends = |list: &[u64]| -> Vec<u64> {
        list.iter()
            .enumerate()
            .filter(|&(i, _)| full || i == 0 || i + 1 == list.len())
            .map(|(_, &n)| n)
            .collect()
    };
    for n in ends(&[1 << 12, 1 << 14, 1 << 16, 1 << 18]) {
        let started = Instant::now();
        let cost = bigint::mul_cost(n, n);
        eprintln!(
            "mul_cost({n}, {n}) = {} limb ops: {:?}",
            cost.limb_ops,
            started.elapsed()
        );
    }
    for len in ends(&[1 << 16, 1 << 18, 1 << 20]) {
        let started = Instant::now();
        let cost = bigint::from_radix_digits_cost(len, 10);
        eprintln!(
            "from_radix_digits_cost({len}, 10) = {} limb ops: {:?}",
            cost.limb_ops,
            started.elapsed()
        );
    }
    for limbs in ends(&[1 << 16, 1 << 18, 1 << 20]) {
        let started = Instant::now();
        let cost = bigint::to_radix_cost(limbs, 10);
        eprintln!(
            "to_radix_cost({limbs}, 10) = {} limb ops: {:?}",
            cost.limb_ops,
            started.elapsed()
        );
    }
}

/// The steps the recursive cost functions evaluate at 2^10, 2^20, 2^40 and 2^63 limbs (or
/// digits), read from their counting variants, against bounds of their recursions in the bit
/// length L of the argument.
#[test]
fn cost_functions_evaluate_polylogarithmically_many_steps() {
    // A product of a and b limbs (L the bit length of the longer) is a chain of links, the
    // longer length at most halved, rounded up, from one to the next: at most L + 1 links. A
    // link evaluates one step and the squares of at most one level chain, of at most 4 lengths
    // a level; a level evaluates one step and one for each length, and a level is below
    // another only while its longest is at least 24, which takes at most L − 3 levels. So a
    // product evaluates at most (L + 1)·(1 + 5L) steps.
    let product = |l: u64| (l + 1) * (1 + 5 * l);
    // The text of c chunks (L its bit length) makes the powers, one product of squares for each
    // of at most L of them, and writes along a chain of at most 2L cuts of high parts and at
    // most L full powers, each evaluated once and calling two parts: at most
    // L·(1 + 1 + 5L) + 1 + 2·3L steps.
    let text = |l: u64| l * (2 + 5 * l) + 1 + 6 * l;
    // The value of c chunks reads along the same cuts, and each cut evaluated also costs a
    // product: at most text(L) + 3L·product(L) steps.
    let value = |l: u64| text(l) + 3 * l * product(l);
    let bit_length = |n: u64| u64::from(64 - n.leading_zeros());
    let mut table = Vec::new();
    for n in [1u64 << 10, 1 << 20, 1 << 40, 1 << 63] {
        let l = bit_length(n);
        for (a, b) in [
            (n, n),
            (n, n / 2),
            (n, n / 3 + 1),
            (n, 1_000),
            (n, 25),
            (n, n - 1),
        ] {
            let mut steps = 0;
            let _ = bigint::karatsuba_mul_count_with_steps(a, b, &mut steps);
            assert!(
                steps <= product(l),
                "karatsuba_mul_count({a}, {b}): {steps} steps > {}",
                product(l)
            );
            let mut steps = 0;
            let _ = bigint::mul_cost_with_steps(a, b, &mut steps);
            assert!(
                steps <= product(l),
                "mul_cost({a}, {b}): {steps} steps > {}",
                product(l)
            );
            table.push(("mul_cost", a, b, steps));
        }
        for radix in [2, 10, 36] {
            // Chunks of at least 57 bits: c ≤ 64n/57 + 1 < 2n + 1, of at most L + 1 bits.
            let mut steps = 0;
            let _ = bigint::to_radix_cost_with_steps(n, radix, &mut steps);
            assert!(
                steps <= text(l + 1),
                "to_radix_cost({n}, {radix}): {steps} steps > {}",
                text(l + 1)
            );
            table.push(("to_radix_cost", n, u64::from(radix), steps));
            // c = ⌈n / k⌉ chunks of the digits, at most L bits.
            let mut steps = 0;
            let _ = bigint::from_radix_digits_cost_with_steps(n, radix, &mut steps);
            assert!(
                steps <= value(l),
                "from_radix_digits_cost({n}, {radix}): {steps} steps > {}",
                value(l)
            );
            table.push(("from_radix_digits_cost", n, u64::from(radix), steps));
        }
    }
    for (name, a, b, steps) in table {
        eprintln!("{name}({a}, {b}): {steps} steps");
    }
}

/// The count of `karatsuba_mul_count`'s recursion with the method of each product chosen by
/// `choose`, written from the code of `mul.rs`.
fn kara(a: u64, b: u64, choose: &mut dyn FnMut(u64, u64) -> u64) -> u64 {
    let (a, b) = (a.max(b), a.min(b));
    if b == 0 {
        return 0;
    }
    if b == 1 {
        return a;
    }
    let h = a - a / 2;
    if b <= h {
        let (full, last) = (a / b, a % b);
        let slices = full + u64::from(last != 0);
        return full * choose(b, b) + choose(last, b) + a + slices * b - 2 * b;
    }
    choose(h, h) + choose(a - h, b - h) + choose(h + 1, h + 1) + 2 * h + 2 * (2 * h + 2) + a + b - h
}

fn best(a: u64, b: u64, memo: &mut HashMap<(u64, u64), u64>) -> u64 {
    let key = (a.max(b), a.min(b));
    if let Some(&v) = memo.get(&key) {
        return v;
    }
    let school = a * b;
    let v = if key.1 < 4 {
        school
    } else {
        school.min(kara(a, b, &mut |x, y| best(x, y, memo)))
    };
    memo.insert(key, v);
    v
}

#[test]
fn the_count_functions_beyond_96_and_where_karatsuba_counts_more() {
    // 2·a·b + 64 for every pair to 300 and for every length to 4,096 against 1 to 48. Gate count:
    // the lengths to 1,024 against 1 to 48; the full count adds 1,025 to 4,096.
    let longest = if full_counts() { 4_096 } else { 1_024 };
    for a in 1..=300u64 {
        for b in 1..=300u64 {
            assert!(
                bigint::karatsuba_mul_count(a, b) <= 2 * a * b + 64,
                "Karatsuba {a} × {b}"
            );
        }
    }
    for a in 1..=longest {
        for b in 1..=48u64 {
            assert!(
                bigint::karatsuba_mul_count(a, b) <= 2 * a * b + 64,
                "Karatsuba {a} × {b}"
            );
            assert!(
                bigint::mul_cost(a, b).limb_ops <= 2 * a * b + 64,
                "mul_cost {a} × {b}"
            );
        }
    }
    // The mirror of the recursion agrees with the count function.
    let t = KARATSUBA_THRESHOLD;
    let mut by_threshold = |x: u64, y: u64| -> u64 {
        if x.min(y) >= t {
            bigint::karatsuba_mul_count(x, y)
        } else {
            x * y
        }
    };
    for (a, b) in [
        (200, 200),
        (500, 500),
        (1_000, 1_000),
        (1_000, 200),
        (999, 500),
        (5_000, 24),
        (4_096, 4_095),
    ] {
        assert_eq!(
            kara(a, b, &mut by_threshold),
            bigint::karatsuba_mul_count(a, b),
            "{a} × {b}"
        );
    }
    let more: Vec<u64> = (t..=4_096)
        .filter(|&n| bigint::karatsuba_mul_count(n, n) > bigint::schoolbook_mul_count(n, n))
        .collect();
    let mut memo = HashMap::new();
    let cheaper = (t..=4_096)
        .filter(|&n| best(n, n, &mut memo) < bigint::mul_cost(n, n).limb_ops)
        .count();
    eprintln!(
        "lengths 24 to 4,096 where Karatsuba counts more than schoolbook: {} {:?}; lengths where choosing each product by the two counts counts fewer than mul: {cheaper}",
        more.len(),
        more
    );
}
