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
