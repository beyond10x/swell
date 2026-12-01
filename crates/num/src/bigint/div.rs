//! Division (`#sec-numeric-types-bigint-divide`, `#sec-numeric-types-bigint-remainder`): the
//! quotient truncated toward zero and the remainder with the sign of the dividend, by Knuth's
//! algorithm D (TAOCP vol. 2, 4.3.1): the divisor shifted so that its top bit is set, each
//! digit of the quotient estimated from the top two limbs of the remainder, corrected by the
//! third, multiplied and subtracted, and added back once when it was still one too large. A
//! divisor of one limb takes a path of its own, one pass of `u128` quotients.

use alloc::vec::Vec;

use super::{Alloc, BigInt, Cost, Counter, Division, held};

impl BigInt {
    /// self / other, truncated toward zero (`#sec-numeric-types-bigint-divide`); a zero divisor
    /// is [`Division::ByZero`] (the engine's `RangeError`).
    pub fn div(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Division> {
        self.div_rem(other, counter).map(|(quotient, _)| quotient)
    }

    /// self − other × (self / other), with the sign of self
    /// (`#sec-numeric-types-bigint-remainder`); a zero divisor is [`Division::ByZero`].
    pub fn rem(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Division> {
        self.div_rem(other, counter).map(|(_, remainder)| remainder)
    }

    /// The quotient and the remainder of [`BigInt::div`] and [`BigInt::rem`], from one division.
    pub fn div_rem(
        &self,
        other: &BigInt,
        counter: &mut Counter,
    ) -> Result<(BigInt, BigInt), Division> {
        if other.is_zero() {
            return Err(Division::ByZero);
        }
        let (quotient, remainder) = div_rem_limbs(self.limbs(), other.limbs(), counter)?;
        counter.free(quotient.len().saturating_add(remainder.len()));
        let quotient_negative = self.is_negative() != other.is_negative();
        Ok((
            BigInt::from_vec(quotient, quotient_negative),
            BigInt::from_vec(remainder, self.is_negative()),
        ))
    }
}

/// u = q·v + r with 0 ≤ r < v, for v with no zero limb at the top (u may have some): q of
/// u.len() − v.len() + 1 limbs (none when u is the shorter) and r of min(u.len(), v.len())
/// limbs, neither trimmed. Both are told to the counter as held; the caller tells it when it
/// drops them or hands them over.
pub(crate) fn div_rem_limbs(
    u: &[u64],
    v: &[u64],
    counter: &mut Counter,
) -> Result<(Vec<u64>, Vec<u64>), Alloc> {
    match v {
        [] => Ok((Vec::new(), Vec::new())),
        _ if u.len() < v.len() => {
            let mut remainder = held(u.len(), counter)?;
            remainder.copy_from_slice(u);
            counter.count(u.len());
            Ok((Vec::new(), remainder))
        }
        [divisor] => {
            let mut quotient = held(u.len(), counter)?;
            let mut remainder = held(1, counter)?;
            let rest = div_by_limb(&mut quotient, u, *divisor, counter);
            if let Some(slot) = remainder.first_mut() {
                *slot = rest;
            }
            Ok((quotient, remainder))
        }
        _ => knuth(u, v, counter),
    }
}

/// `quotient` = u / d (one limb each, most significant first), answering u mod d: the
/// remainder is below d, so remainder × 2^64 + limb fits a `u128` and its quotient a limb.
pub(crate) fn div_by_limb(quotient: &mut [u64], u: &[u64], d: u64, counter: &mut Counter) -> u64 {
    let divisor = u128::from(d.max(1));
    let mut remainder = 0u128;
    for (slot, &limb) in quotient.iter_mut().rev().zip(u.iter().rev()) {
        let current = (remainder << 64) | u128::from(limb);
        *slot = (current / divisor) as u64;
        remainder = current % divisor;
    }
    counter.count(u.len());
    remainder as u64
}

/// Algorithm D for v of n ≥ 2 limbs whose top limb is not 0 and u of n + m limbs.
fn knuth(u: &[u64], v: &[u64], counter: &mut Counter) -> Result<(Vec<u64>, Vec<u64>), Alloc> {
    let n = v.len();
    let m = u.len() - n;
    let shift = v.last().map_or(0, |top| top.leading_zeros());
    // D1: normalize. The divisor's top bit is set; the dividend gains a limb at the top.
    let mut vn = held(n, counter)?;
    let _ = shift_left(&mut vn, v, shift, counter);
    let mut un = held(u.len() + 1, counter)?;
    let carry = shift_left(&mut un, u, shift, counter);
    if let Some(top) = un.last_mut() {
        *top = carry;
    }
    let (Some(&v_top), Some(&v_second)) = (vn.last(), vn.get(n - 2)) else {
        counter.free(vn.len() + un.len());
        return Ok((Vec::new(), Vec::new()));
    };
    let mut quotient = held(m + 1, counter)?;
    for (j, digit) in quotient.iter_mut().enumerate().rev() {
        let Some(window) = un.get_mut(j..j + n + 1) else {
            continue;
        };
        let (Some(&top), Some(&next), Some(&third)) =
            (window.get(n), window.get(n - 1), window.get(n - 2))
        else {
            continue;
        };
        // D3: the estimate from the top two limbs, corrected by the third. The window's top
        // limb is at most the divisor's, so the estimate is at most 2^64 + 1, and the
        // product with a limb stays below 2^128.
        let numerator = (u128::from(top) << 64) | u128::from(next);
        let mut estimate = numerator / u128::from(v_top);
        let mut rest = numerator % u128::from(v_top);
        while estimate >> 64 != 0
            || estimate * u128::from(v_second) > ((rest << 64) | u128::from(third))
        {
            estimate -= 1;
            rest += u128::from(v_top);
            if rest >> 64 != 0 {
                break;
            }
        }
        // D4: multiply and subtract. The estimate is below 2^64 here.
        let q = estimate as u64;
        let (body, high) = window.split_at_mut(n);
        let mut carry = 0u64;
        let mut borrow = false;
        for (slot, &d) in body.iter_mut().zip(&vn) {
            let product = u128::from(q) * u128::from(d) + u128::from(carry);
            carry = (product >> 64) as u64;
            let (difference, b1) = slot.overflowing_sub(product as u64);
            let (difference, b2) = difference.overflowing_sub(u64::from(borrow));
            *slot = difference;
            borrow = b1 || b2;
        }
        counter.count(n);
        let mut negative = false;
        if let Some(slot) = high.first_mut() {
            let (difference, b1) = slot.overflowing_sub(carry);
            let (difference, b2) = difference.overflowing_sub(u64::from(borrow));
            *slot = difference;
            negative = b1 || b2;
        }
        *digit = q;
        if negative {
            // D6: the digit was one too large; add the divisor back.
            counter.add_back();
            *digit = q.wrapping_sub(1);
            let mut carry = false;
            for (slot, &d) in body.iter_mut().zip(&vn) {
                let (sum, c1) = slot.overflowing_add(d);
                let (sum, c2) = sum.overflowing_add(u64::from(carry));
                *slot = sum;
                carry = c1 || c2;
            }
            counter.count(n);
            if let Some(slot) = high.first_mut() {
                *slot = slot.wrapping_add(u64::from(carry));
            }
        }
    }
    // D8: the remainder is the low n limbs shifted back.
    let mut remainder = held(n, counter)?;
    if let Some(low) = un.get(..n + 1) {
        shift_right(&mut remainder, low, shift, counter);
    }
    counter.free(vn.len() + un.len());
    Ok((quotient, remainder))
}

/// `out` = the limbs of `x` shifted left by `shift` bits (below 64), over x's length; answers
/// the bits shifted out at the top.
fn shift_left(out: &mut [u64], x: &[u64], shift: u32, counter: &mut Counter) -> u64 {
    let mut carry = 0u64;
    for (slot, &limb) in out.iter_mut().zip(x) {
        if shift == 0 {
            *slot = limb;
        } else {
            *slot = (limb << shift) | carry;
            carry = limb >> (64 - shift);
        }
    }
    counter.count(x.len());
    carry
}

/// `out` = floor(x / 2^shift) over out's length, for `x` one limb longer than `out`.
fn shift_right(out: &mut [u64], x: &[u64], shift: u32, counter: &mut Counter) {
    for (slot, pair) in out.iter_mut().zip(x.windows(2)) {
        if let [low, high] = *pair {
            *slot = if shift == 0 {
                low
            } else {
                (low >> shift) | (high << (64 - shift))
            };
        }
    }
    counter.count(out.len());
}

/// The limb operations of a division of `a` limbs by `b`: those every division of these
/// lengths performs, and the most the add-back steps add.
fn counts(a: u64, b: u64) -> (u64, u64) {
    if b == 0 {
        (0, 0)
    } else if a < b || b == 1 {
        (a, 0)
    } else {
        // Both shifts, one multiply-and-subtract of b limbs per digit, the shift back; one
        // add-back of b limbs per digit at most.
        let per_digit = digits(a, b).saturating_mul(b);
        let base = b
            .saturating_add(a)
            .saturating_add(per_digit)
            .saturating_add(b);
        (base, per_digit)
    }
}

/// The digits of the quotient of `a` limbs by `b` limbs (a ≥ b): a − b + 1.
fn digits(a: u64, b: u64) -> u64 {
    a.saturating_sub(b).saturating_add(1)
}

fn limb_ops(a: u64, b: u64) -> u64 {
    let (base, add_backs) = counts(a, b);
    base.saturating_add(add_backs)
}

/// The cost of `div` of `a` limbs by `b` limbs (`b` > 0; a zero divisor costs nothing). The
/// limbs held at once by algorithm D: the shifted divisor (b) and dividend (a + 1), the
/// quotient (a − b + 1) and the remainder (b), the latter dropped by `div`.
pub fn div_cost(a: u64, b: u64) -> Cost {
    let (scratch_limbs, result_limbs) = match (a, b) {
        (_, 0) => (0, 0),
        _ if a < b => (a, 0),
        (_, 1) => (1, a),
        _ => (
            a.saturating_add(1).saturating_add(b.saturating_mul(2)),
            digits(a, b),
        ),
    };
    Cost {
        limb_ops: limb_ops(a, b),
        scratch_limbs,
        result_limbs,
    }
}

/// The cost of `rem` of `a` limbs by `b` limbs.
pub fn rem_cost(a: u64, b: u64) -> Cost {
    let (scratch_limbs, result_limbs) = match (a, b) {
        (_, 0) => (0, 0),
        _ if a < b => (0, a),
        (_, 1) => (a, 1),
        _ => (
            a.saturating_add(1)
                .saturating_add(b)
                .saturating_add(digits(a, b)),
            b,
        ),
    };
    Cost {
        limb_ops: limb_ops(a, b),
        scratch_limbs,
        result_limbs,
    }
}

/// The bounds of the bit length of a / b for operands of `a` and `b` bits: `(a − b, a − b + 1)`
/// when a ≥ b, 0 when a < b (and for a zero divisor, which has no quotient).
pub fn div_bits(a: u64, b: u64) -> (u64, u64) {
    if b == 0 || a < b {
        (0, 0)
    } else {
        let low = a.saturating_sub(b);
        (low, low.saturating_add(1))
    }
}

/// The bounds of the bit length of a mod b: at most the shorter of the two.
pub fn rem_bits(a: u64, b: u64) -> (u64, u64) {
    (0, a.min(b))
}
