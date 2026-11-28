//! Exponentiation (`#sec-numeric-types-bigint-exponentiate`): a negative exponent is
//! [`Power::NegativeExponent`] (step 1, the engine's `RangeError`), `0n ** 0n` is `1n` (step 2),
//! a base of 0, 1 or −1 is answered without a loop whatever the exponent, and any other base by
//! left-to-right binary exponentiation over the exponent's bits with the multiplication of
//! [`mul`](super::mul).
//!
//! The products are formed as the core's multiplication forms its own: on operands of lengths
//! the base's bit length and the exponent decide alone, and untrimmed. The value base^k after a
//! step has at most b·k bits for a base of b bits, so it is held in ⌈b·k / 64⌉ limbs, and the
//! next product takes exactly that many limbs of it as its operand, zero limbs at the top
//! included. The limb operations of a power are then the sum of the `mul_cost` of its products,
//! and [`pow_cost`] equals the counter: the cost is a function of the base's bit length and the
//! exponent alone. Where |base| is near 2^(b − 1) the bound b·k is above the value's length,
//! and the work is on the longer operands: for a base of 2 (b = 2, base^k of k + 1 bits) each
//! operand has about twice the limbs of the value, a schoolbook product about four times its
//! limb operations, and the result keeps about twice the room its limbs need. The products are
//! written in turn into two buffers of the length of the last and largest product, both
//! reserved before the first limb operation, so a power whose buffers cannot be reserved
//! answers [`Power::Alloc`] before it computes.

use super::mul::{by_length, mul_cost_with_steps, mul_into};
use super::{Alloc, BigInt, Cost, Counter, held};

/// Why a power answered no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// The exponent is negative (6.1.6.2.3, step 1: the engine throws a `RangeError`).
    NegativeExponent,
    /// A reservation was refused, or the result cannot be addressed (an exponent longer than 64
    /// bits with a base of absolute value 2 or more).
    Alloc,
}

impl From<Alloc> for Power {
    fn from(_: Alloc) -> Power {
        Power::Alloc
    }
}

/// The exponent as a `u64`: `Some` when it has at most 64 bits, `None` when it is longer.
fn small(exponent: &BigInt) -> Option<u64> {
    match exponent.limbs() {
        [] => Some(0),
        [limb] => Some(*limb),
        _ => None,
    }
}

/// The limbs of a value of at most `bits` bits.
fn limbs_for(bits: u128) -> u128 {
    bits.div_ceil(64)
}

/// One product of the exponentiation: the operand lengths, and whether it squares (both operands
/// the value so far) or multiplies by the base.
#[derive(Clone, Copy)]
struct Product {
    x: u128,
    y: u128,
    square: bool,
}

/// The products of left-to-right binary exponentiation of a base of `base_bits` bits by
/// `exponent` (≥ 2): for each bit below the top, a squaring, and a multiplication by the base
/// where the bit is 1. `k` is the exponent of the value so far, at most `exponent`.
struct Walk {
    base_bits: u128,
    exponent: u64,
    bit: u32,
    k: u128,
    multiply: bool,
}

impl Walk {
    fn new(base_bits: u64, exponent: u64) -> Walk {
        Walk {
            base_bits: u128::from(base_bits),
            exponent,
            bit: 63u32.saturating_sub(exponent.leading_zeros()),
            k: 1,
            multiply: false,
        }
    }

    fn length(&self) -> u128 {
        limbs_for(self.base_bits.saturating_mul(self.k))
    }
}

impl Iterator for Walk {
    type Item = Product;

    fn next(&mut self) -> Option<Product> {
        if self.multiply {
            self.multiply = false;
            let x = self.length();
            self.k = self.k.saturating_add(1);
            return Some(Product {
                x,
                y: limbs_for(self.base_bits),
                square: false,
            });
        }
        if self.bit == 0 {
            return None;
        }
        self.bit -= 1;
        let x = self.length();
        self.k = self.k.saturating_mul(2);
        self.multiply = self.exponent.checked_shr(self.bit).unwrap_or(0) & 1 == 1;
        Some(Product {
            x,
            y: x,
            square: true,
        })
    }
}

/// The buffer of the largest product and the number of products.
fn buffers(base_bits: u64, exponent: u64) -> (u128, u64) {
    Walk::new(base_bits, exponent).fold((0, 0), |(largest, count), p| {
        (
            largest.max(p.x.saturating_add(p.y)),
            count.saturating_add(1),
        )
    })
}

impl BigInt {
    /// self ** exponent (`#sec-numeric-types-bigint-exponentiate`). The operation has no limit
    /// of its own: a caller with a limit compares the lower bound of [`pow_bits`] with it, and
    /// charges [`pow_cost`], before it calls.
    pub fn pow(&self, exponent: &BigInt, counter: &mut Counter) -> Result<BigInt, Power> {
        if exponent.is_negative() {
            return Err(Power::NegativeExponent);
        }
        let odd = exponent.limbs().first().is_some_and(|limb| limb & 1 == 1);
        let negative = self.is_negative() && odd;
        if self.bit_len() <= 1 || exponent.is_zero() {
            // 0, 1 or −1 to any power, or anything to the power 0: one limb read or written.
            counter.count(1);
            let one = exponent.is_zero() || !self.is_zero();
            if !one {
                return Ok(BigInt::zero());
            }
            let mut value = held(1, counter)?;
            if let Some(limb) = value.first_mut() {
                *limb = 1;
            }
            counter.free(1);
            return Ok(BigInt::from_vec(value, negative));
        }
        let e = small(exponent).ok_or(Power::Alloc)?;
        let base = self.limbs();
        if e == 1 {
            let mut copy = held(base.len(), counter)?;
            copy.copy_from_slice(base);
            counter.count(base.len());
            counter.free(copy.len());
            return Ok(BigInt::from_vec(copy, negative));
        }
        let (largest, count) = buffers(self.bit_len(), e);
        let largest = usize::try_from(largest).map_err(|_| Alloc)?;
        let mut first = held(largest, counter)?;
        let mut second = held(if count >= 2 { largest } else { 0 }, counter)?;
        let mut last = 0;
        {
            let (mut write, mut read) = (&mut first, &mut second);
            for (i, product) in Walk::new(self.bit_len(), e).enumerate() {
                let (Ok(x), Ok(y)) = (usize::try_from(product.x), usize::try_from(product.y))
                else {
                    return Err(Power::Alloc);
                };
                last = x.saturating_add(y);
                let source: &[u64] = if i == 0 { base } else { read };
                let xs = source.get(..x).unwrap_or(source);
                let ys = if product.square { xs } else { base };
                let Some(out) = write.get_mut(..last) else {
                    return Err(Power::Alloc);
                };
                mul_into(out, xs, ys, by_length(x, y), counter)?;
                core::mem::swap(&mut write, &mut read);
            }
        }
        counter.free(first.len().saturating_add(second.len()));
        let mut value = if count % 2 == 1 { first } else { second };
        value.truncate(last);
        Ok(BigInt::from_vec(value, negative))
    }
}

/// The bounds of the bit length of base ** exponent (`(0, 0)` for a negative exponent, which has
/// no result): for a base of 0, 1 or −1 `(0, 1)`; otherwise, for a base of b bits and e the
/// exponent (`u64::MAX` when it is longer than 64 bits), `((b − 1)·e + 1, max(1, b·e))`,
/// saturating, since 2^(b − 1) ≤ |base| < 2^b.
pub fn pow_bits(base: &BigInt, exponent: &BigInt) -> (u64, u64) {
    if exponent.is_negative() {
        return (0, 0);
    }
    pow_bits_of(base.bit_len(), small(exponent))
}

/// [`pow_bits`] of a base of `base_bits` bits and a non-negative exponent, `None` when it is
/// longer than 64 bits.
#[doc(hidden)]
pub fn pow_bits_of(base_bits: u64, exponent: Option<u64>) -> (u64, u64) {
    if base_bits <= 1 {
        return (0, 1);
    }
    let b = u128::from(base_bits);
    let e = u128::from(exponent.unwrap_or(u64::MAX));
    let saturated = |x: u128| u64::try_from(x).unwrap_or(u64::MAX);
    let lower = (b - 1).saturating_mul(e).saturating_add(1);
    let upper = b.saturating_mul(e).max(1);
    (saturated(lower), saturated(upper))
}

/// The cost of `pow` (nothing for a negative exponent): for a base of 0, 1 or −1 one limb
/// operation and one result limb, whatever the exponent; otherwise it reads the base's bit
/// length and the exponent. At the exponent 0 one limb operation and one result limb (`1n`), at
/// 1 the copy of the base; from 2 the sum of the `mul_cost` of the products of the
/// exponentiation (see the module), the result the buffer of the last product, and the scratch
/// the other buffer (when there are two products or more) and the most scratch of one product.
/// An exponent longer than 64 bits gives `u64::MAX` for each.
pub fn pow_cost(base: &BigInt, exponent: &BigInt) -> Cost {
    if exponent.is_negative() {
        return Cost::default();
    }
    pow_cost_with_steps(base.bit_len(), small(exponent), &mut 0)
}

/// [`pow_cost`] of a base of `base_bits` bits and a non-negative exponent (`None` when it is
/// longer than 64 bits), adding to `steps` one for the call, one for each product and the steps
/// of each product's `mul_cost`.
#[doc(hidden)]
pub fn pow_cost_with_steps(base_bits: u64, exponent: Option<u64>, steps: &mut u64) -> Cost {
    *steps = steps.saturating_add(1);
    let one = Cost {
        limb_ops: 1,
        scratch_limbs: 0,
        result_limbs: 1,
    };
    let all = Cost {
        limb_ops: u64::MAX,
        scratch_limbs: u64::MAX,
        result_limbs: u64::MAX,
    };
    if base_bits <= 1 {
        return one;
    }
    let Some(e) = exponent else {
        return all;
    };
    match e {
        0 => return one,
        1 => {
            let n = base_bits.div_ceil(64);
            return Cost {
                limb_ops: n,
                scratch_limbs: 0,
                result_limbs: n,
            };
        }
        _ => {}
    }
    let saturated = |x: u128| u64::try_from(x).unwrap_or(u64::MAX);
    let (mut ops, mut scratch, mut largest, mut count) = (0u64, 0u64, 0u128, 0u64);
    for product in Walk::new(base_bits, e) {
        *steps = steps.saturating_add(1);
        largest = largest.max(product.x.saturating_add(product.y));
        count = count.saturating_add(1);
        let cost = mul_cost_with_steps(saturated(product.x), saturated(product.y), steps);
        ops = ops.saturating_add(cost.limb_ops);
        scratch = scratch.max(cost.scratch_limbs);
    }
    let Ok(result) = u64::try_from(largest) else {
        return all;
    };
    let other = if count >= 2 { result } else { 0 };
    Cost {
        limb_ops: ops,
        scratch_limbs: other.saturating_add(scratch),
        result_limbs: result,
    }
}
