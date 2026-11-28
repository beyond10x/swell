//! The shifts (`#sec-numeric-types-bigint-leftShift`,
//! `#sec-numeric-types-bigint-signedRightShift`): x × 2^y, and floor(x / 2^y) for a right shift
//! (a negative value rounds toward −∞: `−5n >> 1n` is `−3n`); a negative shift shifts the other
//! way. `BigInt::unsignedRightShift` is a `TypeError` of the engine and has no function here.
//!
//! A shift by s bits moves the limbs by q = ⌊s / 64⌋ and the bits by s mod 64. A right shift
//! past the value's limbs answers `0n` or `−1n` with no loop over the shift; a left shift of a
//! non-zero value by a shift longer than 64 bits answers [`Alloc`] before it reserves anything,
//! since its result cannot be addressed. A right shift of a negative value reads the limbs it
//! drops (are they all zero?) and adds 1 to the shifted magnitude when one is not: −x shifted
//! right is −⌈x / 2^s⌉.

use super::{Alloc, BigInt, Cost, Counter, as_u64, held};

/// The direction and length of a shift once its sign is read: left or right, by `Some(bits)` or
/// by a length longer than 64 bits.
#[derive(Clone, Copy)]
struct Shift {
    left: bool,
    amount: Option<u64>,
}

/// A shift by `shift` bits to the left when `left` (to the right otherwise), turned around for a
/// negative shift.
fn resolve(shift: &BigInt, left: bool) -> Shift {
    let amount = match shift.limbs() {
        [] => Some(0),
        [limb] => Some(*limb),
        _ => None,
    };
    Shift {
        left: left != shift.is_negative(),
        amount,
    }
}

impl BigInt {
    /// self << shift (`#sec-numeric-types-bigint-leftShift`): self × 2^shift; a negative shift
    /// shifts right. The operation has no limit of its own: a caller with a limit compares the
    /// lower bound of [`shift_bits`] with it, and charges [`shift_cost`], before it calls.
    pub fn shl(&self, shift: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        self.shifted(resolve(shift, true), counter)
    }

    /// self >> shift (`#sec-numeric-types-bigint-signedRightShift`): floor(self / 2^shift); a
    /// negative shift shifts left. The operation has no limit of its own: a negative shift is a
    /// left shift, so a caller with a limit compares the lower bound of [`shift_bits`] with it,
    /// and charges [`shift_cost`], before it calls.
    pub fn shr(&self, shift: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        self.shifted(resolve(shift, false), counter)
    }

    fn shifted(&self, shift: Shift, counter: &mut Counter) -> Result<BigInt, Alloc> {
        if self.is_zero() {
            return Ok(BigInt::zero());
        }
        let m = self.limbs();
        let negative = self.is_negative();
        if shift.left {
            let s = shift.amount.ok_or(Alloc)?;
            let q = usize::try_from(s / 64).map_err(|_| Alloc)?;
            let r = (s % 64) as u32;
            let length = m
                .len()
                .checked_add(q)
                .and_then(|n| n.checked_add(1))
                .ok_or(Alloc)?;
            let mut out = held(length, counter)?;
            // The q limbs below the shifted value stay the zeros `held` wrote; they are counted
            // with the rest of the result.
            if let Some(high) = out.get_mut(q..) {
                let mut carry = 0u64;
                for (slot, &limb) in high.iter_mut().zip(m) {
                    if r == 0 {
                        *slot = limb;
                    } else {
                        *slot = (limb << r) | carry;
                        carry = limb >> (64 - r);
                    }
                }
                if let Some(top) = high.get_mut(m.len()) {
                    *top = carry;
                }
            }
            counter.count(length);
            counter.free(length);
            return Ok(BigInt::from_vec(out, negative));
        }
        let q = shift
            .amount
            .and_then(|s| usize::try_from(s / 64).ok())
            .filter(|&q| q < m.len());
        let Some(q) = q else {
            // Every limb is shifted out: 0n, or −1n for a negative value.
            if !negative {
                return Ok(BigInt::zero());
            }
            let mut out = held(1, counter)?;
            if let Some(limb) = out.first_mut() {
                *limb = 1;
            }
            counter.count(1);
            counter.free(1);
            return Ok(BigInt::from_vec(out, true));
        };
        let r = (shift.amount.unwrap_or(0) % 64) as u32;
        let source = m.get(q..).unwrap_or_default();
        // A negative value adds 1 where a bit it drops is set: the q limbs below and the low r
        // bits of the next, read all (no early exit, so the count is what was read).
        let mut carry = false;
        let mut length = source.len();
        if negative {
            let dropped = m.iter().take(q).fold(false, |any, &limb| any | (limb != 0));
            let low = source
                .first()
                .map_or(0, |&limb| if r == 0 { 0 } else { limb & ((1u64 << r) - 1) });
            carry = dropped || low != 0;
            counter.count(q);
            length = length.saturating_add(1);
        }
        let mut out = held(length, counter)?;
        for (i, slot) in out.iter_mut().enumerate() {
            let low = source.get(i).copied().unwrap_or(0);
            let high = source.get(i + 1).copied().unwrap_or(0);
            let limb = if r == 0 {
                low
            } else {
                (low >> r) | (high << (64 - r))
            };
            let (sum, c) = limb.overflowing_add(u64::from(carry));
            *slot = sum;
            carry = c;
        }
        counter.count(length);
        counter.free(length);
        Ok(BigInt::from_vec(out, negative))
    }
}

/// The bounds of the bit length of `value` shifted by `shift` to the left when `left` (to the
/// right otherwise; a negative shift turns it around). A left shift of a non-zero value of a
/// bits by s has a + s bits (`u64::MAX` for a shift longer than 64 bits); a right shift of a
/// non-negative value a − s, and of a negative one −⌈|x| / 2^s⌉: a − s or a − s + 1 bits, and 1
/// bit (−1n) once s ≥ a. Zero has 0 bits.
pub fn shift_bits(value: &BigInt, shift: &BigInt, left: bool) -> (u64, u64) {
    let shift = resolve(shift, left);
    shift_bits_of(
        value.bit_len(),
        value.is_negative(),
        shift.left,
        shift.amount,
    )
}

/// [`shift_bits`] of a value of `value_bits` bits shifted by `amount` (`None` when it is longer
/// than 64 bits) in the direction `left`.
#[doc(hidden)]
pub fn shift_bits_of(
    value_bits: u64,
    negative: bool,
    left: bool,
    amount: Option<u64>,
) -> (u64, u64) {
    if value_bits == 0 {
        return (0, 0);
    }
    if left {
        let bits = amount.map_or(u64::MAX, |s| value_bits.saturating_add(s));
        return (bits, bits);
    }
    let s = amount.unwrap_or(u64::MAX);
    if !negative {
        let bits = value_bits.saturating_sub(s);
        (bits, bits)
    } else if s >= value_bits {
        (1, 1)
    } else {
        let bits = value_bits - s;
        (bits, bits.saturating_add(1))
    }
}

/// The cost of `value` shifted by `shift` to the left when `left` (a negative shift turns it
/// around). For a value of a limbs and q = ⌊s / 64⌋: a left shift writes a + q + 1 limbs; a
/// right shift of a non-negative value a − q, of a negative one reads the q dropped limbs and
/// writes a − q + 1 (a + 1 limb operations); past the value's limbs nothing, or the one limb of
/// −1n. No scratch. A left shift of a non-zero value longer than 64 bits is `u64::MAX` for each.
pub fn shift_cost(value: &BigInt, shift: &BigInt, left: bool) -> Cost {
    let shift = resolve(shift, left);
    shift_cost_of(
        as_u64(value.limbs().len()),
        value.is_negative(),
        shift.left,
        shift.amount,
    )
}

/// [`shift_cost`] of a value of `value_limbs` limbs shifted by `amount` (`None` when it is
/// longer than 64 bits) in the direction `left`.
#[doc(hidden)]
pub fn shift_cost_of(value_limbs: u64, negative: bool, left: bool, amount: Option<u64>) -> Cost {
    let only = |limb_ops: u64, result_limbs: u64| Cost {
        limb_ops,
        scratch_limbs: 0,
        result_limbs,
    };
    if value_limbs == 0 {
        return Cost::default();
    }
    if left {
        let Some(s) = amount else {
            return Cost {
                limb_ops: u64::MAX,
                scratch_limbs: u64::MAX,
                result_limbs: u64::MAX,
            };
        };
        let length = value_limbs.saturating_add(s / 64).saturating_add(1);
        return only(length, length);
    }
    let q = amount.map_or(u64::MAX, |s| s / 64);
    match (q < value_limbs, negative) {
        (false, false) => Cost::default(),
        (false, true) => only(1, 1),
        (true, false) => only(value_limbs - q, value_limbs - q),
        (true, true) => only(
            value_limbs.saturating_add(1),
            (value_limbs - q).saturating_add(1),
        ),
    }
}
