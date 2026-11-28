//! A BigInt and the Numbers: 𝔽(ℝ(x)) (`#sec-ecmascript-language-types-number-type`, rounded to
//! nearest, ties to even, as `Number(bigint)` and `#sec-numeric-types-bigint-tostring`'s
//! callers need), `NumberToBigInt` (`#sec-numbertobigint`) and the exact comparison of a
//! BigInt with a Number (`#sec-islessthan` from step 4's ℝ(nx) < ℝ(ny), and
//! `#sec-islooselyequal`, ℝ(x) = ℝ(y)). None of them rounds the BigInt: each reads the bits of
//! the Number and the limbs, and counts the limbs it reads or writes.

use core::cmp::Ordering;

use super::{Alloc, BigInt, Cost, Counter, bit_len_of, held};

const FRACTION: u64 = (1 << 52) - 1;

/// The limbs of x that `bits_from(x, shift)` and `any_below(x, shift)` read together: those
/// from 0 to shift/64 + 1.
fn limbs_read(x: &[u64], shift: u64) -> usize {
    usize::try_from(shift / 64)
        .unwrap_or(usize::MAX)
        .saturating_add(2)
        .min(x.len())
}

/// The 64 bits of x from bit `shift` up: floor(x / 2^shift) modulo 2^64.
fn bits_from(x: &[u64], shift: u64) -> u64 {
    let word = usize::try_from(shift / 64).unwrap_or(usize::MAX);
    let bit = (shift % 64) as u32;
    let low = x.get(word).copied().unwrap_or(0);
    let high = word
        .checked_add(1)
        .and_then(|next| x.get(next))
        .copied()
        .unwrap_or(0);
    if bit == 0 {
        low
    } else {
        (low >> bit) | (high << (64 - bit))
    }
}

/// Whether a bit of x below bit `shift` is set.
fn any_below(x: &[u64], shift: u64) -> bool {
    let word = usize::try_from(shift / 64).unwrap_or(usize::MAX);
    let bit = (shift % 64) as u32;
    let whole = x.iter().take(word).any(|&limb| limb != 0);
    let part = bit != 0
        && x.get(word)
            .is_some_and(|&limb| limb & ((1u64 << bit) - 1) != 0);
    whole || part
}

/// The parts of a finite Number other than ±0 and a subnormal: the integer significand of 53
/// bits and the exponent e with |value| = significand × 2^e.
fn parts(bits: u64) -> Option<(u64, i64)> {
    let exponent = ((bits >> 52) & 0x7FF) as i64;
    if exponent == 0 || exponent == 0x7FF {
        return None;
    }
    Some(((bits & FRACTION) | (1 << 52), exponent - 1075))
}

impl BigInt {
    /// 𝔽(ℝ(self)): the Number nearest to the value, ties to even, from its top 64 bits and
    /// whether a bit below them is set; ±∞ from ±(2^1024 − 2^970) on. 0n is +0.
    pub fn to_f64(&self, counter: &mut Counter) -> f64 {
        let x = self.limbs();
        let bits = bit_len_of(x);
        if bits == 0 {
            return 0.0;
        }
        let (top, sticky) = if bits <= 64 {
            counter.count(1);
            (x.first().copied().unwrap_or(0) << (64 - bits), false)
        } else {
            counter.count(limbs_read(x, bits - 64));
            (bits_from(x, bits - 64), any_below(x, bits - 64))
        };
        // The top bit of `top` is set; 53 bits stay, 11 decide the rounding.
        let mut significand = top >> 11;
        let rest = top & 0x7FF;
        let half = 0x400;
        if rest > half || (rest == half && (sticky || significand & 1 == 1)) {
            significand += 1;
        }
        let mut exponent = bits - 1;
        if significand == 1 << 53 {
            significand >>= 1;
            exponent += 1;
        }
        let sign = u64::from(self.is_negative()) << 63;
        if exponent > 1023 {
            return f64::from_bits(sign | 0x7FF0_0000_0000_0000);
        }
        f64::from_bits(sign | ((exponent + 1023) << 52) | (significand & FRACTION))
    }

    /// `NumberToBigInt` (`#sec-numbertobigint`): the BigInt of an integral Number, exactly;
    /// `Ok(None)` for NaN, ±∞ and a Number that is not integral (the engine's `RangeError`).
    /// −0 is 0n. It counts the limbs it writes.
    pub fn from_f64(value: f64, counter: &mut Counter) -> Result<Option<BigInt>, Alloc> {
        let bits = value.to_bits();
        let negative = bits >> 63 == 1;
        let exponent = (bits >> 52) & 0x7FF;
        if exponent == 0x7FF {
            return Ok(None);
        }
        let Some((significand, e)) = parts(bits) else {
            // ±0, or a subnormal, which is not integral.
            return Ok((bits & FRACTION == 0).then(BigInt::zero));
        };
        if e < 0 {
            let shift = e.unsigned_abs();
            if shift >= 53 || significand & ((1 << shift) - 1) != 0 {
                return Ok(None);
            }
            let value = BigInt::from_limbs(&[significand >> shift], negative)?;
            counter.hold(1);
            counter.count(1);
            counter.free(1);
            return Ok(Some(value));
        }
        let e = e.unsigned_abs();
        let word = usize::try_from(e / 64).unwrap_or(usize::MAX);
        let bit = (e % 64) as u32;
        let mut buffer = held(word.saturating_add(2), counter)?;
        counter.count(buffer.len());
        if let Some(slot) = buffer.get_mut(word) {
            *slot = significand << bit;
        }
        if bit != 0
            && let Some(slot) = buffer.get_mut(word + 1)
        {
            *slot = significand >> (64 - bit);
        }
        counter.free(buffer.len());
        Ok(Some(BigInt::from_vec(buffer, negative)))
    }

    /// The order of the value and a Number, exactly: `None` for NaN; ±∞ above and below every
    /// BigInt; otherwise ℝ(self) against ℝ(value), with no rounding of either (IsLessThan,
    /// `#sec-islessthan`, the steps after its BigInt and Number assertion; IsLooselyEqual,
    /// `#sec-islooselyequal`, the step of a BigInt and a finite Number). It counts the limbs it
    /// reads: none when the signs decide, one when the bit lengths do, and at most 16 (a value
    /// below 2^1024) when the bits are compared.
    pub fn cmp_f64(&self, value: f64, counter: &mut Counter) -> Option<Ordering> {
        if value.is_nan() {
            return None;
        }
        if value == f64::INFINITY {
            return Some(Ordering::Less);
        }
        if value == f64::NEG_INFINITY {
            return Some(Ordering::Greater);
        }
        let sign = |zero: bool, negative: bool| -> i8 {
            if zero {
                0
            } else if negative {
                -1
            } else {
                1
            }
        };
        let bits = value.to_bits();
        let ours = sign(self.is_zero(), self.is_negative());
        let theirs = sign(bits << 1 == 0, bits >> 63 == 1);
        if ours != theirs || ours == 0 {
            return Some(ours.cmp(&theirs));
        }
        let magnitude = cmp_magnitude(self.limbs(), bits & !(1 << 63), counter);
        Some(if ours < 0 {
            magnitude.reverse()
        } else {
            magnitude
        })
    }
}

/// |x| (not zero) against the Number of `bits` (positive, finite, not zero).
fn cmp_magnitude(x: &[u64], bits: u64, counter: &mut Counter) -> Ordering {
    let Some((significand, e)) = parts(bits) else {
        // A subnormal is below 1, and |x| is at least 1.
        return Ordering::Greater;
    };
    if e >= 0 {
        let e = e.unsigned_abs();
        let length = bit_len_of(x);
        // The top limb decides unless the bit lengths are the same, at most 1,024 bits.
        counter.count(if length == 53 + e {
            limbs_read(x, e)
        } else {
            1
        });
        return length.cmp(&(53 + e)).then_with(|| {
            bits_from(x, e).cmp(&significand).then_with(|| {
                if any_below(x, e) {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            })
        });
    }
    // The Number's integer part and whether it has a fraction.
    let shift = e.unsigned_abs();
    let (integer, fraction) = if shift >= 64 {
        (0, true)
    } else {
        (significand >> shift, significand & ((1 << shift) - 1) != 0)
    };
    counter.count(1);
    match x {
        [low] => low.cmp(&integer).then(if fraction {
            Ordering::Less
        } else {
            Ordering::Equal
        }),
        _ => Ordering::Greater,
    }
}

/// The cost of `to_f64` of a value of `limbs` limbs: its limbs read once at most.
pub fn to_f64_cost(limbs: u64) -> Cost {
    Cost {
        limb_ops: limbs,
        scratch_limbs: 0,
        result_limbs: 0,
    }
}

/// The cost of `cmp_f64` of a value of `limbs` limbs: its limbs read once at most, and no more
/// than 16, the limbs of a value below 2^1024, as a longer value is larger than every finite
/// Number by its bit length.
pub fn cmp_f64_cost(limbs: u64) -> Cost {
    to_f64_cost(limbs.min(16))
}

/// The cost of `from_f64`: the largest finite Number is below 2^1024, 16 limbs, made in a
/// buffer of 17 written once.
pub fn from_f64_cost() -> Cost {
    Cost {
        limb_ops: 17,
        scratch_limbs: 0,
        result_limbs: 17,
    }
}
