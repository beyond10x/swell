//! The binary16 format and the element codecs of the binary types, tested without an engine
//! (`#sec-math.f16round`, `#sec-rawbytestonumeric`, `#sec-numerictorawbytes`, `#sec-toint8` to
//! `#sec-tobiguint64`, `#table-the-typedarray-constructors`).
//!
//! The expected bytes are written out by hand from the formats: two's complement for the
//! integers, IEEE 754 binary16, binary32 and binary64 for the floats.

use swell_num::bigint::BigInt;
use swell_num::element::{
    ElementType, decode_bigint_bits, decode_number, encode_bigint, encode_number, to_element_number,
};
use swell_num::float16::{f16_bits_to_f64, f16round, f64_to_f16_bits};

const ALL: [ElementType; 12] = [
    ElementType::Int8,
    ElementType::Uint8,
    ElementType::Uint8Clamped,
    ElementType::Int16,
    ElementType::Uint16,
    ElementType::Int32,
    ElementType::Uint32,
    ElementType::BigInt64,
    ElementType::BigUint64,
    ElementType::Float16,
    ElementType::Float32,
    ElementType::Float64,
];

#[test]
fn every_binary16_pattern_round_trips_through_f64() {
    for pattern in 0..=u16::MAX {
        let value = f16_bits_to_f64(pattern);
        let back = f64_to_f16_bits(value);
        let is_nan = pattern & 0x7c00 == 0x7c00 && pattern & 0x03ff != 0;
        if is_nan {
            assert!(value.is_nan(), "pattern {pattern:#06x}");
            assert_eq!(back, 0x7e00, "pattern {pattern:#06x}");
        } else {
            assert!(!value.is_nan(), "pattern {pattern:#06x}");
            assert_eq!(back, pattern, "pattern {pattern:#06x}");
            assert_eq!(f16round(value).to_bits(), value.to_bits());
        }
    }
    assert_eq!(f16_bits_to_f64(0x0001), 2f64.powi(-24));
    assert_eq!(f16_bits_to_f64(0x7bff), 65504.0);
    assert_eq!(f16_bits_to_f64(0x3c00), 1.0);
    assert_eq!(f16_bits_to_f64(0xc000), -2.0);
    assert!(f16_bits_to_f64(0x8000).is_sign_negative());
    assert_eq!(f16_bits_to_f64(0x8000), 0.0);
    assert_eq!(f16_bits_to_f64(0x7c00), f64::INFINITY);
    assert_eq!(f16_bits_to_f64(0xfc00), f64::NEG_INFINITY);
}

#[test]
fn f64_to_f16_rounds_at_the_boundaries_once() {
    // The largest finite value is 65504; the tie to 65536 goes to the even neighbour, the
    // infinity.
    assert_eq!(f64_to_f16_bits(65504.0), 0x7bff);
    assert_eq!(f64_to_f16_bits(65519.99), 0x7bff);
    assert_eq!(f64_to_f16_bits(65520.0), 0x7c00);
    assert_eq!(f64_to_f16_bits(-65520.0), 0xfc00);
    assert_eq!(f64_to_f16_bits(1e300), 0x7c00);
    assert_eq!(f64_to_f16_bits(f64::INFINITY), 0x7c00);
    assert_eq!(f64_to_f16_bits(f64::NEG_INFINITY), 0xfc00);
    assert_eq!(f64_to_f16_bits(f64::NAN), 0x7e00);
    assert_eq!(f64_to_f16_bits(-f64::NAN), 0x7e00);
    // The smallest subnormal, its half (a tie to the even 0), a hair above its half, and the
    // value 2^-25 of the same boundary.
    let tiny = 2f64.powi(-24);
    assert_eq!(f64_to_f16_bits(tiny), 0x0001);
    assert_eq!(f64_to_f16_bits(tiny / 2.0), 0x0000);
    assert_eq!(f64_to_f16_bits(2f64.powi(-25)), 0x0000);
    assert_eq!(f64_to_f16_bits(-(2f64.powi(-25))), 0x8000);
    assert_eq!(f64_to_f16_bits(tiny / 2.0 * (1.0 + 2f64.powi(-52))), 0x0001);
    assert_eq!(f64_to_f16_bits(tiny * 1.5), 0x0002);
    assert_eq!(f64_to_f16_bits(tiny * 2.5), 0x0002);
    assert_eq!(f64_to_f16_bits(5e-324), 0x0000);
    assert_eq!(f64_to_f16_bits(0.0), 0x0000);
    assert_eq!(f64_to_f16_bits(-0.0), 0x8000);
    // The smallest normal, and the largest subnormal rounding up to it.
    assert_eq!(f64_to_f16_bits(2f64.powi(-14)), 0x0400);
    assert_eq!(f64_to_f16_bits(2f64.powi(-14) - tiny / 2.0), 0x0400);
    assert_eq!(f64_to_f16_bits(2f64.powi(-14) - tiny), 0x03ff);
    // 1 + 2^-11 is the tie between 1 and 1 + 2^-10: to the even 1. A hair above it must go
    // up; through binary32 the hair is lost and the value would go down.
    let tie = 1.0 + 2f64.powi(-11);
    let above = tie + 2f64.powi(-40);
    assert_eq!(f64_to_f16_bits(tie), 0x3c00);
    assert_eq!(f64_to_f16_bits(above), 0x3c01);
    assert_eq!(f64::from(above as f32), tie);
    // The tie above an odd neighbour goes up: 1 + 3 * 2^-11 between 1 + 2^-10 and 1 + 2^-9.
    assert_eq!(f64_to_f16_bits(1.0 + 3.0 * 2f64.powi(-11)), 0x3c02);
    assert_eq!(f16round(above), 1.0 + 2f64.powi(-10));
    assert_eq!(f16round(0.1), f16_bits_to_f64(0x2e66));
    assert!(f16round(f64::NAN).is_nan());
    assert!(f16round(-0.0).is_sign_negative());
    assert_eq!(f16round(65520.0), f64::INFINITY);
}

fn number_bytes(kind: ElementType, value: f64, little: bool) -> Vec<u8> {
    let mut out = vec![0xaa; kind.size()];
    assert_eq!(encode_number(kind, value, little, &mut out), Some(()));
    out
}

fn bigint_bytes(kind: ElementType, value: &BigInt, little: bool) -> Vec<u8> {
    let mut out = vec![0xaa; kind.size()];
    assert_eq!(encode_bigint(kind, value, little, &mut out), Some(()));
    out
}

#[test]
fn each_element_type_encodes_and_decodes_in_both_byte_orders() {
    use ElementType::*;
    let sizes = [1, 1, 1, 2, 2, 4, 4, 8, 8, 2, 4, 8];
    let names = [
        "Int8Array",
        "Uint8Array",
        "Uint8ClampedArray",
        "Int16Array",
        "Uint16Array",
        "Int32Array",
        "Uint32Array",
        "BigInt64Array",
        "BigUint64Array",
        "Float16Array",
        "Float32Array",
        "Float64Array",
    ];
    for (i, kind) in ALL.into_iter().enumerate() {
        assert_eq!(kind.size(), sizes[i]);
        assert_eq!(kind.name(), names[i]);
        assert_eq!(kind.is_bigint(), matches!(kind, BigInt64 | BigUint64));
    }

    // A value per type, in both byte orders, and back.
    let cases: [(ElementType, f64, &[u8]); 8] = [
        (Int8, -2.0, &[0xfe]),
        (Uint8, 200.0, &[0xc8]),
        (Int16, -2.0, &[0xfe, 0xff]),
        (Uint16, 0x1234 as f64, &[0x34, 0x12]),
        (Int32, -2.0, &[0xfe, 0xff, 0xff, 0xff]),
        (Uint32, 0x1234_5678u32 as f64, &[0x78, 0x56, 0x34, 0x12]),
        (Float16, 1.5, &[0x00, 0x3e]),
        (Float32, 1.5, &[0x00, 0x00, 0xc0, 0x3f]),
    ];
    for (kind, value, little) in cases {
        assert_eq!(number_bytes(kind, value, true), little, "{kind:?}");
        let mut big = little.to_vec();
        big.reverse();
        assert_eq!(number_bytes(kind, value, false), big, "{kind:?}");
        assert_eq!(decode_number(kind, little, true), Some(value), "{kind:?}");
        assert_eq!(decode_number(kind, &big, false), Some(value), "{kind:?}");
    }
    let one_and_half = [0, 0, 0, 0, 0, 0, 0xf8, 0x3f];
    assert_eq!(number_bytes(Float64, 1.5, true), one_and_half);
    assert_eq!(
        number_bytes(Float64, 1.5, false),
        [0x3f, 0xf8, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(decode_number(Float64, &one_and_half, true), Some(1.5));
    assert_eq!(number_bytes(Uint8Clamped, 77.0, true), [77]);
    assert_eq!(decode_number(Uint8Clamped, &[77], false), Some(77.0));

    // A longer slice is written at its start and read from its start.
    let mut long = [0xaa; 6];
    assert_eq!(
        encode_number(Int16, 0x0102 as f64, false, &mut long),
        Some(())
    );
    assert_eq!(long, [0x01, 0x02, 0xaa, 0xaa, 0xaa, 0xaa]);
    assert_eq!(decode_number(Int16, &long, false), Some(258.0));

    // Modulo 2^n, truncation toward zero, NaN and the infinities to 0.
    assert_eq!(to_element_number(Int8, 128.0), -128.0);
    assert_eq!(to_element_number(Int8, 255.9), -1.0);
    assert_eq!(to_element_number(Int8, -129.0), 127.0);
    assert_eq!(to_element_number(Uint8, 256.0), 0.0);
    assert_eq!(to_element_number(Uint8, -1.5), 255.0);
    assert_eq!(to_element_number(Int16, 32768.0), -32768.0);
    assert_eq!(to_element_number(Uint16, -1.0), 65535.0);
    assert_eq!(to_element_number(Int32, 2147483648.0), -2147483648.0);
    assert_eq!(to_element_number(Int32, 4294967296.0 * 3.0 + 5.0), 5.0);
    assert_eq!(to_element_number(Uint32, -1.0), 4294967295.0);
    assert_eq!(to_element_number(Uint32, 1e300), 0.0);
    assert_eq!(to_element_number(Uint32, 2f64.powi(80) + 7.0), 0.0);
    assert_eq!(to_element_number(Uint32, 2f64.powi(40) + 7.0), 7.0);
    for kind in [Int8, Uint8, Int16, Uint16, Int32, Uint32] {
        assert_eq!(to_element_number(kind, f64::NAN), 0.0, "{kind:?}");
        assert_eq!(to_element_number(kind, f64::INFINITY), 0.0, "{kind:?}");
        assert_eq!(to_element_number(kind, 0.4), 0.0, "{kind:?}");
    }
    assert_eq!(to_element_number(Uint8Clamped, f64::NAN), 0.0);
    assert_eq!(to_element_number(Uint8Clamped, f64::INFINITY), 255.0);
    assert_eq!(to_element_number(Float32, 0.1), f64::from(0.1f32));
    assert_eq!(to_element_number(Float16, 0.1), f16_bits_to_f64(0x2e66));
    assert_eq!(to_element_number(Float64, 0.1), 0.1);

    // -1 into every unsigned type.
    assert_eq!(number_bytes(Uint8, -1.0, true), [0xff]);
    assert_eq!(number_bytes(Uint16, -1.0, false), [0xff, 0xff]);
    assert_eq!(number_bytes(Uint32, -1.0, true), [0xff; 4]);
    assert_eq!(decode_number(Uint32, &[0xff; 4], true), Some(4294967295.0));
    let minus_one = BigInt::from_i64(-1).unwrap();
    assert_eq!(bigint_bytes(BigUint64, &minus_one, true), [0xff; 8]);
    assert_eq!(
        decode_bigint_bits(BigUint64, &[0xff; 8], false),
        Some(u64::MAX)
    );
    assert_eq!(
        decode_bigint_bits(BigInt64, &[0xff; 8], false),
        Some(u64::MAX)
    );
    assert_eq!(
        decode_bigint_bits(BigInt64, &[0xff; 8], true).map(u64::cast_signed),
        Some(-1)
    );

    // Uint8Clamped: ties go to the even neighbour, the ends clamp.
    let clamped = [
        (-5.0, 0.0),
        (-0.0, 0.0),
        (0.5, 0.0),
        (0.5000000000000001, 1.0),
        (0.49999999999999994, 0.0),
        (1.5, 2.0),
        (2.5, 2.0),
        (3.5, 4.0),
        (253.5, 254.0),
        (254.5, 254.0),
        (254.5000000000001, 255.0),
        (254.6, 255.0),
        (255.0, 255.0),
        (255.5, 255.0),
        (1e300, 255.0),
        (f64::INFINITY, 255.0),
        (f64::NEG_INFINITY, 0.0),
        (f64::NAN, 0.0),
        (5e-324, 0.0),
        (100.4, 100.0),
        (100.6, 101.0),
    ];
    for (input, want) in clamped {
        assert_eq!(to_element_number(Uint8Clamped, input), want, "{input}");
        assert_eq!(
            number_bytes(Uint8Clamped, input, true),
            [want as u8],
            "{input}"
        );
    }

    // A NaN is the canonical quiet NaN of its width.
    assert_eq!(number_bytes(Float16, f64::NAN, true), [0x00, 0x7e]);
    assert_eq!(number_bytes(Float32, -f64::NAN, false), [0x7f, 0xc0, 0, 0]);
    assert_eq!(
        number_bytes(Float64, f64::from_bits(0xfff8_0000_dead_beef), true),
        [0, 0, 0, 0, 0, 0, 0xf8, 0x7f]
    );
    assert!(decode_number(Float16, &[0x01, 0x7c], true).is_some_and(f64::is_nan));
    assert!(decode_number(Float32, &[0, 0, 0xc0, 0x7f], true).is_some_and(f64::is_nan));
    assert!(decode_number(Float64, &[1, 0, 0, 0, 0, 0, 0xf0, 0x7f], true).is_some_and(f64::is_nan));
    // Float32 overflows to infinity, and rounds to nearest even.
    assert_eq!(number_bytes(Float32, 1e300, true), [0, 0, 0x80, 0x7f]);
    assert_eq!(number_bytes(Float32, -0.0, true), [0, 0, 0, 0x80]);
    assert_eq!(
        number_bytes(Float32, 1.0 + 2f64.powi(-24), true),
        [0, 0, 0x80, 0x3f]
    );
    assert_eq!(
        number_bytes(Float32, 1.0 + 3.0 * 2f64.powi(-24), true),
        [2, 0, 0x80, 0x3f]
    );

    // The BigInt types: 2^53 into BigInt64, the low 64 bits of larger and negative values.
    let two_53 = BigInt::from_u64(1 << 53).unwrap();
    assert_eq!(
        bigint_bytes(BigInt64, &two_53, true),
        [0, 0, 0, 0, 0, 0, 0x20, 0]
    );
    assert_eq!(
        bigint_bytes(BigInt64, &two_53, false),
        [0, 0x20, 0, 0, 0, 0, 0, 0]
    );
    let minus_two = BigInt::from_i64(-2).unwrap();
    assert_eq!(
        bigint_bytes(BigInt64, &minus_two, true),
        [0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
    );
    assert_eq!(
        decode_bigint_bits(
            BigInt64,
            &[0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
            true
        )
        .map(u64::cast_signed),
        Some(-2)
    );
    let zero = BigInt::zero();
    assert_eq!(bigint_bytes(BigUint64, &zero, false), [0; 8]);
    // 2^64 + 5 and -(2^64 + 5): the low limb is 5, and its two's complement.
    let high = BigInt::from_limbs(&[5, 1], false).unwrap();
    let high_negative = BigInt::from_limbs(&[5, 1], true).unwrap();
    assert_eq!(bigint_bytes(BigUint64, &high, true), 5u64.to_le_bytes());
    assert_eq!(
        bigint_bytes(BigUint64, &high_negative, true),
        5u64.wrapping_neg().to_le_bytes()
    );
    assert_eq!(
        bigint_bytes(BigInt64, &BigInt::from_i64(i64::MIN).unwrap(), false),
        [0x80, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        decode_bigint_bits(BigUint64, &[0, 0, 0, 0, 0, 0, 0, 0x80], true),
        Some(1 << 63)
    );

    // A kind used with the wrong family of functions answers None.
    let mut eight = [0u8; 8];
    assert_eq!(encode_bigint(Int32, &two_53, true, &mut eight), None);
    assert_eq!(encode_number(BigInt64, 1.0, true, &mut eight), None);
    assert_eq!(decode_number(BigUint64, &eight, true), None);
    assert_eq!(decode_bigint_bits(Float64, &eight, true), None);

    // A slice shorter than the element answers None, in every function and every order.
    for kind in ALL {
        let size = kind.size();
        let mut short = [0u8; 8];
        let short = short.get_mut(..size - 1).unwrap();
        for little in [true, false] {
            assert_eq!(encode_number(kind, 1.0, little, short), None, "{kind:?}");
            assert_eq!(
                encode_bigint(kind, &two_53, little, short),
                None,
                "{kind:?}"
            );
            assert_eq!(decode_number(kind, short, little), None, "{kind:?}");
            assert_eq!(decode_bigint_bits(kind, short, little), None, "{kind:?}");
        }
        assert_eq!(encode_number(kind, 1.0, true, &mut []), None, "{kind:?}");
    }
}

// ---- cases against oracles that share no code with the codecs ----

fn oracle_two_pow(k: i32) -> f64 {
    f64::from_bits(((1023 + k) as u64) << 52)
}

fn oracle_up(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}

fn oracle_down(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}

/// The value of the positive binary16 pattern `p` (0 to 0x7c00, where 0x7c00 stands for 2^16),
/// in units of 2^-24, from integers only.
fn oracle_units(p: u16) -> u64 {
    let exp = u64::from((p >> 10) & 0x1f);
    let frac = u64::from(p & 0x3ff);
    let m = frac + if exp > 0 { 1024 } else { 0 };
    m << (exp.max(1) - 1)
}

fn oracle_value(p: u16) -> f64 {
    oracle_units(p) as f64 * oracle_two_pow(-24)
}

/// The exact midpoint of the positive patterns `p` and `p + 1`.
fn oracle_mid(p: u16) -> f64 {
    (oracle_units(p) + oracle_units(p + 1)) as f64 * oracle_two_pow(-25)
}

struct OracleTable {
    values: Vec<f64>,
}

impl OracleTable {
    fn new() -> OracleTable {
        OracleTable {
            values: (0..0x7c00u16).map(oracle_value).collect(),
        }
    }

    /// The bits of the nearest binary16 by search over the table and exact comparison with the
    /// midpoint (ties to the even pattern).
    fn oracle(&self, x: f64) -> u16 {
        if x.is_nan() {
            return 0x7e00;
        }
        let sign = if x.is_sign_negative() { 0x8000 } else { 0 };
        let a = x.abs();
        if a >= oracle_value(0x7c00) {
            return sign | 0x7c00;
        }
        let count = self.values.partition_point(|v| *v <= a);
        let p = (count - 1) as u16;
        let mid = oracle_mid(p);
        let magnitude = if a > mid || (a == mid && !p.is_multiple_of(2)) {
            p + 1
        } else {
            p
        };
        sign | magnitude
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn f16_every_midpoint_and_its_neighbours() {
    for p in 0..0x7c00u16 {
        let value = oracle_value(p);
        let mid = oracle_mid(p);
        let even = if p % 2 == 0 { p } else { p + 1 };
        for (sign_bits, flag) in [(0u64, 0u16), (1 << 63, 0x8000u16)] {
            let neg = |x: f64| f64::from_bits(x.to_bits() | sign_bits);
            assert_eq!(f64_to_f16_bits(neg(value)), p | flag, "value of {p:#06x}");
            assert_eq!(f64_to_f16_bits(neg(mid)), even | flag, "mid above {p:#06x}");
            assert_eq!(
                f64_to_f16_bits(neg(oracle_up(mid))),
                (p + 1) | flag,
                "above mid {p:#06x}"
            );
            assert_eq!(
                f64_to_f16_bits(neg(oracle_down(mid))),
                p | flag,
                "below mid {p:#06x}"
            );
        }
    }
}

#[test]
fn f16_edges_and_nan_payloads() {
    let tiny = oracle_two_pow(-24);
    let cases: [(f64, u16); 22] = [
        (0.0, 0x0000),
        (-0.0, 0x8000),
        (tiny, 0x0001),
        (oracle_two_pow(-25), 0x0000),
        (oracle_up(oracle_two_pow(-25)), 0x0001),
        (oracle_down(oracle_two_pow(-25)), 0x0000),
        (oracle_two_pow(-26), 0x0000),
        (oracle_up(oracle_two_pow(-26)), 0x0000),
        (oracle_two_pow(-14), 0x0400),
        (oracle_down(oracle_two_pow(-14)), 0x0400),
        (oracle_two_pow(-14) - tiny, 0x03ff),
        (65504.0, 0x7bff),
        (65520.0, 0x7c00),
        (oracle_down(65520.0), 0x7bff),
        (oracle_up(65520.0), 0x7c00),
        (65536.0, 0x7c00),
        (f64::MAX, 0x7c00),
        (f64::MIN, 0xfc00),
        (f64::INFINITY, 0x7c00),
        (f64::NEG_INFINITY, 0xfc00),
        (f64::MIN_POSITIVE, 0x0000),
        (-f64::MIN_POSITIVE, 0x8000),
    ];
    for (x, expected) in cases {
        assert_eq!(f64_to_f16_bits(x), expected, "{x:e}");
    }
    // every binary64 subnormal sampled, both signs: a zero of its sign
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut fractions = vec![1u64, 2, 3, (1 << 52) - 1, (1 << 51), (1 << 51) - 1];
    for _ in 0..4000 {
        fractions.push(rng.next() & ((1 << 52) - 1));
    }
    for k in 0..52 {
        fractions.push(1 << k);
    }
    for f in fractions {
        if f == 0 {
            continue;
        }
        assert_eq!(f64_to_f16_bits(f64::from_bits(f)), 0x0000, "{f:#x}");
        assert_eq!(
            f64_to_f16_bits(f64::from_bits(f | 1 << 63)),
            0x8000,
            "{f:#x}"
        );
    }
    // NaN of every kind of payload, either sign: 0x7e00
    let mut payloads = vec![
        1u64,
        2,
        1 << 51,
        (1 << 51) | 1,
        (1 << 52) - 1,
        (1 << 50),
        0x3ff << 42,
    ];
    for k in 0..52 {
        payloads.push(1 << k);
    }
    for _ in 0..2000 {
        let q = rng.next() & ((1 << 52) - 1);
        if q != 0 {
            payloads.push(q);
        }
    }
    for q in payloads {
        for sign in [0u64, 1 << 63] {
            let nan = f64::from_bits(sign | (0x7ff << 52) | q);
            assert!(nan.is_nan());
            assert_eq!(f64_to_f16_bits(nan), 0x7e00, "{:#x}", nan.to_bits());
            assert!(f16round(nan).is_nan());
        }
    }
}

#[test]
fn f16_double_rounding_trap_and_random_against_oracle() {
    let table = OracleTable::new();
    // Between two binary16 neighbours: midpoint plus or minus less than half a binary32 unit
    // (2^28 binary64 units of the midpoint's binade is half a binary32 unit).
    let offsets = [1u64, 2, 7, 1 << 10, 1 << 20, (1 << 27) + 1, (1 << 28) - 1];
    let mut through_f32_differs = 0;
    for p in 0..0x7c00u16 {
        let mid = oracle_mid(p);
        for off in offsets {
            let above = f64::from_bits(mid.to_bits() + off);
            let below = f64::from_bits(mid.to_bits() - off);
            assert_eq!(f64_to_f16_bits(above), p + 1, "mid {p:#06x} + {off}");
            assert_eq!(f64_to_f16_bits(below), p, "mid {p:#06x} - {off}");
            assert_eq!(table.oracle(above), p + 1);
            assert_eq!(table.oracle(below), p);
            // the double-rounding victims: binary32 first would land on the midpoint
            if f64::from(above as f32) == mid || f64::from(below as f32) == mid {
                through_f32_differs += 1;
            }
        }
    }
    assert!(through_f32_differs > 10_000, "the generator makes traps");
    // random bits and random magnitudes near the binary16 range against the oracle
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for i in 0..300_000u32 {
        let r = rng.next();
        let x = if i % 3 == 0 {
            f64::from_bits(r)
        } else {
            // exponent between -30 and 17
            let e = (r % 48) as i32 - 30;
            let fraction = rng.next() & ((1 << 52) - 1);
            let sign = (r >> 63) << 63;
            f64::from_bits(sign | (((1023 + e) as u64) << 52) | fraction)
        };
        assert_eq!(f64_to_f16_bits(x), table.oracle(x), "{:#x}", x.to_bits());
    }
}

#[test]
fn f16_decode_every_pattern_from_integers() {
    for p in 0..=u16::MAX {
        let sign = p & 0x8000 != 0;
        let magnitude = p & 0x7fff;
        let got = f16_bits_to_f64(p);
        if magnitude > 0x7c00 {
            assert!(got.is_nan(), "{p:#06x}");
            continue;
        }
        let expected = if magnitude == 0x7c00 {
            f64::INFINITY
        } else {
            oracle_units(magnitude) as f64 * oracle_two_pow(-24)
        };
        let expected = if sign { -expected } else { expected };
        assert_eq!(got.to_bits(), expected.to_bits(), "{p:#06x}");
        assert_eq!(f16round(got).to_bits(), expected.to_bits(), "{p:#06x}");
    }
    assert!(f16_bits_to_f64(0x8000).is_sign_negative());
    assert!(f16_bits_to_f64(0x8000) == 0.0);
}

fn oracle_inputs() -> Vec<f64> {
    let mut v = vec![
        0.0,
        -0.0,
        0.9999999999999999,
        -0.9999999999999999,
        1.0,
        -1.0,
        1.5,
        -1.5,
        oracle_two_pow(52) + 1.0,
        oracle_two_pow(53),
        oracle_two_pow(63) + 2048.0,
        oracle_two_pow(64) + 4096.0,
        -(oracle_two_pow(64) + 4096.0),
        oracle_two_pow(115) * 1.5,
        -oracle_two_pow(115) * 1.5,
        f64::MAX,
        f64::MIN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001),
        f64::from_bits(0xfff8_dead_beef_0001),
    ];
    for k in -1074..=1023 {
        let p = if k < -1022 {
            f64::from_bits(1u64 << (k + 1074))
        } else {
            oracle_two_pow(k)
        };
        for x in [p, oracle_up(p), oracle_down(p)] {
            v.push(x);
            v.push(-x);
        }
    }
    let mut rng = Rng(0x0bad_cafe_f00d_1234);
    for _ in 0..20_000 {
        v.push(f64::from_bits(rng.next()));
        let e = (rng.next() % 130) as i32;
        let f = rng.next() & ((1 << 52) - 1);
        let sign = (rng.next() >> 63) << 63;
        v.push(f64::from_bits(sign | (((1023 + e) as u64) << 52) | f));
    }
    v
}

/// The low 64 bits of the truncation of `x` toward zero, from `i128`.
fn oracle_trunc_low64(x: f64) -> u64 {
    if !x.is_finite() {
        return 0;
    }
    if x.abs() >= oracle_two_pow(116) {
        // every such binary64 is a multiple of 2^64
        return 0;
    }
    (x as i128).rem_euclid(1i128 << 64) as u64
}

#[test]
fn integer_types_truncate_mod_2_64_against_i128() {
    use ElementType::*;
    for x in oracle_inputs() {
        let low = oracle_trunc_low64(x);
        let expect: [(ElementType, f64); 6] = [
            (Int8, f64::from(low as u8 as i8)),
            (Uint8, f64::from(low as u8)),
            (Int16, f64::from(low as u16 as i16)),
            (Uint16, f64::from(low as u16)),
            (Int32, f64::from(low as u32 as i32)),
            (Uint32, f64::from(low as u32)),
        ];
        for (kind, value) in expect {
            let got = to_element_number(kind, x);
            assert_eq!(got, value, "{kind:?} {:#x}", x.to_bits());
            assert_ne!(got.to_bits(), (-0.0f64).to_bits(), "{kind:?} gave -0");
            let mut want = low.to_le_bytes().to_vec();
            want.truncate(kind.size());
            assert_eq!(
                number_bytes(kind, x, true),
                want,
                "{kind:?} {:#x}",
                x.to_bits()
            );
            want.reverse();
            assert_eq!(
                number_bytes(kind, x, false),
                want,
                "{kind:?} {:#x}",
                x.to_bits()
            );
            assert_eq!(
                decode_number(kind, &number_bytes(kind, x, true), true),
                Some(value)
            );
            assert_eq!(
                decode_number(kind, &number_bytes(kind, x, false), false),
                Some(value)
            );
        }
    }
}

fn oracle_clamp(x: f64) -> u8 {
    if x.is_nan() || x <= 0.0 {
        return 0;
    }
    if x >= 255.0 {
        return 255;
    }
    let f = x as u32;
    let d = x - f64::from(f);
    let r = if d > 0.5 {
        f + 1
    } else if d < 0.5 {
        f
    } else if f % 2 == 1 {
        f + 1
    } else {
        f
    };
    r as u8
}

#[test]
fn uint8_clamped_ties_and_edges() {
    use ElementType::*;
    let mut xs = vec![
        -0.5,
        -0.0,
        0.0,
        254.5,
        254.50000000000003,
        255.0,
        1e300,
        -1e300,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        0.5,
        oracle_up(0.5),
        oracle_down(0.5),
        oracle_down(255.0),
        oracle_up(255.0),
        oracle_down(254.5),
    ];
    for k in 0..=254u32 {
        let t = f64::from(k) + 0.5;
        xs.push(t);
        xs.push(oracle_up(t));
        xs.push(oracle_down(t));
        let expected = if k % 2 == 0 { k } else { k + 1 };
        assert_eq!(
            to_element_number(Uint8Clamped, t),
            f64::from(expected),
            "{t}"
        );
        assert_eq!(
            to_element_number(Uint8Clamped, oracle_up(t)),
            f64::from(k + 1),
            "{t} up"
        );
        assert_eq!(
            to_element_number(Uint8Clamped, oracle_down(t)),
            f64::from(k),
            "{t} down"
        );
    }
    let mut rng = Rng(77);
    for _ in 0..50_000 {
        let e = (rng.next() % 14) as i32 - 6;
        let f = rng.next() & ((1 << 52) - 1);
        xs.push(f64::from_bits((((1023 + e) as u64) << 52) | f));
    }
    for x in xs {
        let expected = oracle_clamp(x);
        assert_eq!(
            to_element_number(Uint8Clamped, x),
            f64::from(expected),
            "{x:e}"
        );
        assert_eq!(number_bytes(Uint8Clamped, x, true), [expected], "{x:e}");
        assert_eq!(number_bytes(Uint8Clamped, x, false), [expected], "{x:e}");
        // a stored 255 reads back 255 (the clamped type reads as Uint8)
        assert_eq!(
            decode_number(Uint8Clamped, &[expected], true),
            Some(f64::from(expected))
        );
    }
}

#[test]
fn float32_and_float64_encoding() {
    use ElementType::*;
    let max32 = f64::from(f32::MAX);
    // the tie to infinity: 2^128 - 2^103
    let tie = oracle_two_pow(128) - oracle_two_pow(103);
    let cases: [(f64, u32); 14] = [
        (max32, 0x7f7f_ffff),
        (oracle_down(tie), 0x7f7f_ffff),
        (tie, 0x7f80_0000),
        (oracle_up(tie), 0x7f80_0000),
        (oracle_two_pow(128), 0x7f80_0000),
        (f64::MAX, 0x7f80_0000),
        (oracle_two_pow(-149), 0x0000_0001),
        (oracle_two_pow(-150), 0x0000_0000),
        (oracle_up(oracle_two_pow(-150)), 0x0000_0001),
        (3.0 * oracle_two_pow(-150), 0x0000_0002),
        (oracle_two_pow(-126), 0x0080_0000),
        (oracle_two_pow(-126) - oracle_two_pow(-150), 0x0080_0000),
        (oracle_two_pow(-126) - oracle_two_pow(-149), 0x007f_ffff),
        (5e-324, 0),
    ];
    for (x, bits) in cases {
        assert_eq!(number_bytes(Float32, x, true), bits.to_le_bytes(), "{x:e}");
        assert_eq!(number_bytes(Float32, x, false), bits.to_be_bytes(), "{x:e}");
        let neg = number_bytes(Float32, -x, true);
        assert_eq!(neg, (bits | 0x8000_0000).to_le_bytes(), "-{x:e}");
        assert_eq!(
            to_element_number(Float32, x).to_bits(),
            f64::from(f32::from_bits(bits)).to_bits()
        );
    }
    for payload in [1u64, 1 << 51, (1 << 51) | 7, (1 << 52) - 1, 0x1234_5678] {
        for sign in [0u64, 1 << 63] {
            let nan = f64::from_bits(sign | (0x7ff << 52) | payload);
            assert_eq!(
                number_bytes(Float32, nan, true),
                0x7fc0_0000u32.to_le_bytes()
            );
            assert_eq!(
                number_bytes(Float32, nan, false),
                0x7fc0_0000u32.to_be_bytes()
            );
            assert_eq!(
                number_bytes(Float64, nan, true),
                0x7ff8_0000_0000_0000u64.to_le_bytes()
            );
            assert_eq!(
                number_bytes(Float64, nan, false),
                0x7ff8_0000_0000_0000u64.to_be_bytes()
            );
            assert_eq!(number_bytes(Float16, nan, true), 0x7e00u16.to_le_bytes());
            assert_eq!(number_bytes(Float16, nan, false), 0x7e00u16.to_be_bytes());
        }
    }
    for x in oracle_inputs() {
        assert_eq!(
            number_bytes(Float64, x, true),
            if x.is_nan() {
                0x7ff8_0000_0000_0000u64.to_le_bytes()
            } else {
                x.to_bits().to_le_bytes()
            }
        );
    }
}

#[test]
fn float_nan_patterns_read_back_as_nan_with_their_bits() {
    use ElementType::*;
    let f32_patterns = [
        0x7f80_0001u32,
        0xffc0_0001,
        0x7fc1_2345,
        0xff80_0001,
        0x7fff_ffff,
    ];
    for bits in f32_patterns {
        let got = decode_number(Float32, &bits.to_le_bytes(), true).unwrap();
        assert!(got.is_nan(), "{bits:#x}");
        assert_eq!(got.is_sign_negative(), bits >> 31 != 0, "{bits:#x}");
        let be = decode_number(Float32, &bits.to_be_bytes(), false).unwrap();
        assert_eq!(got.to_bits(), be.to_bits());
    }
    for bits in [
        0xfff8_0000_0000_1234u64,
        0x7ff0_0000_0000_0001,
        0xffff_ffff_ffff_ffff,
    ] {
        let got = decode_number(Float64, &bits.to_le_bytes(), true).unwrap();
        assert_eq!(got.to_bits(), bits, "the bits pass through");
        let be = decode_number(Float64, &bits.to_be_bytes(), false).unwrap();
        assert_eq!(be.to_bits(), bits);
    }
    for bits in [0x7c01u16, 0xfc01, 0x7fff, 0xffff] {
        assert!(
            decode_number(Float16, &bits.to_le_bytes(), true)
                .unwrap()
                .is_nan()
        );
    }
}

#[test]
fn bigint_low_64_bits_against_i128_and_limbs() {
    use ElementType::*;
    let pow = |k: u32| 1i128 << k;
    let cases: [(i128, bool); 9] = [
        (-1, true),
        (-pow(63), true),
        (pow(63), false),
        (pow(64) - 1, false),
        (pow(64), false),
        (-pow(64), true),
        (pow(64) + 5, false),
        (-(pow(64) + 5), true),
        (0, false),
    ];
    for (v, _) in cases {
        let magnitude = v.unsigned_abs();
        let limbs = [magnitude as u64, (magnitude >> 64) as u64];
        let big = BigInt::from_limbs(&limbs, v < 0).unwrap();
        let low = v.rem_euclid(1i128 << 64) as u64;
        for kind in [BigInt64, BigUint64] {
            assert_eq!(bigint_bytes(kind, &big, true), low.to_le_bytes(), "{v}");
            assert_eq!(bigint_bytes(kind, &big, false), low.to_be_bytes(), "{v}");
            let back = decode_bigint_bits(kind, &low.to_le_bytes(), true);
            assert_eq!(back, Some(low));
            assert_eq!(
                decode_bigint_bits(kind, &low.to_be_bytes(), false),
                Some(low)
            );
        }
        assert_eq!(
            bigint_bytes(BigInt64, &big, true),
            bigint_bytes(BigUint64, &big, true)
        );
    }
    // 2^200 + 7: limbs [7, 0, 0, 1 << 8]; and its negative
    let big = BigInt::from_limbs(&[7, 0, 0, 1 << 8], false).unwrap();
    assert_eq!(big.limbs().len(), 4);
    assert_eq!(bigint_bytes(BigUint64, &big, true), 7u64.to_le_bytes());
    let neg = BigInt::from_limbs(&[7, 0, 0, 1 << 8], true).unwrap();
    assert_eq!(
        bigint_bytes(BigInt64, &neg, true),
        7u64.wrapping_neg().to_le_bytes()
    );
    // -2^200: low limb 0, negation is 0
    let neg_pow = BigInt::from_limbs(&[0, 0, 0, 1 << 8], true).unwrap();
    assert_eq!(bigint_bytes(BigInt64, &neg_pow, true), [0; 8]);
    // zero with an explicit negative flag is not negative
    let zero = BigInt::from_limbs(&[0, 0], true).unwrap();
    assert_eq!(bigint_bytes(BigInt64, &zero, true), [0; 8]);
}

#[test]
fn byte_order_lengths_and_no_panic() {
    let values = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        255.5,
        1.337,
        -123456.789,
        65504.0,
        1e300,
        f64::NAN,
        f64::INFINITY,
        f64::from_bits(1),
    ];
    for kind in ALL {
        let size = kind.size();
        for x in values {
            if kind.is_bigint() {
                continue;
            }
            let little = number_bytes(kind, x, true);
            let mut big = number_bytes(kind, x, false);
            big.reverse();
            assert_eq!(little, big, "{kind:?} {x}");
            // size + 3: the last 3 bytes stay
            let mut long = vec![0xaa; size + 3];
            assert_eq!(encode_number(kind, x, true, &mut long), Some(()));
            assert_eq!(long.get(size..), Some(&[0xaa, 0xaa, 0xaa][..]));
            assert_eq!(long.get(..size), Some(&little[..]));
            // size - 1 writes nothing
            let mut short = vec![0xaa; size - 1];
            assert_eq!(encode_number(kind, x, true, &mut short), None);
            assert!(short.iter().all(|b| *b == 0xaa));
            assert_eq!(encode_number(kind, x, false, &mut []), None);
            // decoding reads at the start only
            let mut with_tail = little.clone();
            with_tail.extend_from_slice(&[0xff, 0x00, 0x7f]);
            assert_eq!(
                decode_number(kind, &with_tail, true).map(f64::to_bits),
                decode_number(kind, &little, true).map(f64::to_bits)
            );
            assert_eq!(decode_number(kind, &[], true), None);
        }
        if kind.is_bigint() {
            for little in [true, false] {
                let mut long = vec![0xaa; 11];
                let big = BigInt::from_i64(-3).unwrap();
                assert_eq!(encode_bigint(kind, &big, little, &mut long), Some(()));
                assert_eq!(long.get(8..), Some(&[0xaa, 0xaa, 0xaa][..]));
                let mut short = vec![0xaa; 7];
                assert_eq!(encode_bigint(kind, &big, little, &mut short), None);
                assert!(short.iter().all(|b| *b == 0xaa));
                assert_eq!(encode_bigint(kind, &big, little, &mut []), None);
                assert_eq!(decode_bigint_bits(kind, &[], little), None);
            }
        }
    }
    // random f64 through every function: no panic
    let mut rng = Rng(0xfeed_beef_1234_5678);
    for _ in 0..20_000 {
        let x = f64::from_bits(rng.next());
        for kind in ALL {
            let mut out = [0u8; 8];
            let _ = to_element_number(kind, x);
            let _ = encode_number(kind, x, true, &mut out);
            let _ = encode_number(kind, x, false, &mut out);
            let _ = decode_number(kind, &x.to_bits().to_le_bytes(), true);
            let _ = decode_number(kind, &x.to_bits().to_le_bytes(), false);
        }
        let _ = f16round(x);
    }
}
