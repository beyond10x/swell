//! The binary16 format (IEEE 754-2019 `binary16`): `Float16Array`, `DataView.prototype.
//! getFloat16` and `setFloat16`, and `Math.f16round`. The work is on the bits of the `f64`; no
//! float method that calls a C library is used (`task libm-check`).

/// The mask of the 52 fraction bits of a binary64.
const F64_FRACTION: u64 = (1 << 52) - 1;

/// The canonical quiet NaN of binary16.
const F16_NAN: u16 = 0x7e00;

/// The infinity of binary16, without its sign.
const F16_INFINITY: u16 = 0x7c00;

/// `2^-24`, the value of the smallest binary16 subnormal.
const TWO_POW_MINUS_24: f64 = f64::from_bits((1023 - 24) << 52);

/// The binary16 bits of a binary64, rounded once with roundTiesToEven (`#sec-math.f16round`,
/// step 4; `#sec-numerictorawbytes`, the Float16 case): not through binary32, which would
/// round twice. A value at or above 65520 gives the infinity of its sign, subnormals are kept,
/// and any NaN gives the canonical quiet NaN `0x7e00`.
pub fn f64_to_f16_bits(x: f64) -> u16 {
    let bits = x.to_bits();
    let sign = u16::from(bits >> 63 != 0) << 15;
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & F64_FRACTION;
    if biased == 0x7ff {
        return if fraction != 0 {
            F16_NAN
        } else {
            sign | F16_INFINITY
        };
    }
    // A zero and every subnormal binary64 lie below 2^-25, the tie to the smallest subnormal.
    if biased == 0 {
        return sign;
    }
    let exponent = biased - 1023;
    if exponent > 15 {
        return sign | F16_INFINITY;
    }
    let significand = (1u64 << 52) | fraction;
    // Normal binary16 keeps 10 fraction bits (the dropped 42 bits decide the rounding); below
    // 2^-14 the unit is 2^-24 and more bits drop.
    let shift = if exponent >= -14 {
        42
    } else {
        (28 - exponent) as u32
    };
    // The significand has 53 bits: dropping 54 or more leaves less than half the unit.
    if shift >= 54 {
        return sign;
    }
    let kept = significand >> shift;
    let dropped = significand & ((1u64 << shift) - 1);
    let half = 1u64 << (shift - 1);
    let up = dropped > half || (dropped == half && kept & 1 == 1);
    let kept = kept + u64::from(up);
    // Normal: `kept` has the implicit bit (1 << 10), which adds one to the exponent field, so
    // the field starts one lower; a carry out of the fraction raises the exponent, and out of
    // the largest one reaches 0x7c00, the infinity. Subnormal: `kept` is the fraction, and a
    // carry to 1 << 10 is the smallest normal.
    let magnitude = if exponent >= -14 {
        (((exponent + 14) as u64) << 10) + kept
    } else {
        kept
    };
    sign | magnitude as u16
}

/// The binary64 value of binary16 bits, exact (`#sec-rawbytestonumeric`, the Float16 case). Every
/// NaN pattern gives a NaN.
pub fn f16_bits_to_f64(bits: u16) -> f64 {
    let sign = u64::from(bits >> 15) << 63;
    let exponent = (bits >> 10) & 0x1f;
    let fraction = bits & 0x3ff;
    let magnitude = match exponent {
        0x1f if fraction != 0 => return f64::NAN,
        0x1f => f64::INFINITY,
        0 => f64::from(fraction) * TWO_POW_MINUS_24,
        _ => {
            f64::from_bits(((u64::from(exponent) + 1023 - 15) << 52) | (u64::from(fraction) << 42))
        }
    };
    f64::from_bits(magnitude.to_bits() | sign)
}

/// `Math.f16round ( x )`'s computation on a Number (`#sec-math.f16round`, steps 2 to 4): to
/// binary16 with roundTiesToEven and back; NaN, the zeros and the infinities stay.
pub fn f16round(x: f64) -> f64 {
    f16_bits_to_f64(f64_to_f16_bits(x))
}
