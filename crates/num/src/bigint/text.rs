//! A BigInt read from text: `StringToBigInt` (`#sec-stringtobigint`), the grammar
//! `StringIntegerLiteral` of 7.1.16.1 and its MV, and the value of a BigInt literal, the BigInt
//! rows of `NumericValue` (`#sec-numericvalue`: `DecimalBigIntegerLiteral` and
//! `NonDecimalIntegerLiteral` with `BigIntLiteralSuffix`).
//!
//! Both check the grammar, write the digits' values at the end of a buffer as long as the
//! whole text, zeros before them, and read the buffer with [`BigInt::from_radix_digits`]; each
//! counts one operation per unit of the text. The leading zeros stand for the white space, the
//! sign, the prefix and the separators, so the work is that of reading as many digits as the
//! text has units, in its radix, whatever the text holds: the cost of a text's length bounds
//! it. (The cost of reading digits is not monotone in their number: Karatsuba's method takes
//! a balanced or a sliced shape by the operands' lengths, and one more limb can cost fewer
//! operations. A reading of fewer digits than units could cost more than the length's cost
//! says.)

use super::{Alloc, BigInt, Cost, Counter, as_u64, from_radix_digits_cost, zeroed};
use crate::parse::is_str_white_space;

/// The radices of the text forms: binary, octal, decimal and hexadecimal.
const RADICES: [u32; 4] = [2, 8, 10, 16];

/// The value of a digit in `radix`, for an ASCII digit or letter of either case.
fn digit(unit: u32, radix: u32) -> Option<u8> {
    char::from_u32(unit)?
        .to_digit(radix)
        .and_then(|value| u8::try_from(value).ok())
}

/// The radix of a `NonDecimalIntegerLiteral` prefix (`0b`, `0o`, `0x`, either case) of the two
/// units `first` and `second`.
fn prefix_radix(first: u32, second: u32) -> Option<u32> {
    if first != u32::from(b'0') {
        return None;
    }
    match char::from_u32(second)? {
        'b' | 'B' => Some(2),
        'o' | 'O' => Some(8),
        'x' | 'X' => Some(16),
        _ => None,
    }
}

/// `StringToBigInt` of the code units of a String: the `StringIntegerLiteral` after the
/// `StrWhiteSpace` at either end is set aside. Empty (or white space only) is 0n; otherwise a
/// decimal integer with an optional sign, or `0b`, `0o` or `0x` (either case) and digits with
/// no sign; no separator, exponent, fraction, suffix or `Infinity`. `Ok(None)` for anything
/// else (the engine's `SyntaxError`, or `undefined` where the caller compares).
pub fn string_to_bigint(units: &[u16], counter: &mut Counter) -> Result<Option<BigInt>, Alloc> {
    let space = |unit: &u16| is_str_white_space(u32::from(*unit));
    let start = units
        .iter()
        .position(|unit| !space(unit))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|unit| !space(unit))
        .map_or(start, |last| last + 1);
    let body = units.get(start..end).unwrap_or_default();
    counter.count(units.len());
    if body.is_empty() {
        return Ok(Some(BigInt::zero()));
    }
    let unit = |i: usize| body.get(i).map_or(0, |&unit| u32::from(unit));
    let (radix, negative, digits) = if let Some(radix) = prefix_radix(unit(0), unit(1)) {
        (radix, false, body.get(2..).unwrap_or_default())
    } else if unit(0) == u32::from(b'+') || unit(0) == u32::from(b'-') {
        (
            10,
            unit(0) == u32::from(b'-'),
            body.get(1..).unwrap_or_default(),
        )
    } else {
        (10, false, body)
    };
    if digits.is_empty() {
        return Ok(None);
    }
    let mut values = zeroed::<u8>(as_u64(units.len()))?;
    let offset = units.len() - digits.len();
    for (slot, &unit) in values.iter_mut().skip(offset).zip(digits) {
        let Some(value) = digit(u32::from(unit), radix) else {
            return Ok(None);
        };
        *slot = value;
    }
    let value = BigInt::from_radix_digits(radix, &values, counter)?;
    Ok(Some(value.with_sign(negative)))
}

/// The value of a BigInt literal from the text the lexer keeps, separators included and the
/// suffix `n` left off: `0`, or a decimal integer that starts with a digit other than 0, or
/// `0b`, `0o` or `0x` (either case) and digits; a `NumericLiteralSeparator` `_` only between
/// two digits. `Ok(None)` for a text that is not such a literal.
pub fn literal_value(text: &[u8], counter: &mut Counter) -> Result<Option<BigInt>, Alloc> {
    let byte = |i: usize| text.get(i).map_or(0, |&b| u32::from(b));
    let (radix, body) = match prefix_radix(byte(0), byte(1)) {
        Some(radix) => (radix, text.get(2..).unwrap_or_default()),
        None => (10, text),
    };
    // `DecimalBigIntegerLiteral`: 0 alone, or a first digit that is not 0.
    if radix == 10 && body.len() > 1 && body.first() == Some(&b'0') {
        return Ok(None);
    }
    counter.count(text.len());
    // The digits from the last, written from the end of the buffer; a separator stands only
    // after a digit, read from either end.
    let mut values = zeroed::<u8>(as_u64(text.len()))?;
    let mut place = values.len();
    let mut after_digit = false;
    for &b in body.iter().rev() {
        if b == b'_' {
            if !after_digit {
                return Ok(None);
            }
            after_digit = false;
            continue;
        }
        let Some(value) = digit(u32::from(b), radix) else {
            return Ok(None);
        };
        place = place.saturating_sub(1);
        if let Some(slot) = values.get_mut(place) {
            *slot = value;
        }
        after_digit = true;
    }
    if !after_digit {
        return Ok(None);
    }
    BigInt::from_radix_digits(radix, &values, counter).map(Some)
}

/// The cost of reading a text of `len` units: one operation per unit, and the most
/// `from_radix_digits` of `len` digits costs in a radix of the text forms.
fn read_cost(len: u64) -> Cost {
    let most = RADICES
        .iter()
        .map(|&radix| from_radix_digits_cost(len, radix))
        .fold(Cost::default(), |most, cost| Cost {
            limb_ops: most.limb_ops.max(cost.limb_ops),
            scratch_limbs: most.scratch_limbs.max(cost.scratch_limbs),
            result_limbs: most.result_limbs.max(cost.result_limbs),
        });
    Cost {
        limb_ops: most.limb_ops.saturating_add(len),
        scratch_limbs: most.scratch_limbs.saturating_add(len.div_ceil(8)),
        result_limbs: most.result_limbs,
    }
}

/// The cost of `string_to_bigint` of a String of `len` code units.
pub fn string_to_bigint_cost(len: u64) -> Cost {
    read_cost(len)
}

/// The cost of `literal_value` of a literal of `len` bytes.
pub fn literal_value_cost(len: u64) -> Cost {
    read_cost(len)
}
