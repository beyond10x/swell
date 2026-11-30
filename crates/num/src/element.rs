//! The element types of the typed arrays and `DataView`, and the pure part of reading and
//! writing them: the integer conversions of `#sec-toint8` to `#sec-tobiguint64`, and the byte
//! encoding of `#sec-numerictorawbytes` and `#sec-rawbytestonumeric` in either byte order.
//!
//! Every function is a pure function of its arguments: it charges no step, allocates nothing
//! and makes no BigInt (the caller makes one from the bits [`decode_bigint_bits`] answers, with
//! a charge). A byte slice shorter than the element's size answers `None`, never a panic; a
//! longer one is read and written at its start. Float methods of `core` that call a C library
//! are not used: the integer work is on the bits of the `f64`.

use crate::bigint::BigInt;
use crate::float16::{f16_bits_to_f64, f64_to_f16_bits};

/// The canonical quiet NaN of binary32 and of binary64 (`#sec-numerictorawbytes`).
const F32_NAN: u32 = 0x7fc0_0000;
const F64_NAN: u64 = 0x7ff8_0000_0000_0000;

/// The twelve element types, in the order of `#table-the-typedarray-constructors`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementType {
    Int8,
    Uint8,
    Uint8Clamped,
    Int16,
    Uint16,
    Int32,
    Uint32,
    BigInt64,
    BigUint64,
    Float16,
    Float32,
    Float64,
}

impl ElementType {
    /// The element size in bytes (`#table-the-typedarray-constructors`, "Element Size").
    pub fn size(self) -> usize {
        match self {
            ElementType::Int8 | ElementType::Uint8 | ElementType::Uint8Clamped => 1,
            ElementType::Int16 | ElementType::Uint16 | ElementType::Float16 => 2,
            ElementType::Int32 | ElementType::Uint32 | ElementType::Float32 => 4,
            ElementType::BigInt64 | ElementType::BigUint64 | ElementType::Float64 => 8,
        }
    }

    /// The constructor's name (`#table-the-typedarray-constructors`, "Constructor Name").
    pub fn name(self) -> &'static str {
        match self {
            ElementType::Int8 => "Int8Array",
            ElementType::Uint8 => "Uint8Array",
            ElementType::Uint8Clamped => "Uint8ClampedArray",
            ElementType::Int16 => "Int16Array",
            ElementType::Uint16 => "Uint16Array",
            ElementType::Int32 => "Int32Array",
            ElementType::Uint32 => "Uint32Array",
            ElementType::BigInt64 => "BigInt64Array",
            ElementType::BigUint64 => "BigUint64Array",
            ElementType::Float16 => "Float16Array",
            ElementType::Float32 => "Float32Array",
            ElementType::Float64 => "Float64Array",
        }
    }

    /// Whether the content type is BigInt (`#table-the-typedarray-constructors`, "Content
    /// Type").
    pub fn is_bigint(self) -> bool {
        matches!(self, ElementType::BigInt64 | ElementType::BigUint64)
    }
}

/// The truncation of a Number toward zero, modulo 2^64, as the bits of the two's complement:
/// the common step of ToInt8 to ToUint32 (`#sec-toint8` and the others: "Let int be
/// truncate(ℝ(number))", "Let int8bit be int modulo 2^8"). NaN and the infinities give 0.
/// Integer arithmetic on the exponent and the fraction bits.
fn truncate_mod_2_64(x: f64) -> u64 {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    if biased == 0x7ff {
        return 0;
    }
    let exponent = biased - 1023;
    // Below 1 in magnitude the truncation is 0 (a subnormal included); from 2^116 up every
    // bit of the integer lies above bit 63.
    if !(0..116).contains(&exponent) {
        return 0;
    }
    let significand = (1u64 << 52) | (bits & ((1 << 52) - 1));
    let magnitude = if exponent >= 52 {
        significand << (exponent - 52)
    } else {
        significand >> (52 - exponent)
    };
    if bits >> 63 != 0 {
        magnitude.wrapping_neg()
    } else {
        magnitude
    }
}

/// ToUint8Clamp (`#sec-touint8clamp`): NaN to 0, clamp to 0 to 255, then the integer nearest
/// the value with ties to the even one. Integer arithmetic: the kept part and the dropped bits
/// of the significand, the tie decided by the lowest kept bit.
fn to_uint8_clamp(x: f64) -> u8 {
    if x.is_nan() || x <= 0.0 {
        return 0;
    }
    if x >= 255.0 {
        return 255;
    }
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    // Below 0.5 the value rounds to 0; a subnormal is far below.
    if exponent < -1 {
        return 0;
    }
    // Here -1 <= exponent <= 7: the fraction part has 52 - exponent bits, 45 to 53 of them.
    let significand = (1u64 << 52) | (bits & ((1 << 52) - 1));
    let shift = (52 - exponent) as u32;
    let kept = significand >> shift;
    let dropped = significand & ((1u64 << shift) - 1);
    let half = 1u64 << (shift - 1);
    let up = dropped > half || (dropped == half && kept & 1 == 1);
    (kept + u64::from(up)) as u8
}

/// The 64 bits of a Number converted to a type that is not a BigInt type, as the low bits of
/// the answer; the caller keeps the low `size()` bytes.
fn number_bits(kind: ElementType, x: f64) -> Option<u64> {
    Some(match kind {
        ElementType::Int8
        | ElementType::Uint8
        | ElementType::Int16
        | ElementType::Uint16
        | ElementType::Int32
        | ElementType::Uint32 => truncate_mod_2_64(x),
        ElementType::Uint8Clamped => u64::from(to_uint8_clamp(x)),
        ElementType::Float16 => u64::from(f64_to_f16_bits(x)),
        ElementType::Float32 => {
            if x.is_nan() {
                u64::from(F32_NAN)
            } else {
                u64::from((x as f32).to_bits())
            }
        }
        ElementType::Float64 => {
            if x.is_nan() {
                F64_NAN
            } else {
                x.to_bits()
            }
        }
        ElementType::BigInt64 | ElementType::BigUint64 => return None,
    })
}

/// The value a Number takes when it is stored in an element of `kind` and read back
/// (`#sec-toint8`, `#sec-touint8`, `#sec-touint8clamp`, `#sec-toint16`, `#sec-touint16`,
/// `#sec-toint32`, `#sec-touint32`; `Math.fround` for Float32 and `Math.f16round` for Float16;
/// Float64 keeps the Number): modulo 2^n for the integers, so an integer-valued Number, NaN
/// and the infinities to 0; round half to even and clamp for `Uint8Clamped`. No conversion of
/// a Number is defined for the BigInt types (they take a BigInt): the Number is returned
/// unchanged for them.
pub fn to_element_number(kind: ElementType, x: f64) -> f64 {
    let wrapped = truncate_mod_2_64(x);
    match kind {
        ElementType::Int8 => f64::from((wrapped as u8).cast_signed()),
        ElementType::Uint8 => f64::from(wrapped as u8),
        ElementType::Uint8Clamped => f64::from(to_uint8_clamp(x)),
        ElementType::Int16 => f64::from((wrapped as u16).cast_signed()),
        ElementType::Uint16 => f64::from(wrapped as u16),
        ElementType::Int32 => f64::from((wrapped as u32).cast_signed()),
        ElementType::Uint32 => f64::from(wrapped as u32),
        ElementType::Float16 => f16_bits_to_f64(f64_to_f16_bits(x)),
        ElementType::Float32 => f64::from(x as f32),
        ElementType::Float64 | ElementType::BigInt64 | ElementType::BigUint64 => x,
    }
}

/// Writes the low `size` bytes of `raw` at the start of `out`, in the byte order asked.
fn write_raw(raw: u64, size: usize, little_endian: bool, out: &mut [u8]) -> Option<()> {
    let target = out.get_mut(..size)?;
    let little = raw.to_le_bytes();
    target.copy_from_slice(little.get(..size)?);
    if !little_endian {
        target.reverse();
    }
    Some(())
}

/// Reads `size` bytes from the start of `bytes` in the byte order given, as the low bits of a
/// `u64`.
fn read_raw(size: usize, bytes: &[u8], little_endian: bool) -> Option<u64> {
    let source = bytes.get(..size)?;
    let mut buffer = [0u8; 8];
    let target = buffer.get_mut(..size)?;
    target.copy_from_slice(source);
    if !little_endian {
        target.reverse();
    }
    Some(u64::from_le_bytes(buffer))
}

/// NumericToRawBytes for a Number type (`#sec-numerictorawbytes`): converts `x` as the type
/// does and writes `size()` bytes at the start of `out`. `None` for a BigInt type (use
/// [`encode_bigint`]) or an `out` shorter than `size()`. A NaN is written as the canonical
/// quiet NaN of its width.
pub fn encode_number(kind: ElementType, x: f64, little_endian: bool, out: &mut [u8]) -> Option<()> {
    write_raw(number_bits(kind, x)?, kind.size(), little_endian, out)
}

/// NumericToRawBytes for a BigInt type (`#sec-numerictorawbytes`, ToBigInt64 and ToBigUint64:
/// the value modulo 2^64): the low 64 bits of the two's complement of the value, read from the
/// limbs of the magnitude (the first limb, negated with `wrapping_neg` when the value is
/// negative), with no allocation and no `Counter`. `None` for a Number type or an `out`
/// shorter than 8 bytes.
pub fn encode_bigint(
    kind: ElementType,
    value: &BigInt,
    little_endian: bool,
    out: &mut [u8],
) -> Option<()> {
    if !kind.is_bigint() {
        return None;
    }
    let low = value.limbs().first().copied().unwrap_or(0);
    let raw = if value.is_negative() {
        low.wrapping_neg()
    } else {
        low
    };
    write_raw(raw, kind.size(), little_endian, out)
}

/// RawBytesToNumeric for a Number type (`#sec-rawbytestonumeric`): the Number of the first
/// `size()` bytes of `bytes`. `None` for a BigInt type (use [`decode_bigint_bits`]) or a slice
/// shorter than `size()`. Every NaN pattern gives a NaN.
pub fn decode_number(kind: ElementType, bytes: &[u8], little_endian: bool) -> Option<f64> {
    let raw = read_raw(kind.size(), bytes, little_endian)?;
    Some(match kind {
        ElementType::Int8 => f64::from((raw as u8).cast_signed()),
        ElementType::Uint8 | ElementType::Uint8Clamped => f64::from(raw as u8),
        ElementType::Int16 => f64::from((raw as u16).cast_signed()),
        ElementType::Uint16 => f64::from(raw as u16),
        ElementType::Int32 => f64::from((raw as u32).cast_signed()),
        ElementType::Uint32 => f64::from(raw as u32),
        ElementType::Float16 => f16_bits_to_f64(raw as u16),
        ElementType::Float32 => f64::from(f32::from_bits(raw as u32)),
        ElementType::Float64 => f64::from_bits(raw),
        ElementType::BigInt64 | ElementType::BigUint64 => return None,
    })
}

/// RawBytesToNumeric for a BigInt type (`#sec-rawbytestonumeric`): the raw 64 bits of the
/// first 8 bytes of `bytes`. The caller reads them as a `u64` for `BigUint64` and as an `i64`
/// for `BigInt64`, and makes the BigInt (the library makes none). `None` for a Number type or
/// a slice shorter than 8 bytes.
pub fn decode_bigint_bits(kind: ElementType, bytes: &[u8], little_endian: bool) -> Option<u64> {
    if !kind.is_bigint() {
        return None;
    }
    read_raw(kind.size(), bytes, little_endian)
}
