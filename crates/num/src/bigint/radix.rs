//! The text of a BigInt in a radix from 2 to 36 (`#sec-numeric-types-bigint-tostring`: the
//! digits `0` to `9` and `a` to `z`, no leading zero, a `-` before a negative value) and the
//! value of a run of digits, the reverse.
//!
//! Both work in chunks of k digits, k the largest exponent with radix^k below 2^64 (`big`, 19
//! digits for radix 10): a value of c chunks is below big^c and so fits c limbs. Below
//! [`KARATSUBA_THRESHOLD`] chunks the text is made by repeated division by big, and the value
//! by repeated multiplication by big and addition of the next chunk. From that length both
//! divide and conquer over the powers P_i = big^(2^i), each held in 2^i limbs: a value of c
//! chunks is cut at its low 2^i chunks, 2^i the largest power of two with 2^(i+1) ≤ c, about
//! half of it; the text divides by P_i and writes the quotient's chunks and the remainder's,
//! the latter padded with zeros to its 2^i chunks; the value multiplies the high part's value
//! by P_i and adds the low part's. The digits are read in their order, most significant
//! first, so a reader takes them from any source one at a time and keeps no copy of them.
//!
//! The text writes each chunk's k digits in its place in a buffer as long as the upper bound
//! of [`to_radix_len`], and moves them to its front past the leading zeros at the end. A
//! digit written or moved counts as one operation, as a limb of a loop does.
//!
//! The cost functions follow the same cuts. The low part of a cut is a power of two of chunks
//! that holds as many limbs (or digits) as it can, and so are both parts of its own cut: the
//! cost of such a part depends on its power alone and is evaluated once for each power. The
//! high parts form one chain, one link a cut, and the power of the cut falls by at least one
//! every two links. So the cost of c chunks evaluates a number of cuts linear in the bit
//! length of c, each with one cost of a product.

use alloc::vec::Vec;

use super::div::div_rem_limbs;
use super::mul::{by_length, mul_into, product};
use super::{
    Alloc, BigInt, Cost, Counter, KARATSUBA_THRESHOLD, add_assign, as_u64, held,
    mul_cost_with_steps, trimmed, zeroed,
};

const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// The chunk of a radix (taken from 2 to 36): the digits k in it, big = radix^k, and the bit
/// length of big.
pub(crate) fn chunk(radix: u32) -> (usize, u64, u32) {
    let r = u64::from(radix.clamp(2, 36));
    let (mut k, mut big) = (0usize, 1u64);
    while let Some(next) = big.checked_mul(r) {
        big = next;
        k = k.saturating_add(1);
    }
    (k, big, u64::BITS.saturating_sub(big.leading_zeros()))
}

fn threshold() -> usize {
    usize::try_from(KARATSUBA_THRESHOLD).unwrap_or(usize::MAX)
}

/// The chunks of the text of a magnitude of `n` limbs: big ≥ 2^(bits − 1), so big^c > the
/// magnitude once (bits − 1)·c ≥ 64·n. Exact: 64·n passes no `u128`.
fn chunks_exact(n: u64, bits: u32) -> u128 {
    u128::from(n)
        .saturating_mul(64)
        .div_ceil(u128::from(bits.saturating_sub(1).max(1)))
}

/// [`chunks_exact`], and `u64::MAX` where it passes `u64`.
fn chunks_for(n: u64, bits: u32) -> u64 {
    saturated(chunks_exact(n, bits))
}

/// A count as `u64`: `u64::MAX` where it passes `u64`, the exact value below.
fn saturated(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The length of the text of a value of `limbs` limbs, at most, exact in `u128`: the digits of
/// its chunks and a sign; 1 for zero.
fn text_len(limbs: u64, radix: u32) -> u128 {
    if limbs == 0 {
        return 1;
    }
    let (k, _, bits) = chunk(radix);
    chunks_exact(limbs, bits)
        .saturating_mul(u128::from(as_u64(k)))
        .saturating_add(1)
}

/// The index i of the power a value of `c` chunks is cut by: the largest with 2^(i+1) ≤ c.
fn level_of(c: u64) -> u32 {
    (u64::BITS.saturating_sub(1))
        .saturating_sub(c.max(2).leading_zeros())
        .saturating_sub(1)
}

fn level(c: usize) -> u32 {
    level_of(as_u64(c))
}

/// 2^i, and `u64::MAX` from i = 64.
fn pow2(i: u32) -> u64 {
    1u64.checked_shl(i).unwrap_or(u64::MAX)
}

/// The limbs P_0 to P_top occupy: P_i at 2^i − 1, in 2^i limbs.
fn powers_limbs(top: u32) -> u64 {
    pow2(top.saturating_add(1)).saturating_sub(1)
}

fn powers_len(top: u32) -> usize {
    usize::try_from(powers_limbs(top)).unwrap_or(usize::MAX)
}

/// P_0 = big to P_top, each the square of the one before, told to the counter as held.
fn powers(big: u64, top: u32, counter: &mut Counter) -> Result<Vec<u64>, Alloc> {
    let mut buffer = held(powers_len(top), counter)?;
    if let Some(first) = buffer.first_mut() {
        *first = big;
    }
    for j in 0..top {
        let (below, above) = buffer.split_at_mut((1 << (j + 1)) - 1);
        let (Some(source), Some(target)) =
            (below.get((1 << j) - 1..), above.get_mut(..1 << (j + 1)))
        else {
            break;
        };
        mul_into(target, source, source, by_length(1 << j, 1 << j), counter)?;
    }
    Ok(buffer)
}

/// P_i, in its 2^i limbs.
fn power(powers: &[u64], i: u32) -> &[u64] {
    powers
        .get((1 << i) - 1..(1 << (i + 1)) - 1)
        .unwrap_or_default()
}

/// The radix's digits of a value at the places of a chunk, least significant last.
fn write_chunk(field: &mut [u8], mut value: u64, radix: u64) {
    for slot in field.iter_mut().rev() {
        *slot = DIGITS
            .get((value % radix) as usize)
            .copied()
            .unwrap_or(b'0');
        value /= radix;
    }
}

struct Text<'a> {
    k: usize,
    big: u64,
    radix: u64,
    powers: &'a [u64],
}

impl Text<'_> {
    /// The digits of x, below big^c, into `out` of c·k digits, padded with zeros.
    fn write(
        &self,
        x: &[u64],
        c: usize,
        out: &mut [u8],
        counter: &mut Counter,
    ) -> Result<(), Alloc> {
        if c < threshold() {
            return self.write_small(x, c, out, counter);
        }
        let i = level(c);
        let low = 1usize << i;
        let high = c - low;
        let (quotient, remainder) = div_rem_limbs(x, trimmed(power(self.powers, i)), counter)?;
        // The quotient is below big^high, so its limbs from `high` up are 0.
        let kept = quotient.get(..quotient.len().min(high)).unwrap_or_default();
        let (high_out, low_out) = out.split_at_mut((high * self.k).min(out.len()));
        self.write(kept, high, high_out, counter)?;
        self.write(&remainder, low, low_out, counter)?;
        counter.free(quotient.len() + remainder.len());
        Ok(())
    }

    /// The digits of x, below big^c, by c divisions by big: after j of them the value is below
    /// big^(c − j), so it fits c − j limbs.
    fn write_small(
        &self,
        x: &[u64],
        c: usize,
        out: &mut [u8],
        counter: &mut Counter,
    ) -> Result<(), Alloc> {
        let mut rest = held(x.len(), counter)?;
        rest.copy_from_slice(x);
        counter.count(x.len());
        for j in 0..c {
            let width = rest.len().min(c - j);
            let Some(live) = rest.get_mut(..width) else {
                break;
            };
            let value = div_by_limb_in_place(live, self.big, counter);
            let place = (c - 1 - j) * self.k;
            if let Some(field) = out.get_mut(place..place + self.k) {
                write_chunk(field, value, self.radix);
            }
            counter.count(self.k);
        }
        counter.free(rest.len());
        Ok(())
    }
}

/// x / d in place, answering x mod d.
fn div_by_limb_in_place(x: &mut [u64], d: u64, counter: &mut Counter) -> u64 {
    let divisor = u128::from(d.max(1));
    let mut remainder = 0u128;
    for slot in x.iter_mut().rev() {
        let current = (remainder << 64) | u128::from(*slot);
        *slot = (current / divisor) as u64;
        remainder = current % divisor;
    }
    counter.count(x.len());
    remainder as u64
}

impl BigInt {
    /// The text of the value in `radix` (taken from 2 to 36), as ASCII: a `-` for a negative
    /// value, then the digits, most significant first, with no leading zero; `0` for zero
    /// (`#sec-numeric-types-bigint-tostring`). The text's buffer, `to_radix_len` bytes, is the
    /// result: its room is kept.
    pub fn to_radix(&self, radix: u32, counter: &mut Counter) -> Result<Vec<u8>, Alloc> {
        let x = self.limbs();
        let (k, big, bits) = chunk(radix);
        if x.is_empty() {
            let mut text = zeroed::<u8>(1)?;
            counter.hold(1);
            if let Some(slot) = text.first_mut() {
                *slot = b'0';
            }
            counter.count(1);
            counter.free(1);
            return Ok(text);
        }
        let c = usize::try_from(chunks_for(as_u64(x.len()), bits)).map_err(|_| Alloc)?;
        let length = c
            .checked_mul(k)
            .and_then(|digits| digits.checked_add(1))
            .ok_or(Alloc)?;
        let mut text = zeroed::<u8>(as_u64(length))?;
        // A byte buffer counts as limbs of 8 bytes, rounded up.
        let text_limbs = length.div_ceil(8);
        counter.hold(text_limbs);
        let powers = if c < threshold() {
            Vec::new()
        } else {
            powers(big, level(c), counter)?
        };
        let writer = Text {
            k,
            big,
            radix: u64::from(radix.clamp(2, 36)),
            powers: &powers,
        };
        if let Some(digits) = text.get_mut(1..) {
            writer.write(x, c, digits, counter)?;
        }
        counter.free(powers.len());
        drop(powers);
        // The first digit that is not 0; x is not 0, so there is one.
        let first = text
            .iter()
            .skip(1)
            .position(|&digit| digit != b'0')
            .map_or(length - 1, |p| p + 1);
        let start = if self.is_negative() {
            if let Some(slot) = text.get_mut(first - 1) {
                *slot = b'-';
            }
            first - 1
        } else {
            first
        };
        let kept = length - start;
        text.copy_within(start.., 0);
        counter.count(kept);
        text.truncate(kept);
        counter.free(text_limbs);
        Ok(text)
    }

    /// The value of `digits` in `radix` (taken from 2 to 36), most significant first, each a
    /// value from 0 to 35 (a value at or above the radix is taken as radix − 1): no sign, no
    /// separator, no prefix; zero for none. Literals and `StringToBigInt` read their digits
    /// the same way, from their text ([`super::scanned_value`]).
    pub fn from_radix_digits(
        radix: u32,
        digits: &[u8],
        counter: &mut Counter,
    ) -> Result<BigInt, Alloc> {
        read_digits(radix, digits.len(), &mut digits.iter().copied(), counter)
    }
}

/// The value of the next `n` digits of `digits` in `radix`, as [`BigInt::from_radix_digits`]
/// reads them; a source that ends early is read as zeros after its end.
pub(crate) fn read_digits<I: Iterator<Item = u8>>(
    radix: u32,
    n: usize,
    digits: &mut I,
    counter: &mut Counter,
) -> Result<BigInt, Alloc> {
    let radix = radix.clamp(2, 36);
    let (k, big, _) = chunk(radix);
    if n == 0 {
        return Ok(BigInt::zero());
    }
    let c = n.div_ceil(k.max(1));
    let mut value = held(c, counter)?;
    let reader = Reader {
        k,
        big,
        radix: u8::try_from(radix).unwrap_or(36),
    };
    if c < threshold() {
        reader.horner(n, digits, &mut value, counter);
    } else {
        let powers = powers(big, level(c), counter)?;
        reader.read(n, digits, &powers, &mut value, counter)?;
        counter.free(powers.len());
    }
    counter.free(value.len());
    Ok(BigInt::from_vec(value, false))
}

struct Reader {
    k: usize,
    big: u64,
    radix: u8,
}

impl Reader {
    /// `out` (of ⌈n / k⌉ limbs) = the value of the next `n` digits, chunk by chunk from the
    /// most significant: out × big + chunk, over the limbs written so far, one more each time.
    fn horner<I: Iterator<Item = u8>>(
        &self,
        n: usize,
        digits: &mut I,
        out: &mut [u64],
        counter: &mut Counter,
    ) {
        let c = out.len();
        let first = n.saturating_sub(c.saturating_sub(1) * self.k);
        for written in 0..c {
            let width = if written == 0 { first } else { self.k };
            let value = (0..width).fold(0u64, |value, _| {
                let digit = digits.next().unwrap_or(0).min(self.radix - 1);
                value * u64::from(self.radix) + u64::from(digit)
            });
            counter.count(width);
            let Some((live, rest)) = out.split_at_mut_checked(written) else {
                break;
            };
            let mut carry = u128::from(value);
            for slot in live.iter_mut() {
                let sum = u128::from(*slot) * u128::from(self.big) + carry;
                *slot = sum as u64;
                carry = sum >> 64;
            }
            counter.count(live.len());
            if let Some(slot) = rest.first_mut() {
                *slot = carry as u64;
            }
        }
    }

    /// `out` (of c = ⌈n / k⌉ limbs) = the value of the next `n` digits, by divide and conquer
    /// from [`KARATSUBA_THRESHOLD`] chunks: the high part's digits come first.
    fn read<I: Iterator<Item = u8>>(
        &self,
        n: usize,
        digits: &mut I,
        powers: &[u64],
        out: &mut [u64],
        counter: &mut Counter,
    ) -> Result<(), Alloc> {
        let c = out.len();
        if c < threshold() {
            self.horner(n, digits, out, counter);
            return Ok(());
        }
        let i = level(c);
        let low = 1usize << i;
        let high = c - low;
        let low_digits = low * self.k;
        let mut high_value = held(high, counter)?;
        self.read(
            n.saturating_sub(low_digits),
            digits,
            powers,
            &mut high_value,
            counter,
        )?;
        let mut low_value = held(low, counter)?;
        self.read(low_digits, digits, powers, &mut low_value, counter)?;
        mul_into(
            out,
            &high_value,
            power(powers, i),
            by_length(high, low),
            counter,
        )?;
        let _ = add_assign(out, &low_value, counter);
        counter.free(high + low);
        Ok(())
    }
}

/// n(n + 1)/2, saturating.
fn triangle(n: u64) -> u64 {
    if n.checked_rem(2) == Some(0) {
        n.checked_div(2)
            .unwrap_or(0)
            .saturating_mul(n.saturating_add(1))
    } else {
        // n odd: (n + 1)/2 = ⌊n/2⌋ + 1, which passes no `u64`.
        n.saturating_mul(n.checked_div(2).unwrap_or(0).saturating_add(1))
    }
}

/// Σ min(w, t) for t from 1 to c.
fn sum_of_widths(w: u64, c: u64) -> u64 {
    if w >= c {
        triangle(c)
    } else {
        triangle(w).saturating_add(c.saturating_sub(w).saturating_mul(w))
    }
}

/// The limb operations and the scratch limbs of P_0 to P_top: squares of 2^j limbs into the
/// buffer of the powers.
fn powers_cost(top: u32, steps: &mut u64) -> (u64, u64) {
    let mut ops = 0u64;
    let mut scratch = 0u64;
    for j in 0..top {
        let side = pow2(j);
        let (count, square) = product(side, side, false, steps);
        ops = ops.saturating_add(count);
        scratch = scratch.max(square);
    }
    (ops, powers_limbs(top).saturating_add(scratch))
}

/// The bounds of the limbs of P_i, trimmed: at most 2^i (P_i < 2^(64·2^i)), at least
/// ⌈((bits − 1)·2^i + 1) / 64⌉ (P_i ≥ 2^((bits − 1)·2^i)).
fn power_limbs(i: u32, bits: u32) -> (u64, u64) {
    // From i = 64 both pass `u64`: P_i ≥ 2^(58·2^64).
    if i >= u64::BITS {
        return (u64::MAX, u64::MAX);
    }
    let high = pow2(i);
    // In `u128`, where (bits − 1)·2^i + 1 is exact.
    let low = u128::from(bits.saturating_sub(1))
        .saturating_mul(u128::from(high))
        .saturating_add(1)
        .div_ceil(64);
    (saturated(low).clamp(1, high), high)
}

/// The most limb operations of a division of `w` limbs by a divisor of n limbs, n from `low`
/// to `high`: w for n = 1 or n > w; otherwise w + 2n + 2n(w − n + 1) with every add-back, a
/// function of n largest at ⌊w/2⌋ + 1.
fn division_ops(w: u64, low: u64, high: u64) -> u64 {
    let f = |n: u64| -> u64 {
        let digits = w.saturating_sub(n).saturating_add(1);
        w.saturating_add(n.saturating_mul(2))
            .saturating_add(digits.saturating_mul(n).saturating_mul(2))
    };
    let (a, b) = (low.max(2), high.min(w));
    if a > b {
        return w;
    }
    let vertex = w.checked_div(2).unwrap_or(0).saturating_add(1);
    let candidates = [
        vertex.clamp(a, b),
        vertex.saturating_add(1).clamp(a, b),
        a,
        b,
    ];
    candidates.iter().map(|&n| f(n)).fold(w, u64::max)
}

/// The index of a power of two of chunks whose part holds as many limbs (or digits) as it can,
/// whose cost the tables keep.
fn full_power(c: u64, full: bool) -> Option<usize> {
    if full && c.is_power_of_two() {
        usize::try_from(c.trailing_zeros()).ok()
    } else {
        None
    }
}

struct TextCost<'s> {
    k: u64,
    bits: u32,
    /// The cost of writing 2^j chunks of a value of 2^j limbs, by j.
    full: [Option<(u64, u64)>; 64],
    steps: &'s mut u64,
}

impl TextCost<'_> {
    /// The limb operations and scratch limbs of `write` for c chunks of a value of at most w
    /// limbs. On the chain of high parts w ≥ ρ·c − 1, ρ = (bits − 1)/64: at the top w = n and
    /// c = ⌈n/ρ⌉, and a cut leaves the high part w − n_low + 1 limbs with n_low ≤ ρ·2^i + 1, so
    /// w ≥ ρ·(c − 2^i) − 1 again. As c ≥ 2^(i+1) and ρ ≥ 57/64, w ≥ 2^i: the low part, of
    /// min(w, 2^i) limbs, is full, and so are both parts of a full one.
    fn write(&mut self, c: u64, w: u64) -> (u64, u64) {
        *self.steps = self.steps.saturating_add(1);
        if c < KARATSUBA_THRESHOLD {
            let ops = w
                .saturating_add(sum_of_widths(w, c))
                .saturating_add(c.saturating_mul(self.k));
            return (ops, w);
        }
        let full = full_power(c, c == w);
        if let Some(known) = full.and_then(|j| self.full.get(j).copied().flatten()) {
            return known;
        }
        let i = level_of(c);
        let low = pow2(i);
        let high = c.saturating_sub(low);
        let (n_low, n_high) = power_limbs(i, self.bits);
        let divide = division_ops(w, n_low, n_high);
        let quotient = if w >= n_low {
            w.saturating_sub(n_low).saturating_add(1).min(high)
        } else {
            0
        };
        let remainder = w.min(n_high);
        let (high_ops, high_scratch) = self.write(high, quotient);
        let (low_ops, low_scratch) = self.write(low, remainder);
        let ops = divide.saturating_add(high_ops).saturating_add(low_ops);
        // The division's own temporaries, then its quotient and remainder (w + 1 limbs at most)
        // alive while each half is written.
        let in_division = w.saturating_mul(2).saturating_add(2).saturating_add(n_high);
        let scratch = in_division.max(
            w.saturating_add(1)
                .saturating_add(high_scratch.max(low_scratch)),
        );
        if let Some(slot) = full.and_then(|j| self.full.get_mut(j)) {
            *slot = Some((ops, scratch));
        }
        (ops, scratch)
    }
}

/// The length of the text `to_radix` makes of a value of `limbs` limbs, at most: the digits
/// of ⌈64·limbs / (bits − 1)⌉ chunks and a sign; 1 for zero; `u64::MAX` where that passes
/// `u64` (from about 2^58 limbs on), never a finite length below it.
pub fn to_radix_len(limbs: u64, radix: u32) -> u64 {
    saturated(text_len(limbs, radix))
}

/// The cost of `to_radix` of a value of `limbs` limbs; `result_limbs` is the text's length
/// in limbs of 8 bytes. Where the text's chunks pass `u64`, each of the three is `u64::MAX`:
/// the text alone is longer.
pub fn to_radix_cost(limbs: u64, radix: u32) -> Cost {
    to_radix_cost_with_steps(limbs, radix, &mut 0)
}

/// [`to_radix_cost`], adding to `steps` the steps it evaluated.
#[doc(hidden)]
pub fn to_radix_cost_with_steps(limbs: u64, radix: u32, steps: &mut u64) -> Cost {
    let length = to_radix_len(limbs, radix);
    let result_limbs = saturated(text_len(limbs, radix).div_ceil(8));
    if limbs == 0 {
        return Cost {
            limb_ops: 1,
            scratch_limbs: 0,
            result_limbs,
        };
    }
    let (k, _, bits) = chunk(radix);
    // Past `u64` chunks the text has more than 2^64·k digits, its buffer more than 2^64 limbs,
    // and the powers that cut it at least 2^64 − 1 limbs: every count reaches `u64::MAX`.
    let Ok(c) = u64::try_from(chunks_exact(limbs, bits)) else {
        return Cost {
            limb_ops: u64::MAX,
            scratch_limbs: u64::MAX,
            result_limbs: u64::MAX,
        };
    };
    let (powers_ops, powers_scratch, powers_held) = if c < KARATSUBA_THRESHOLD {
        (0, 0, 0)
    } else {
        let top = level_of(c);
        let (ops, scratch) = powers_cost(top, steps);
        (ops, scratch, powers_limbs(top))
    };
    let (write_ops, write_scratch) = TextCost {
        k: as_u64(k),
        bits,
        full: [None; 64],
        steps,
    }
    .write(c, limbs);
    Cost {
        limb_ops: powers_ops.saturating_add(write_ops).saturating_add(length),
        scratch_limbs: powers_scratch.max(powers_held.saturating_add(write_scratch)),
        result_limbs,
    }
}

struct ReadCost<'s> {
    k: u64,
    /// The cost of reading 2^j chunks of k digits each, by j.
    full: [Option<(u64, u64)>; 64],
    steps: &'s mut u64,
}

impl ReadCost<'_> {
    /// The limb operations and scratch limbs of `read` of w digits in c chunks. The low part
    /// of a cut is 2^i chunks of k digits each, full, and so are both parts of a full one.
    fn read(&mut self, c: u64, w: u64) -> (u64, u64) {
        *self.steps = self.steps.saturating_add(1);
        if c < KARATSUBA_THRESHOLD {
            return (w.saturating_add(triangle(c.saturating_sub(1))), 0);
        }
        let full = full_power(c, w == c.saturating_mul(self.k));
        if let Some(known) = full.and_then(|j| self.full.get(j).copied().flatten()) {
            return known;
        }
        let i = level_of(c);
        let low = pow2(i);
        let high = c.saturating_sub(low);
        let low_digits = low.saturating_mul(self.k);
        let (high_ops, high_scratch) = self.read(high, w.saturating_sub(low_digits));
        let (low_ops, low_scratch) = self.read(low, low_digits);
        let product = mul_cost_with_steps(high, low, self.steps);
        let ops = high_ops
            .saturating_add(low_ops)
            .saturating_add(product.limb_ops)
            .saturating_add(c);
        // The high part's value while it is read, then both parts' (c limbs) while the low
        // part is read and while they are multiplied.
        let scratch = high
            .saturating_add(high_scratch)
            .max(c.saturating_add(low_scratch))
            .max(c.saturating_add(product.scratch_limbs));
        if let Some(slot) = full.and_then(|j| self.full.get_mut(j)) {
            *slot = Some((ops, scratch));
        }
        (ops, scratch)
    }
}

/// The cost of `from_radix_digits` of `digits` digits in `radix`, which is also the cost of
/// the value of a scanned text of that many significant digits ([`super::scanned_value`]).
pub fn from_radix_digits_cost(digits: u64, radix: u32) -> Cost {
    from_radix_digits_cost_with_steps(digits, radix, &mut 0)
}

/// [`from_radix_digits_cost`], adding to `steps` the steps it evaluated.
#[doc(hidden)]
pub fn from_radix_digits_cost_with_steps(digits: u64, radix: u32, steps: &mut u64) -> Cost {
    if digits == 0 {
        return Cost::default();
    }
    let (k, _, _) = chunk(radix);
    let k = as_u64(k).max(1);
    let c = digits.div_ceil(k);
    let (powers_ops, powers_scratch, powers_held) = if c < KARATSUBA_THRESHOLD {
        (0, 0, 0)
    } else {
        let top = level_of(c);
        let (ops, scratch) = powers_cost(top, steps);
        (ops, scratch, powers_limbs(top))
    };
    let (read_ops, read_scratch) = ReadCost {
        k,
        full: [None; 64],
        steps,
    }
    .read(c, digits);
    Cost {
        limb_ops: powers_ops.saturating_add(read_ops),
        scratch_limbs: powers_scratch.max(powers_held.saturating_add(read_scratch)),
        result_limbs: c,
    }
}

/// The bounds of the bit length of the value of `digits` digits in `radix` whose first digit
/// is not 0: at least (c − 1)·(bits − 1) + (f − 1)·⌊log2 radix⌋ + 1 for c chunks of which the
/// first has f digits (big ≥ 2^(bits − 1), the first chunk ≥ radix^(f − 1)), at most
/// digits·⌈log2 radix⌉ and 64·c.
pub fn from_radix_digits_bits(digits: u64, radix: u32) -> (u64, u64) {
    if digits == 0 {
        return (0, 0);
    }
    let radix = radix.clamp(2, 36);
    let (k, _, bits) = chunk(radix);
    let k = as_u64(k).max(1);
    let c = digits.div_ceil(k);
    let first = digits.saturating_sub(c.saturating_sub(1).saturating_mul(k));
    let floor_log = u64::from(
        u32::BITS
            .saturating_sub(1)
            .saturating_sub(radix.leading_zeros()),
    );
    let ceil_log = u64::from(u32::BITS.saturating_sub(radix.saturating_sub(1).leading_zeros()));
    let lower = c
        .saturating_sub(1)
        .saturating_mul(u64::from(bits.saturating_sub(1)))
        .saturating_add(first.saturating_sub(1).saturating_mul(floor_log))
        .saturating_add(1);
    let upper = digits.saturating_mul(ceil_log).min(c.saturating_mul(64));
    (lower, upper)
}
