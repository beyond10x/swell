//! Multiplication (`#sec-numeric-types-bigint-multiply`): schoolbook below
//! [`KARATSUBA_THRESHOLD`] limbs of the shorter operand, Karatsuba's method at or above it, and
//! the two count functions that say how many limb operations each performs.
//!
//! Karatsuba's method splits both operands at h, half of the longer one's length rounded up:
//! x = x1·B^h + x0 and y = y1·B^h + y0 (B = 2^64), and forms x0·y0, x1·y1 and
//! (x0 + x1)(y0 + y1) − x0·y0 − x1·y1, whose sum at the offsets 0, 2h and h is the product. A
//! pair whose shorter operand is no longer than h is unbalanced: the longer one is cut into
//! slices of the shorter one's length, from the least significant end, and each slice's
//! product is added at its offset. Each product a method forms takes the method by its
//! lengths, as [`BigInt::mul`] does; a length of 1 is the schoolbook base case.
//!
//! Every routine writes every limb of its output (the first row of the schoolbook product is
//! written, the later ones added), and no intermediate is trimmed, so the limb operations a
//! product performs depend on the lengths alone: [`schoolbook_mul_count`] and
//! [`karatsuba_mul_count`] follow the same recursion and equal the counter.
//!
//! The count functions evaluate that recursion by levels. A product of n × n limbs by
//! Karatsuba's method forms three of ⌈n/2⌉, ⌊n/2⌋ and ⌈n/2⌉ + 1 limbs, all square: the lengths
//! of one level lie in an interval, and an interval of width w gives one of width at most
//! w/2 + 2 below it, so a width of at most 3 stays at most 3, four lengths a level. Each
//! level's four counts come from the four below. A product of two lengths forms squares and
//! at most one product that is not square (the high halves, or the last slice), so its count
//! is a chain of such levels, one link for each halving of the longer length. A count is
//! the sum of saturating terms, so it is exact up to `u64::MAX` and `u64::MAX` above.

use super::{
    Alloc, BigInt, Cost, Counter, KARATSUBA_THRESHOLD, add_assign, add_into, held, sub_assign,
};

/// A method of multiplication, for [`mul_with`].
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Schoolbook,
    Karatsuba,
}

fn threshold() -> usize {
    usize::try_from(KARATSUBA_THRESHOLD).unwrap_or(usize::MAX)
}

/// The method [`BigInt::mul`] takes for operands of `a` and `b` limbs: Karatsuba's when the
/// shorter is at least [`KARATSUBA_THRESHOLD`] limbs.
pub(crate) fn by_length(a: usize, b: usize) -> Method {
    if a.min(b) >= threshold() {
        Method::Karatsuba
    } else {
        Method::Schoolbook
    }
}

/// a × b by `method` at the top level, whatever the lengths; the products the method forms
/// take their method by length. [`BigInt::mul`] is this with the method its lengths select.
#[doc(hidden)]
pub fn mul_with(
    method: Method,
    a: &BigInt,
    b: &BigInt,
    counter: &mut Counter,
) -> Result<BigInt, Alloc> {
    let (x, y) = (a.limbs(), b.limbs());
    if x.is_empty() || y.is_empty() {
        return Ok(BigInt::zero());
    }
    let mut product = held(x.len() + y.len(), counter)?;
    mul_into(&mut product, x, y, method, counter)?;
    counter.free(product.len());
    Ok(BigInt::from_vec(
        product,
        a.is_negative() != b.is_negative(),
    ))
}

impl BigInt {
    /// self × other (`#sec-numeric-types-bigint-multiply`).
    pub fn mul(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        let method = by_length(self.limbs().len(), other.limbs().len());
        mul_with(method, self, other, counter)
    }
}

/// `out` = x × y, for `out` of x.len() + y.len() limbs; every limb of `out` is written.
pub(crate) fn mul_into(
    out: &mut [u64],
    x: &[u64],
    y: &[u64],
    method: Method,
    counter: &mut Counter,
) -> Result<(), Alloc> {
    let (x, y) = if x.len() >= y.len() { (x, y) } else { (y, x) };
    if y.is_empty() {
        out.fill(0);
        return Ok(());
    }
    match method {
        Method::Karatsuba if y.len() > 1 => karatsuba(out, x, y, counter),
        _ => {
            schoolbook(out, x, y, counter);
            Ok(())
        }
    }
}

/// `out` = x × y, each limb of x by each limb of y with `u128` intermediates: a × b + c + carry
/// stays below 2^128 for limbs a, b, c and a carry below 2^64. Row i writes out[i + y.len()],
/// which no row before it wrote, and adds into the limbs below it, which the row before wrote;
/// row 0 writes all of its limbs. x.len() × y.len() limb operations.
fn schoolbook(out: &mut [u64], x: &[u64], y: &[u64], counter: &mut Counter) {
    for (i, &a) in x.iter().enumerate() {
        let Some(row) = out.get_mut(i..) else {
            break;
        };
        let (body, rest) = row.split_at_mut(y.len().min(row.len()));
        let mut carry = 0u128;
        if i == 0 {
            for (slot, &b) in body.iter_mut().zip(y) {
                let sum = u128::from(a) * u128::from(b) + carry;
                *slot = sum as u64;
                carry = sum >> 64;
            }
        } else {
            for (slot, &b) in body.iter_mut().zip(y) {
                let sum = u128::from(a) * u128::from(b) + u128::from(*slot) + carry;
                *slot = sum as u64;
                carry = sum >> 64;
            }
        }
        if let Some(top) = rest.first_mut() {
            *top = carry as u64;
        }
    }
    counter.count(x.len().saturating_mul(y.len()));
}

/// The two parts of `x` at `at`: below it and from it.
fn split(x: &[u64], at: usize) -> (&[u64], &[u64]) {
    x.split_at_checked(at).unwrap_or((x, &[]))
}

/// `out` = x × y by Karatsuba's method, for x.len() ≥ y.len() ≥ 2.
fn karatsuba(out: &mut [u64], x: &[u64], y: &[u64], counter: &mut Counter) -> Result<(), Alloc> {
    let (a, b) = (x.len(), y.len());
    let h = a - a / 2;
    if b <= h {
        return sliced(out, x, y, counter);
    }
    let (x0, x1) = split(x, h);
    let (y0, y1) = split(y, h);
    let Some((z0, z2)) = out.split_at_mut_checked(2 * h) else {
        return Ok(());
    };
    mul_into(z0, x0, y0, by_length(h, h), counter)?;
    mul_into(z2, x1, y1, by_length(a - h, b - h), counter)?;
    // (x0 + x1) and (y0 + y1), each h limbs and a carry, and their product.
    let mut scratch = held(4 * h + 4, counter)?;
    let (sx, rest) = scratch.split_at_mut(h + 1);
    let (sy, z1) = rest.split_at_mut(h + 1);
    for (sum, low, high) in [(&mut *sx, x0, x1), (&mut *sy, y0, y1)] {
        let (body, top) = sum.split_at_mut(h);
        let carry = add_into(body, low, high, counter);
        if let Some(top) = top.first_mut() {
            *top = u64::from(carry);
        }
    }
    mul_into(z1, sx, sy, by_length(h + 1, h + 1), counter)?;
    // z1 − x0·y0 − x1·y1 = x0·y1 + x1·y0, over the whole of z1 so that a borrow ends inside.
    let _ = sub_assign(z1, z0, counter);
    let _ = sub_assign(z1, z2, counter);
    // Added at h over the rest of the product: the sum fits, so the carry ends inside, and the
    // limbs of z1 past the product's end are 0.
    if let Some(middle) = out.get_mut(h..) {
        let _ = add_assign(middle, z1, counter);
    }
    counter.free(scratch.len());
    Ok(())
}

/// `out` = x × y for x.len() ≥ 2·y.len() − 1 (y no longer than half of x rounded up): x cut
/// into slices of y.len() limbs from the least significant end. The first slice's product is
/// written at 0; each later one is formed apart and added at its offset, where the limbs below
/// its top half hold the top of the slice before and the rest is not yet written.
fn sliced(out: &mut [u64], x: &[u64], y: &[u64], counter: &mut Counter) -> Result<(), Alloc> {
    let b = y.len();
    let mut product = held(2 * b, counter)?;
    for (i, slice) in x.chunks(b).enumerate() {
        let (offset, l) = (i * b, slice.len());
        let method = by_length(l, b);
        if i == 0 {
            if let Some(first) = out.get_mut(..l + b) {
                mul_into(first, slice, y, method, counter)?;
            }
            continue;
        }
        let Some(part) = product.get_mut(..l + b) else {
            continue;
        };
        mul_into(part, slice, y, method, counter)?;
        let Some(region) = out.get_mut(offset..offset + l + b) else {
            continue;
        };
        let (low, high) = region.split_at_mut(b.min(region.len()));
        let (part_low, part_high) = split(part, b);
        let mut carry = add_assign(low, part_low, counter);
        for (slot, &limb) in high.iter_mut().zip(part_high) {
            let (sum, c) = limb.overflowing_add(u64::from(carry));
            *slot = sum;
            carry = c;
        }
        counter.count(high.len());
    }
    counter.free(product.len());
    Ok(())
}

/// The limb operations `mul_with(Method::Schoolbook, …)` performs for operands of `a` and `b`
/// limbs: a × b.
#[doc(hidden)]
pub fn schoolbook_mul_count(a: u64, b: u64) -> u64 {
    a.saturating_mul(b)
}

/// The limb operations `mul_with(Method::Karatsuba, …)` performs for operands of `a` and `b`
/// limbs, by the recursion the code follows.
#[doc(hidden)]
pub fn karatsuba_mul_count(a: u64, b: u64) -> u64 {
    karatsuba_mul_count_with_steps(a, b, &mut 0)
}

/// [`karatsuba_mul_count`], adding to `steps` the steps it evaluated: one for each link of the
/// chain, each level of squares and each length of a level.
#[doc(hidden)]
pub fn karatsuba_mul_count_with_steps(a: u64, b: u64, steps: &mut u64) -> u64 {
    product(a, b, true, steps).0
}

/// The scratch of a balanced product split at h: the sums of the halves, h + 1 limbs each, and
/// their product, 2h + 2 limbs.
fn middle(h: u64) -> u64 {
    h.saturating_mul(4).saturating_add(4)
}

/// The limb operations of the additions of a balanced product of `a` × `b` limbs split at `h`
/// (b > h): the two sums of h limbs, the two differences over z1 of 2h + 2 limbs, and the
/// addition at h over the rest of the product, a + b − h limbs.
fn additions(a: u64, b: u64, h: u64) -> u64 {
    let sums = h.saturating_mul(2);
    let differences = h.saturating_mul(2).saturating_add(2).saturating_mul(2);
    let rest = a.saturating_add(b.saturating_sub(h));
    sums.saturating_add(differences).saturating_add(rest)
}

/// The count and the scratch of the product of m × m limbs by the method its length selects,
/// for each m from `low` to `high` (at most 3 apart), in that order. The products of a level
/// lie between ⌊low/2⌋ and ⌈high/2⌉ + 1, at most 3 apart again, and are evaluated once each, by
/// one call for the level below.
fn squares(low: u64, high: u64, steps: &mut u64) -> [(u64, u64); 4] {
    *steps = steps.saturating_add(1);
    let base = low.checked_div(2).unwrap_or(0);
    let below = if high >= KARATSUBA_THRESHOLD {
        squares(base, high.div_ceil(2).saturating_add(1), steps)
    } else {
        [(0, 0); 4]
    };
    let at = |m: u64| -> (u64, u64) {
        usize::try_from(m.saturating_sub(base))
            .ok()
            .and_then(|i| below.get(i))
            .copied()
            .unwrap_or((u64::MAX, u64::MAX))
    };
    let mut out = [(0u64, 0u64); 4];
    for (slot, m) in out.iter_mut().zip(low..=high) {
        *steps = steps.saturating_add(1);
        *slot = if m < KARATSUBA_THRESHOLD {
            (schoolbook_mul_count(m, m), 0)
        } else {
            let h = m.div_ceil(2);
            let (z0, s0) = at(h);
            let (z2, s2) = at(m.saturating_sub(h));
            let (z1, s1) = at(h.saturating_add(1));
            let ops = z0
                .saturating_add(z2)
                .saturating_add(z1)
                .saturating_add(additions(m, m, h));
            (ops, s0.max(s2).max(middle(h).saturating_add(s1)))
        };
    }
    out
}

/// The count and the scratch of a product of `a` and `b` limbs: by Karatsuba's method at the
/// top when `forced`, by the method its lengths select otherwise; the products it forms take
/// theirs by length. Each link forms squares and at most one product that is not square, the
/// next link, whose longer length is at most half of this one's rounded up.
pub(crate) fn product(a: u64, b: u64, forced: bool, steps: &mut u64) -> (u64, u64) {
    let (mut a, mut b) = (a.max(b), a.min(b));
    let mut karatsuba = forced || b >= KARATSUBA_THRESHOLD;
    // The scratch of the links above, alive while this one runs: the product buffers of the
    // slicings above it.
    let (mut ops, mut scratch, mut offset) = (0u64, 0u64, 0u64);
    loop {
        *steps = steps.saturating_add(1);
        if !karatsuba || b <= 1 {
            ops = ops.saturating_add(schoolbook_mul_count(a, b));
            break;
        }
        if a == b && b >= KARATSUBA_THRESHOLD {
            let [(count, square), ..] = squares(a, a, steps);
            ops = ops.saturating_add(count);
            scratch = scratch.max(offset.saturating_add(square));
            break;
        }
        let h = a.div_ceil(2);
        if b <= h {
            // ⌊a / b⌋ full slices and one of a mod b limbs beside a product buffer of 2b limbs;
            // every slice but the first is added over its length and b: (a − b) + (slices − 1)·b.
            let full = a.checked_div(b).unwrap_or(0);
            let last = a.checked_rem(b).unwrap_or(0);
            let later = full.saturating_sub(u64::from(last == 0));
            let [(count, square), ..] = squares(b, b, steps);
            ops = ops
                .saturating_add(full.saturating_mul(count))
                .saturating_add(a.saturating_sub(b))
                .saturating_add(later.saturating_mul(b));
            let buffer = b.saturating_mul(2);
            scratch = scratch.max(offset.saturating_add(buffer).saturating_add(square));
            offset = offset.saturating_add(buffer);
            (a, b) = (b, last);
        } else {
            let [(z0, s0), (z1, s1), ..] = squares(h, h.saturating_add(1), steps);
            ops = ops
                .saturating_add(z0)
                .saturating_add(z1)
                .saturating_add(additions(a, b, h));
            let alive = s0.max(middle(h).saturating_add(s1));
            scratch = scratch.max(offset.saturating_add(alive));
            (a, b) = (a.saturating_sub(h), b.saturating_sub(h));
        }
        karatsuba = b >= KARATSUBA_THRESHOLD;
    }
    (ops, scratch)
}

/// The cost of `mul` of operands of `a` and `b` limbs: `limb_ops` is exactly the count of the
/// method the lengths select, `scratch_limbs` exactly the most limbs its temporaries hold at
/// once.
pub fn mul_cost(a: u64, b: u64) -> Cost {
    mul_cost_with_steps(a, b, &mut 0)
}

/// [`mul_cost`], adding to `steps` the steps it evaluated.
#[doc(hidden)]
pub fn mul_cost_with_steps(a: u64, b: u64, steps: &mut u64) -> Cost {
    if a == 0 || b == 0 {
        return Cost::default();
    }
    let (limb_ops, scratch_limbs) = product(a, b, false, steps);
    Cost {
        limb_ops,
        scratch_limbs,
        result_limbs: a.saturating_add(b),
    }
}

/// The bounds of the bit length of a × b for operands of `a` and `b` bits: `(a + b − 1, a + b)`
/// when neither is zero, `(0, 0)` otherwise.
pub fn mul_bits(a: u64, b: u64) -> (u64, u64) {
    if a == 0 || b == 0 {
        (0, 0)
    } else {
        let sum = a.saturating_add(b);
        (sum.saturating_sub(1), sum)
    }
}
