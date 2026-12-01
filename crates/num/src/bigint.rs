//! `BigInt`, the signed integer of any length of `#sec-ecmascript-language-types-bigint-type`
//! (`docs/design/engine.md`, decision 6, "`BigInt`" and "Big integers in slice 4"): a sign and
//! the magnitude `Nat` of slice 4 (`nat.rs`: 64-bit limbs, least significant first, `u128`
//! intermediates, no zero limb at the top). Zero is never negative.
//!
//! - this file: the type, its construction, `neg`, `add` and `sub`
//!   (`#sec-numeric-types-bigint-unaryMinus`, `#sec-numeric-types-bigint-add`,
//!   `#sec-numeric-types-bigint-subtract`), the comparison, the allocation of every buffer,
//!   the counter of limb operations and the costs and bit bounds of addition;
//! - [`mul`]: schoolbook and Karatsuba multiplication (`#sec-numeric-types-bigint-multiply`)
//!   and their counts, which decide [`KARATSUBA_THRESHOLD`];
//! - [`div`]: Knuth's algorithm D (`#sec-numeric-types-bigint-divide`,
//!   `#sec-numeric-types-bigint-remainder`);
//! - [`radix`]: the text in a radix from 2 to 36 both ways (`#sec-numeric-types-bigint-tostring`);
//! - [`text`]: `StringToBigInt` (`#sec-stringtobigint`) and the value of a BigInt literal
//!   (`#sec-numericvalue`);
//! - [`number`]: the Numbers: 𝔽(ℝ(x)), `NumberToBigInt` (`#sec-numbertobigint`) and the exact
//!   comparison with a Number (`#sec-islessthan`, `#sec-islooselyequal`);
//! - [`pow`]: exponentiation by left-to-right binary exponentiation on operands of the lengths
//!   its bit bounds give (`#sec-numeric-types-bigint-exponentiate`);
//! - [`shift`]: the left and the signed right shift, a right shift of a negative value rounded
//!   toward −∞ (`#sec-numeric-types-bigint-leftShift`,
//!   `#sec-numeric-types-bigint-signedRightShift`);
//! - [`bitwise`]: `and`, `or`, `xor` and `not` on the infinite two's complement
//!   (`#sec-bigintbitwiseop`, `#sec-numeric-types-bigint-bitwiseNOT`) and the arithmetic of
//!   `BigInt.asIntN` and `BigInt.asUintN` (`#sec-bigint.asintn`, `#sec-bigint.asuintn`).
//!
//! Every buffer whose length an operand sets is made by [`zeroed`], which asks for the room
//! first and answers [`Alloc`] when it is refused, so an operation of any length fails as a
//! value and never aborts. Every operation whose length an operand sets has a cost function
//! of operand lengths alone ([`Cost`]: limb operations, limbs of temporaries, limbs of the
//! result), so that the engine charges steps (decision 3) and memory (decision 4) before it
//! computes, and a pair of bit bounds of its result, the lower of which the engine compares
//! with the host's `bigint_bits` before it computes. Each operation takes a [`Counter`] and
//! adds the limb operations it performed, once per loop at its end; the trimming of a result's
//! zero limbs and the comparison of two magnitudes are not counted, as each is at most the
//! length of a loop that is. Each operation also tells the counter of every buffer it makes
//! and of every buffer it drops or hands over as its result, so the counter knows the most
//! limbs alive at once ([`Counter::peak_limbs`]), which the cost's `scratch_limbs` and
//! `result_limbs` bound.
//!
//! A cost function ends within a number of steps polylogarithmic in its arguments, for every
//! `u64` argument, and allocates nothing: the recursions of Karatsuba's method and of the text
//! meet few distinct lengths at each level and evaluate each once. Every operator in them
//! saturates or is checked, and a count above `u64::MAX` is `u64::MAX`.

pub mod bitwise;
pub mod div;
pub mod mul;
pub mod number;
pub mod pow;
pub mod radix;
pub mod shift;
pub mod text;

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

use crate::nat::Nat;

pub use bitwise::{Bitwise, as_int_n, as_n_bits, as_n_cost, as_uint_n, bitwise_bits, bitwise_cost};
pub use div::{div_bits, div_cost, rem_bits, rem_cost};
#[doc(hidden)]
pub use mul::{
    Method, karatsuba_mul_count, karatsuba_mul_count_with_steps, mul_cost_with_steps, mul_with,
    schoolbook_mul_count,
};
pub use mul::{mul_bits, mul_cost};
pub use number::{cmp_f64_cost, from_f64_cost, to_f64_cost};
pub use pow::{Power, pow_bits, pow_cost};
#[doc(hidden)]
pub use pow::{pow_bits_of, pow_cost_with_steps};
pub use radix::{from_radix_digits_bits, from_radix_digits_cost, to_radix_cost, to_radix_len};
#[doc(hidden)]
pub use radix::{from_radix_digits_cost_with_steps, to_radix_cost_with_steps};
pub use shift::{shift_bits, shift_cost};
#[doc(hidden)]
pub use shift::{shift_bits_of, shift_cost_of};
pub use text::{
    Scanned, literal_value, scan_literal, scan_string, scanned_value, string_to_bigint,
};

/// The operand length, in limbs, from which [`BigInt::mul`] multiplies by Karatsuba's method:
/// the smallest length `n` at which `karatsuba_mul_count(n, n)` is below
/// `schoolbook_mul_count(n, n)`, the limb operations each method performs (and the engine
/// charges as steps) for two operands of `n` limbs. The test
/// `the_karatsuba_threshold_is_where_its_count_falls_below_schoolbook` derives it from the two
/// count functions. The same length, counted in chunks of digits, is where the text of
/// [`radix`] is made by divide and conquer.
pub const KARATSUBA_THRESHOLD: u64 = 24;

/// A reservation of memory was refused: the length asked for is more than the address space
/// holds, or the allocator had no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alloc;

/// Why a division answered no quotient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Division {
    /// The divisor is zero (6.1.6.2.5 and .6, step 1: the engine throws a `RangeError`).
    ByZero,
    /// A reservation was refused.
    Alloc,
}

impl From<Alloc> for Division {
    fn from(_: Alloc) -> Division {
        Division::Alloc
    }
}

/// What an operation costs, as a function of its operands' lengths alone: an upper bound of
/// the limb operations it performs, of the limbs of its temporaries alive at once, and of the
/// limbs of its result; `scratch_limbs + result_limbs` bounds the most limbs the operation
/// holds at once ([`Counter::peak_limbs`]), and `result_limbs` bounds the room of the result
/// ([`BigInt::room`]). A buffer of bytes (the digits of a text) counts as limbs of 8 bytes,
/// rounded up. Each saturates at `u64::MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Cost {
    pub limb_ops: u64,
    pub scratch_limbs: u64,
    pub result_limbs: u64,
}

/// The limb operations an operation performed, added once per loop at its end; the times the
/// division corrected a digit by adding the divisor back; and the limbs of the buffers the
/// operation holds, told when each is made and when it is dropped or handed over as the
/// result, with the most of them alive at once. The caller makes one and reads it after; the
/// engine passes one and does not read it. It counts in every build, since the integration
/// tests are a crate of their own. After an operation answered [`Alloc`], the limbs it had told
/// stay counted, so `peak_limbs` of a counter used again is an upper bound; a caller that wants
/// the peak of one operation gives it a new counter.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Counter {
    limb_ops: u64,
    add_backs: u64,
    alive: u64,
    peak: u64,
}

impl Counter {
    pub fn new() -> Counter {
        Counter::default()
    }

    /// The limb operations counted so far.
    pub fn limb_ops(&self) -> u64 {
        self.limb_ops
    }

    /// The add-back steps of Knuth's algorithm D taken so far.
    pub fn add_backs(&self) -> u64 {
        self.add_backs
    }

    pub(crate) fn count(&mut self, ops: usize) {
        self.limb_ops = self.limb_ops.saturating_add(as_u64(ops));
    }

    /// The most limbs held at once so far, a result included until it was handed over.
    pub fn peak_limbs(&self) -> u64 {
        self.peak
    }

    pub(crate) fn add_back(&mut self) {
        self.add_backs = self.add_backs.saturating_add(1);
    }

    /// A buffer of `limbs` limbs was made.
    pub(crate) fn hold(&mut self, limbs: usize) {
        self.alive = self.alive.saturating_add(as_u64(limbs));
        self.peak = self.peak.max(self.alive);
    }

    /// A buffer of `limbs` limbs was dropped or handed over as the result.
    pub(crate) fn free(&mut self, limbs: usize) {
        self.alive = self.alive.saturating_sub(as_u64(limbs));
    }
}

/// `n` elements of `T::default()`: the room for `n` is reserved first, exactly, and refused as
/// [`Alloc`] when `n` elements are more than the address space holds or the allocator has no
/// room; the elements are then written inside that room, which allocates nothing more. Every
/// buffer of this module whose length an operand sets is made here.
#[doc(hidden)]
pub fn zeroed<T: Copy + Default>(n: u64) -> Result<Vec<T>, Alloc> {
    let n = usize::try_from(n).map_err(|_| Alloc)?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(n).map_err(|_| Alloc)?;
    buffer.resize(n, T::default());
    Ok(buffer)
}

/// `n` zero limbs, made by [`zeroed`].
#[doc(hidden)]
pub fn limbs_with_capacity(n: u64) -> Result<Vec<u64>, Alloc> {
    zeroed::<u64>(n)
}

/// A length as `u64` (a length of memory fits it on every target this crate builds for).
pub(crate) fn as_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// `limbs` zero limbs, for a length the code holds as `usize`.
pub(crate) fn limbs(n: usize) -> Result<Vec<u64>, Alloc> {
    zeroed::<u64>(as_u64(n))
}

/// `n` zero limbs, told to the counter as held.
pub(crate) fn held(n: usize, counter: &mut Counter) -> Result<Vec<u64>, Alloc> {
    let buffer = limbs(n)?;
    counter.hold(n);
    Ok(buffer)
}

/// The length of `limbs` without its zero limbs at the top.
pub(crate) fn trimmed_len(limbs: &[u64]) -> usize {
    limbs
        .iter()
        .rposition(|&limb| limb != 0)
        .map_or(0, |top| top + 1)
}

/// The slice without its zero limbs at the top.
pub(crate) fn trimmed(limbs: &[u64]) -> &[u64] {
    limbs.get(..trimmed_len(limbs)).unwrap_or_default()
}

/// A + b over the length of `a` (`b` no longer, read as zeros past its end), into `out` of the
/// same length; answers the carry out.
pub(crate) fn add_into(out: &mut [u64], a: &[u64], b: &[u64], counter: &mut Counter) -> bool {
    let mut carry = false;
    let mut b = b.iter();
    for (slot, &x) in out.iter_mut().zip(a) {
        let y = b.next().copied().unwrap_or(0);
        let (sum, c1) = x.overflowing_add(y);
        let (sum, c2) = sum.overflowing_add(u64::from(carry));
        *slot = sum;
        carry = c1 || c2;
    }
    counter.count(a.len().min(out.len()));
    carry
}

/// `a` + `b` in place over the length of `a` (`b` read as zeros past its end, and its limbs
/// past `a`'s end not read); answers the carry out.
pub(crate) fn add_assign(a: &mut [u64], b: &[u64], counter: &mut Counter) -> bool {
    let mut carry = false;
    let mut b = b.iter();
    for slot in a.iter_mut() {
        let y = b.next().copied().unwrap_or(0);
        let (sum, c1) = slot.overflowing_add(y);
        let (sum, c2) = sum.overflowing_add(u64::from(carry));
        *slot = sum;
        carry = c1 || c2;
    }
    counter.count(a.len());
    carry
}

/// `a` − `b` in place over the length of `a` (`b` read as zeros past its end); answers the
/// borrow out.
pub(crate) fn sub_assign(a: &mut [u64], b: &[u64], counter: &mut Counter) -> bool {
    let mut borrow = false;
    let mut b = b.iter();
    for slot in a.iter_mut() {
        let y = b.next().copied().unwrap_or(0);
        let (difference, b1) = slot.overflowing_sub(y);
        let (difference, b2) = difference.overflowing_sub(u64::from(borrow));
        *slot = difference;
        borrow = b1 || b2;
    }
    counter.count(a.len());
    borrow
}

/// The order of two magnitudes, trimmed.
pub(crate) fn cmp_limbs(a: &[u64], b: &[u64]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// The bit length of a trimmed magnitude.
pub(crate) fn bit_len_of(limbs: &[u64]) -> u64 {
    match limbs.last() {
        Some(top) => as_u64(limbs.len() - 1)
            .saturating_mul(64)
            .saturating_add(u64::from(64 - top.leading_zeros())),
        None => 0,
    }
}

/// An integer of any length: a sign and a magnitude. Zero is never negative.
pub struct BigInt {
    negative: bool,
    magnitude: Nat,
}

impl BigInt {
    /// 0n.
    pub fn zero() -> BigInt {
        BigInt {
            negative: false,
            magnitude: Nat { limbs: Vec::new() },
        }
    }

    /// The value of these limbs, least significant first, with the sign `negative`; zero limbs
    /// at the top are dropped, and a zero is not negative.
    pub fn from_limbs(limbs: &[u64], negative: bool) -> Result<BigInt, Alloc> {
        let limbs = trimmed(limbs);
        let mut copy = self::limbs(limbs.len())?;
        copy.copy_from_slice(limbs);
        Ok(BigInt::from_vec(copy, negative))
    }

    pub fn from_u64(value: u64) -> Result<BigInt, Alloc> {
        BigInt::from_limbs(&[value], false)
    }

    pub fn from_i64(value: i64) -> Result<BigInt, Alloc> {
        BigInt::from_limbs(&[value.unsigned_abs()], value < 0)
    }

    /// A copy whose [`room`](BigInt::room) is its number of limbs: 0 for zero (the room of
    /// `zeroed(0)`, which reserves nothing).
    pub fn try_clone(&self) -> Result<BigInt, Alloc> {
        BigInt::from_limbs(self.limbs(), self.negative)
    }

    /// The limbs the value's buffer has room for (its capacity): at least its number of
    /// limbs, and at most the `result_limbs` of the cost of the operation that made it.
    pub fn room(&self) -> u64 {
        as_u64(self.magnitude.limbs.capacity())
    }

    /// The BigInt of a buffer the module made: trimmed in place (its room is kept).
    pub(crate) fn from_vec(mut limbs: Vec<u64>, negative: bool) -> BigInt {
        limbs.truncate(trimmed_len(&limbs));
        let negative = negative && !limbs.is_empty();
        BigInt {
            negative,
            magnitude: Nat { limbs },
        }
    }

    /// The same magnitude with the sign `negative`; a zero stays not negative.
    pub(crate) fn with_sign(mut self, negative: bool) -> BigInt {
        self.negative = negative && !self.is_zero();
        self
    }

    /// The limbs of the magnitude, least significant first, with no zero limb at the top; none
    /// for zero.
    pub fn limbs(&self) -> &[u64] {
        &self.magnitude.limbs
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub fn is_zero(&self) -> bool {
        self.magnitude.limbs.is_empty()
    }

    /// The bit length of the magnitude: 0 for zero, otherwise the position of its highest set
    /// bit plus one.
    pub fn bit_len(&self) -> u64 {
        bit_len_of(self.limbs())
    }

    /// −self (`#sec-numeric-types-bigint-unaryMinus`): a copy with the other sign; −0n is 0n.
    pub fn neg(&self, counter: &mut Counter) -> Result<BigInt, Alloc> {
        let copy = BigInt::from_limbs(self.limbs(), !self.negative)?;
        let length = self.limbs().len();
        counter.hold(length);
        counter.count(length);
        counter.free(length);
        Ok(copy)
    }

    /// self + other (`#sec-numeric-types-bigint-add`).
    pub fn add(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        BigInt::signed_sum(self, other, other.negative, counter)
    }

    /// self − other (`#sec-numeric-types-bigint-subtract`): self + (−other).
    pub fn sub(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        BigInt::signed_sum(self, other, !other.negative, counter)
    }

    /// a + b with b's sign taken as `b_negative`: like signs add the magnitudes; opposite signs
    /// subtract the smaller from the larger and take the sign of the larger.
    fn signed_sum(
        a: &BigInt,
        b: &BigInt,
        b_negative: bool,
        counter: &mut Counter,
    ) -> Result<BigInt, Alloc> {
        let (x, y) = (a.limbs(), b.limbs());
        if a.negative == b_negative || y.is_empty() || x.is_empty() {
            let (long, short) = if x.len() >= y.len() { (x, y) } else { (y, x) };
            let negative = if x.is_empty() { b_negative } else { a.negative };
            let mut sum = held(long.len() + 1, counter)?;
            if a.negative == b_negative {
                let (body, top) = sum.split_at_mut(long.len());
                let carry = add_into(body, long, short, counter);
                if let Some(top) = top.first_mut() {
                    *top = u64::from(carry);
                }
            } else {
                // One of the two is zero: the sum is the other.
                if let Some(body) = sum.get_mut(..long.len()) {
                    body.copy_from_slice(long);
                }
                counter.count(long.len());
            }
            counter.free(sum.len());
            return Ok(BigInt::from_vec(sum, negative));
        }
        let (large, small, negative) = match cmp_limbs(x, y) {
            Ordering::Less => (y, x, b_negative),
            _ => (x, y, a.negative),
        };
        let mut difference = held(large.len(), counter)?;
        difference.copy_from_slice(large);
        let _ = sub_assign(&mut difference, small, counter);
        counter.free(difference.len());
        Ok(BigInt::from_vec(difference, negative))
    }
}

impl PartialEq for BigInt {
    fn eq(&self, other: &BigInt) -> bool {
        self.negative == other.negative && self.limbs() == other.limbs()
    }
}

impl Eq for BigInt {}

impl Ord for BigInt {
    /// The order of the values (`#sec-numeric-types-bigint-lessThan`).
    fn cmp(&self, other: &BigInt) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_limbs(self.limbs(), other.limbs()),
            (true, true) => cmp_limbs(other.limbs(), self.limbs()),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &BigInt) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BigInt")
            .field("negative", &self.negative)
            .field("limbs", &self.limbs())
            .finish()
    }
}

/// The cost of `neg` of `a` limbs: a copy.
pub fn neg_cost(a: u64) -> Cost {
    Cost {
        limb_ops: a,
        scratch_limbs: 0,
        result_limbs: a,
    }
}

/// The cost of `add` of operands of `a` and `b` limbs: one pass over the longer.
pub fn add_cost(a: u64, b: u64) -> Cost {
    let long = a.max(b);
    Cost {
        limb_ops: long,
        scratch_limbs: 0,
        result_limbs: long.saturating_add(1),
    }
}

/// The cost of `sub` of operands of `a` and `b` limbs: that of `add`.
pub fn sub_cost(a: u64, b: u64) -> Cost {
    add_cost(a, b)
}

/// The bounds of the bit length of a + b for operands of `a` and `b` bits, of like signs when
/// `same_sign` (zero counts as not negative): like signs `(max(a, b), max(a, b) + 1)`,
/// opposite signs `(0, max(a, b))`, as |a − b| is at most the larger of the two.
pub fn add_bits(a: u64, b: u64, same_sign: bool) -> (u64, u64) {
    let long = a.max(b);
    if same_sign {
        (long, long.saturating_add(1))
    } else {
        (0, long)
    }
}

/// The bounds of the bit length of a − b for operands of `a` and `b` bits whose signs are the
/// same when `same_sign`: those of a + (−b).
pub fn sub_bits(a: u64, b: u64, same_sign: bool) -> (u64, u64) {
    add_bits(a, b, !same_sign)
}
