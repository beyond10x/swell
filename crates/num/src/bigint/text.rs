//! A BigInt read from text: `StringToBigInt` (`#sec-stringtobigint`), the grammar
//! `StringIntegerLiteral` of 7.1.16.1 and its MV, and the value of a BigInt literal, the BigInt
//! rows of `NumericValue` (`#sec-numericvalue`: `DecimalBigIntegerLiteral` and
//! `NonDecimalIntegerLiteral` with `BigIntLiteralSuffix`).
//!
//! Each is read in two calls, so that the engine charges each by what it reads:
//!
//! - a scan ([`scan_string`], [`scan_literal`]) checks the grammar, sets aside the white space,
//!   the sign, the prefix, the separators and the leading zeros, and answers where the
//!   significant digits stand and how many there are ([`Scanned`]). It allocates nothing and
//!   counts no limb operation; the engine charges it one step per unit of the text;
//! - the value ([`scanned_value`]) reads those digits from the same text, in their order, as
//!   [`BigInt::from_radix_digits`] reads a run of digits, with no buffer of digits: it costs
//!   `from_radix_digits_cost(scanned.digits, scanned.radix)`, exactly the work of the
//!   significant digits.
//!
//! [`string_to_bigint`] and [`literal_value`] are the two calls in one, for callers that do
//! not charge.

use super::radix::read_digits;
use super::{Alloc, BigInt, Counter, as_u64};
use crate::parse::is_str_white_space;

/// What a scan found: the radix, the sign, and the significant digits, from `start` up to
/// `end` in the text (separators among them in a literal), `digits` of them; none for a value
/// of 0. A value of the text is read from it by [`scanned_value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scanned {
    pub radix: u32,
    pub negative: bool,
    pub digits: u64,
    pub start: usize,
    pub end: usize,
}

/// The value of a digit in `radix`, for an ASCII digit or letter of either case; none for a
/// radix outside 2 to 36.
fn digit(unit: u32, radix: u32) -> Option<u8> {
    if !(2..=36).contains(&radix) {
        return None;
    }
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

const SEPARATOR: u32 = b'_' as u32;
const ZERO: u32 = b'0' as u32;

/// The scan of `StringToBigInt` of the code units of a String: the `StringIntegerLiteral`
/// after the `StrWhiteSpace` at either end is set aside. Empty (or white space only) is 0n;
/// otherwise a decimal integer with an optional sign, or `0b`, `0o` or `0x` (either case) and
/// digits with no sign; no separator, exponent, fraction, suffix or `Infinity`. `None` for
/// anything else (the engine's `SyntaxError`, or `undefined` where the caller compares).
pub fn scan_string(units: &[u16]) -> Option<Scanned> {
    let space = |unit: &u16| is_str_white_space(u32::from(*unit));
    let begin = units
        .iter()
        .position(|unit| !space(unit))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|unit| !space(unit))
        .map_or(begin, |last| last.saturating_add(1));
    let unit = |i: usize| units.get(i).map_or(0, |&unit| u32::from(unit));
    let first = unit(begin);
    let (radix, negative, body) = if begin == end {
        return Some(Scanned {
            radix: 10,
            negative: false,
            digits: 0,
            start: end,
            end,
        });
    } else if let Some(radix) = prefix_radix(first, unit(begin.saturating_add(1)))
        .filter(|_| end.saturating_sub(begin) >= 2)
    {
        (radix, false, begin.saturating_add(2))
    } else if first == u32::from(b'+') || first == u32::from(b'-') {
        (10, first == u32::from(b'-'), begin.saturating_add(1))
    } else {
        (10, false, begin)
    };
    let digits = units.get(body..end)?;
    if digits.is_empty()
        || !digits
            .iter()
            .all(|&unit| digit(u32::from(unit), radix).is_some())
    {
        return None;
    }
    let zeros = digits
        .iter()
        .position(|&unit| u32::from(unit) != ZERO)
        .unwrap_or(digits.len());
    let start = body.saturating_add(zeros);
    Some(Scanned {
        radix,
        negative,
        digits: super::as_u64(end.saturating_sub(start)),
        start,
        end,
    })
}

/// The scan of a BigInt literal from the text the lexer keeps, separators included and the
/// suffix `n` left off: `0`, or a decimal integer that starts with a digit other than 0, or
/// `0b`, `0o` or `0x` (either case) and digits; a `NumericLiteralSeparator` `_` only between
/// two digits. `None` for a text that is not such a literal.
pub fn scan_literal(text: &[u8]) -> Option<Scanned> {
    let byte = |i: usize| text.get(i).map_or(0, |&b| u32::from(b));
    let (radix, body) = match prefix_radix(byte(0), byte(1)) {
        Some(radix) => (radix, 2),
        None => (10, 0),
    };
    let digits = text.get(body..)?;
    // `DecimalBigIntegerLiteral`: 0 alone, or a first digit that is not 0.
    if radix == 10 && digits.len() > 1 && digits.first() == Some(&b'0') {
        return None;
    }
    // A separator stands only after a digit and before one; the leading zeros (and the
    // separators among them) are not significant.
    let mut after_digit = false;
    let mut count = 0u64;
    let mut start = text.len();
    for (i, &b) in digits.iter().enumerate() {
        if u32::from(b) == SEPARATOR {
            if !after_digit {
                return None;
            }
            after_digit = false;
            continue;
        }
        digit(u32::from(b), radix)?;
        if start == text.len() && u32::from(b) != ZERO {
            start = body.saturating_add(i);
        }
        if start != text.len() {
            count = count.saturating_add(1);
        }
        after_digit = true;
    }
    if !after_digit {
        return None;
    }
    Some(Scanned {
        radix,
        negative: false,
        digits: count,
        start,
        end: text.len(),
    })
}

/// The value of what `scan_string` or `scan_literal` found in the same text: its significant
/// digits read in their order, a separator skipped, with the sign of the scan. Its cost is
/// `from_radix_digits_cost(scanned.digits, scanned.radix)`.
///
/// A scan that does not fit the text (made from another text or written by hand) answers
/// without a panic and within that cost: a unit of the span that is no digit of the radix, and
/// a digit past the span's end or outside the text, is read as 0; a radix outside 2 to 36 gives
/// 0n, with no reservation and no limb operation; a count of digits no text can hold (more
/// than `isize::MAX`) is [`Alloc`], refused before anything is reserved; a count a text can
/// hold but no reservation can meet is [`Alloc`] from the reservation.
pub fn scanned_value<U: Copy + Into<u32>>(
    scanned: Scanned,
    text: &[U],
    counter: &mut Counter,
) -> Result<BigInt, Alloc> {
    let radix = scanned.radix;
    // A slice holds at most `isize::MAX` bytes, so no text has more digits than that.
    if scanned.digits > as_u64(isize::MAX.unsigned_abs()) {
        return Err(Alloc);
    }
    let n = usize::try_from(scanned.digits).map_err(|_| Alloc)?;
    if !(2..=36).contains(&radix) {
        return Ok(BigInt::zero());
    }
    let mut digits = text
        .get(scanned.start..scanned.end)
        .unwrap_or_default()
        .iter()
        .map(|&unit| unit.into())
        .filter(|&unit| unit != SEPARATOR)
        .map(|unit| digit(unit, radix).unwrap_or(0));
    let value = read_digits(radix, n, &mut digits, counter)?;
    Ok(value.with_sign(scanned.negative))
}

/// `StringToBigInt` of the code units of a String ([`scan_string`], then [`scanned_value`]):
/// `Ok(None)` where the scan answers `None`.
pub fn string_to_bigint(units: &[u16], counter: &mut Counter) -> Result<Option<BigInt>, Alloc> {
    match scan_string(units) {
        Some(scanned) => scanned_value(scanned, units, counter).map(Some),
        None => Ok(None),
    }
}

/// The value of a BigInt literal ([`scan_literal`], then [`scanned_value`]): `Ok(None)` where
/// the scan answers `None`.
pub fn literal_value(text: &[u8], counter: &mut Counter) -> Result<Option<BigInt>, Alloc> {
    match scan_literal(text) {
        Some(scanned) => scanned_value(scanned, text, counter).map(Some),
        None => Ok(None),
    }
}
