//! The bitwise operations on the infinite two's complement of each operand
//! (`#sec-bigintbitwiseop`, `#sec-numeric-types-bigint-bitwiseAND`,
//! `#sec-numeric-types-bigint-bitwiseXOR`, `#sec-numeric-types-bigint-bitwiseOR`,
//! `#sec-numeric-types-bigint-bitwiseNOT`), and the arithmetic of `BigInt.asIntN` and
//! `BigInt.asUintN` (`#sec-bigint.asintn`, `#sec-bigint.asuintn`): the value modulo 2^bits, then
//! for `asIntN` less 2^bits when it is at least 2^(bits − 1).
//!
//! The two's complement of a negative value of magnitude m is !m + 1 limb by limb, with the
//! carry of the + 1 taken from one limb to the next, and all ones past m's limbs. Each operation
//! reads both operands that way in one pass, writes the result's two's complement and, for a
//! negative result, negates it back in the same pass; no complemented copy of an operand is
//! made. The result of two operands of a and b limbs fits max(a, b) + 1 limbs. `not` is the
//! exclusive or with −1, whose two's complement is all ones.

use super::{Alloc, BigInt, Cost, Counter, held};

/// A bitwise operation, for [`bitwise_bits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bitwise {
    And,
    Or,
    Xor,
    Not,
}

/// The limbs of an operand's two's complement, one after another, past its end too.
struct Twos<'a> {
    limbs: core::slice::Iter<'a, u64>,
    negative: bool,
    carry: bool,
}

impl<'a> Twos<'a> {
    fn new(limbs: &'a [u64], negative: bool) -> Twos<'a> {
        Twos {
            limbs: limbs.iter(),
            negative,
            carry: negative,
        }
    }

    /// −1: all ones (the complement of 0 with no carry).
    fn minus_one() -> Twos<'a> {
        Twos {
            limbs: [].iter(),
            negative: true,
            carry: false,
        }
    }

    fn next_limb(&mut self) -> u64 {
        let m = self.limbs.next().copied().unwrap_or(0);
        if !self.negative {
            return m;
        }
        let (limb, carry) = (!m).overflowing_add(u64::from(self.carry));
        self.carry = carry;
        limb
    }

    /// The sign limb: all ones for a negative operand.
    fn sign(&self) -> u64 {
        if self.negative { u64::MAX } else { 0 }
    }
}

/// x op y over `length` limbs of the two's complement, written as a magnitude and a sign.
fn combine(
    mut x: Twos<'_>,
    mut y: Twos<'_>,
    length: usize,
    op: fn(u64, u64) -> u64,
    counter: &mut Counter,
) -> Result<BigInt, Alloc> {
    let negative = op(x.sign(), y.sign()) != 0;
    let mut out = held(length, counter)?;
    let mut carry = true;
    for slot in out.iter_mut() {
        let limb = op(x.next_limb(), y.next_limb());
        *slot = if negative {
            let (magnitude, c) = (!limb).overflowing_add(u64::from(carry));
            carry = c;
            magnitude
        } else {
            limb
        };
    }
    counter.count(length);
    counter.free(length);
    Ok(BigInt::from_vec(out, negative))
}

impl BigInt {
    fn bitwise(
        &self,
        other: &BigInt,
        op: fn(u64, u64) -> u64,
        counter: &mut Counter,
    ) -> Result<BigInt, Alloc> {
        let (x, y) = (self.limbs(), other.limbs());
        let length = x.len().max(y.len()).checked_add(1).ok_or(Alloc)?;
        combine(
            Twos::new(x, self.is_negative()),
            Twos::new(y, other.is_negative()),
            length,
            op,
            counter,
        )
    }

    /// self & other (`#sec-numeric-types-bigint-bitwiseAND`).
    pub fn and(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        self.bitwise(other, |p, q| p & q, counter)
    }

    /// self | other (`#sec-numeric-types-bigint-bitwiseOR`).
    pub fn or(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        self.bitwise(other, |p, q| p | q, counter)
    }

    /// self ^ other (`#sec-numeric-types-bigint-bitwiseXOR`).
    pub fn xor(&self, other: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
        self.bitwise(other, |p, q| p ^ q, counter)
    }

    /// ~self = −self − 1 (`#sec-numeric-types-bigint-bitwiseNOT`).
    pub fn not(&self, counter: &mut Counter) -> Result<BigInt, Alloc> {
        let x = self.limbs();
        let length = x.len().checked_add(1).ok_or(Alloc)?;
        combine(
            Twos::new(x, self.is_negative()),
            Twos::minus_one(),
            length,
            |p, q| p ^ q,
            counter,
        )
    }
}

/// The bounds of the bit length of the result of `op` on operands of `a` and `b` bits with the
/// given signs (`b` and `b_negative` are not read for [`Bitwise::Not`]); m = max(a, b). A
/// negative operand of a bits has the two's complement 2^∞ − |x| with |x| < 2^a: every bit from
/// a up is 1.
///
/// No result lies outside its bounds. The lower bound is a bound to refuse by, the fewest bits
/// a result of these lengths can have, and not the result's length. Each bound is reached by
/// some pair of its key: the operation, the signs and the order of a and b
/// (`bitwise_bits_enclose_the_result`). "Exact" below means that both bounds are reached at
/// every pair of lengths (a, b); otherwise the words name the lengths where a bound is not
/// reached. `bitwise_bits_hold_for_every_pair_of_values_of_up_to_9_bits` checks these words
/// against every pair of values of up to 9 bits.
///
/// - `and`, both non-negative: a = b gives (a, a), as both have the bit a − 1 and the result is
///   at most the smaller; otherwise (0, min(a, b)). Exact.
/// - `and`, x ≥ 0 and y < 0 (and the other way round): the result lies between 0 and x, and
///   keeps every bit of x from b up, so a > b gives (a, a), exact, and a ≤ b gives (0, a),
///   exact but at a = b = 1 (1 & −1 = 1).
/// - `and`, both negative (m, m + 1): the result is at most the smaller (|r| ≥ max(|x|, |y|))
///   and at least −2^m. The upper bound is not reached where an operand is −1 (a or b is 1):
///   the result is then the other operand, of m bits.
/// - `or`, both non-negative (m, m), exact, as the result is at least the larger and below 2^m.
/// - `or`, one negative (1, the bits of the negative one), as the result lies between the
///   negative one and −1. Exact where the non-negative operand is not the shorter. Where it is
///   the shorter, the lower bound (the result −1) is reached only when the negative one has
///   one bit more: with fewer bits the shorter cannot fill the 0s below the negative one's
///   length in its two's complement.
/// - `or`, both negative (1, min(a, b)), exact, as the result lies between the larger and −1.
/// - `xor`, both non-negative: a = b gives (0, a − 1), as the bits a − 1 cancel; a ≠ b gives
///   (m, m), as the bit m − 1 of the longer stays. Exact.
/// - `xor`, both negative: the result is (|x| − 1) ^ (|y| − 1) ≥ 0, which is 0 only for |x| =
///   |y|. a = b gives (0, m), exact but at a = b = 1 (−1 ^ −1 = 0). a ≠ b gives (1, m), whose
///   lower bound is reached only for |a − b| = 1: from |a − b| ≥ 2 every result has at least
///   m − 1 bits.
/// - `xor`, x ≥ 0 and y < 0 (and the other way round): the result is −(((|y| − 1) ^ x) + 1).
///   For a > b, (|y| − 1) < 2^b ≤ 2^(a − 1) leaves the bit a − 1 of x, so |r| lies in
///   (2^(a − 1), 2^a]: (a, a + 1), exact. For a ≤ b, (1, m + 1): the lower bound is reached
///   only for b = a + 1 and for a = b ≥ 2, as for `or`; the upper bound is not reached for x =
///   0, whose result is y, of b bits.
/// - `not`: −x − 1, for x ≥ 0 (a, a + 1) and 1 bit for 0, for x < 0 (a − 1, a). Exact but at
///   a = 1, where the only value is 1 or −1: the result of 1 is −2, of a + 1 bits, and the
///   result of −1 is 0, of a − 1 bits.
pub fn bitwise_bits(op: Bitwise, a: u64, a_negative: bool, b: u64, b_negative: bool) -> (u64, u64) {
    let m = a.max(b);
    match op {
        Bitwise::Not if a_negative => (a.saturating_sub(1), a),
        Bitwise::Not if a == 0 => (1, 1),
        Bitwise::Not => (a, a.saturating_add(1)),
        Bitwise::And => match (a_negative, b_negative) {
            (false, false) if a == b => (a, a),
            (false, false) => (0, a.min(b)),
            (true, false) if b > a => (b, b),
            (true, false) => (0, b),
            (false, true) if a > b => (a, a),
            (false, true) => (0, a),
            (true, true) => (m, m.saturating_add(1)),
        },
        Bitwise::Or => match (a_negative, b_negative) {
            (false, false) => (m, m),
            (true, false) => (1, a),
            (false, true) => (1, b),
            (true, true) => (1, a.min(b)),
        },
        Bitwise::Xor => match (a_negative, b_negative) {
            (false, false) if a == b => (0, a.saturating_sub(1)),
            (false, false) => (m, m),
            (true, true) if a == b => (0, m),
            (true, true) => (1, m),
            (true, false) if b > a => (b, b.saturating_add(1)),
            (false, true) if a > b => (a, a.saturating_add(1)),
            _ => (1, m.saturating_add(1)),
        },
    }
}

/// The cost of `and`, `or` and `xor` of operands of `a` and `b` limbs, and of `not` of `a` limbs
/// (`b` = 0): one pass over max(a, b) + 1 limbs, the result's, and no scratch.
pub fn bitwise_cost(a: u64, b: u64) -> Cost {
    let length = a.max(b).saturating_add(1);
    Cost {
        limb_ops: length,
        scratch_limbs: 0,
        result_limbs: length,
    }
}

/// The limbs of `bits` bits, ⌈bits / 64⌉ (`div_ceil` does not overflow).
fn limbs_of_bits(bits: u64) -> u64 {
    bits.div_ceil(64)
}

/// `out` = its own low `bits` bits: the bits of its top limb above them cleared, for `out` of
/// ⌈bits / 64⌉ limbs.
fn mask_top(out: &mut [u64], bits: u64) {
    let r = bits % 64;
    if r != 0
        && let Some(top) = out.last_mut()
    {
        *top &= (1u64 << r) - 1;
    }
}

/// `BigInt.asUintN(bits, value)`'s arithmetic (`#sec-bigint.asuintn`): value modulo 2^bits. A
/// non-negative value keeps its low `bits` bits; a negative one gives the low `bits` bits of its
/// two's complement, ⌈bits / 64⌉ limbs whatever its length: `asUintN(200, −1n)` is 2^200 − 1.
/// The operation has no limit of its own: a caller with a limit compares the lower bound of
/// [`as_n_bits`] with it, and charges [`as_n_cost`], before it calls.
pub fn as_uint_n(bits: u64, value: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
    if bits == 0 || value.is_zero() {
        return Ok(BigInt::zero());
    }
    let x = value.limbs();
    let n = usize::try_from(limbs_of_bits(bits)).map_err(|_| Alloc)?;
    let length = if value.is_negative() {
        n
    } else {
        n.min(x.len())
    };
    let mut out = held(length, counter)?;
    let mut twos = Twos::new(x, value.is_negative());
    for slot in out.iter_mut() {
        *slot = twos.next_limb();
    }
    if length == n {
        mask_top(&mut out, bits);
    }
    counter.count(length);
    counter.free(length);
    Ok(BigInt::from_vec(out, false))
}

/// `BigInt.asIntN(bits, value)`'s arithmetic (`#sec-bigint.asintn`): value modulo 2^bits, less
/// 2^bits when that is at least 2^(bits − 1). A value of fewer bits than `bits` is itself and
/// is copied; otherwise the low `bits` bits of its two's complement are read, and negated when
/// their top bit is set.
pub fn as_int_n(bits: u64, value: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc> {
    if bits == 0 || value.is_zero() {
        return Ok(BigInt::zero());
    }
    let x = value.limbs();
    if value.bit_len() < bits {
        let mut copy = held(x.len(), counter)?;
        copy.copy_from_slice(x);
        counter.count(x.len());
        counter.free(copy.len());
        return Ok(BigInt::from_vec(copy, value.is_negative()));
    }
    // ⌈bits / 64⌉ ≤ the value's limbs here.
    let n = usize::try_from(limbs_of_bits(bits)).map_err(|_| Alloc)?;
    let mut out = held(n, counter)?;
    let mut twos = Twos::new(x, value.is_negative());
    for slot in out.iter_mut() {
        *slot = twos.next_limb();
    }
    mask_top(&mut out, bits);
    counter.count(n);
    let top_bit = (bits - 1) % 64;
    let negative = out.last().is_some_and(|top| (top >> top_bit) & 1 == 1);
    if negative {
        // 2^bits − w, the two's complement of w over `bits` bits.
        let mut carry = true;
        for slot in out.iter_mut() {
            let (magnitude, c) = (!*slot).overflowing_add(u64::from(carry));
            *slot = magnitude;
            carry = c;
        }
        mask_top(&mut out, bits);
        counter.count(n);
    }
    counter.free(n);
    Ok(BigInt::from_vec(out, negative))
}

/// The bounds of the bit length of `asIntN(bits, x)` (`signed`) or `asUintN(bits, x)` for x of
/// `value_bits` bits = a, of the given sign; 0 bits when `bits` or a is 0. With n = `bits`:
///
/// - `asIntN`: a < n gives x itself (a, a); a = n (1, n), as the result is not 0 and at least
///   −2^(n − 1); a > n (0, n).
/// - `asUintN` of x ≥ 0: a ≤ n (a, a); a > n (0, n).
/// - `asUintN` of x < 0: a < n (n, n), as 2^n − |x| > 2^(n − 1); a = n (1, n); a > n (0, n).
pub fn as_n_bits(bits: u64, value_bits: u64, negative: bool, signed: bool) -> (u64, u64) {
    let (n, a) = (bits, value_bits);
    if n == 0 || a == 0 {
        return (0, 0);
    }
    match (signed, negative) {
        (true, _) | (false, true) if a == n => (1, n),
        _ if a > n => (0, n),
        (true, _) | (false, false) => (a, a),
        (false, true) => (n, n),
    }
}

/// The cost of `as_int_n` (`signed`) or `as_uint_n` of `bits` bits of a value of `value_bits`
/// bits, of the given sign, with L = ⌈bits / 64⌉ and l the value's limbs: `asIntN` of a value
/// of fewer bits than `bits` copies it (l), otherwise reads L limbs and negates them (2·L
/// limb operations, L result limbs); `asUintN` of a non-negative value min(l, L), of a negative
/// one L. No scratch; nothing for 0 bits or a zero value.
pub fn as_n_cost(bits: u64, value_bits: u64, negative: bool, signed: bool) -> Cost {
    if bits == 0 || value_bits == 0 {
        return Cost::default();
    }
    let (n, l) = (limbs_of_bits(bits), limbs_of_bits(value_bits));
    let (limb_ops, result_limbs) = match (signed, negative) {
        (true, _) if value_bits < bits => (l, l),
        (true, _) => (n.saturating_mul(2), n),
        (false, false) => (n.min(l), n.min(l)),
        (false, true) => (n, n),
    };
    Cost {
        limb_ops,
        scratch_limbs: 0,
        result_limbs,
    }
}
