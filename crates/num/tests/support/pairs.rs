//! The deterministic operands of the tests of `swell_num::bigint`: Knuth's 64-bit linear
//! congruential generator with a fixed seed (multiplier 6364136223846793005, increment
//! 1442695040888963407, modulus 2^64, the generator `tests/parse.rs` inlines), and from it
//! operands of given limb lengths with both signs and zero, and their `i128` values where they
//! fit.
//!
//! Written for `tests/bigint.rs`; `story:swell-num-bigint-powers-shifts-and-bits` reads it too.
//! A test file loads it with `#[path = "support/pairs.rs"] mod pairs;`.

#![cfg(test)]
#![allow(dead_code)]

use swell_num::bigint::BigInt;

/// The generator: each call of [`Lcg::next`] steps the state once and answers it.
pub struct Lcg(u64);

impl Lcg {
    pub fn new(seed: u64) -> Lcg {
        Lcg(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    /// A value from 0 to `n` − 1 (`n` > 0), from the high bits of the state.
    pub fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 11) % n
    }

    /// A length from `low` to `high`, both included.
    pub fn length(&mut self, low: usize, high: usize) -> usize {
        low + self.below((high - low + 1) as u64) as usize
    }

    pub fn coin(&mut self) -> bool {
        self.next() >> 63 == 1
    }
}

/// The BigInt of these limbs, least significant first, and sign.
pub fn from_limbs(limbs: &[u64], negative: bool) -> BigInt {
    BigInt::from_limbs(limbs, negative).unwrap()
}

/// An operand of exactly `limbs` limbs (its top limb is not 0) and the given sign; zero for 0
/// limbs.
pub fn operand(lcg: &mut Lcg, limbs: usize, negative: bool) -> BigInt {
    let mut digits: Vec<u64> = (0..limbs).map(|_| lcg.next()).collect();
    if let Some(top) = digits.last_mut()
        && *top == 0
    {
        *top = 1;
    }
    from_limbs(&digits, negative)
}

/// A pair of operands of `a` and `b` limbs, each sign drawn.
pub fn pair(lcg: &mut Lcg, a: usize, b: usize) -> (BigInt, BigInt) {
    let (sa, sb) = (lcg.coin(), lcg.coin());
    (operand(lcg, a, sa), operand(lcg, b, sb))
}

/// The value of an `i128` as a BigInt.
pub fn from_i128(value: i128) -> BigInt {
    let magnitude = value.unsigned_abs();
    from_limbs(&[magnitude as u64, (magnitude >> 64) as u64], value < 0)
}

/// The value of `x` as an `i128`, when it fits.
pub fn to_i128(x: &BigInt) -> Option<i128> {
    let limbs = x.limbs();
    if limbs.len() > 2 {
        return None;
    }
    let magnitude = limbs
        .iter()
        .rev()
        .fold(0u128, |sum, &limb| (sum << 64) | u128::from(limb));
    if x.is_negative() {
        0i128.checked_sub_unsigned(magnitude)
    } else {
        i128::try_from(magnitude).ok()
    }
}

/// `count` pairs of `i128` values and their BigInts, both signs and zero: each value has a
/// bit length drawn from 0 to 126 (one in sixteen is zero), so that sums, differences,
/// products and quotients fit an `i128` for many of them, and every eighth pair holds a value
/// at a limb edge (±(2^64 − 1), ±2^64, −2^63, ±(2^127 − 1), −2^127).
pub fn i128_pairs(seed: u64, count: usize) -> Vec<(BigInt, BigInt, i128, i128)> {
    const EDGES: [i128; 9] = [
        u64::MAX as i128,
        -(u64::MAX as i128),
        1i128 << 64,
        -(1i128 << 64),
        -(1i128 << 63),
        i64::MAX as i128,
        i128::MAX,
        -i128::MAX,
        i128::MIN,
    ];
    let mut lcg = Lcg::new(seed);
    let value = |lcg: &mut Lcg, i: usize| -> i128 {
        if i % 8 == 7 {
            return EDGES[lcg.below(EDGES.len() as u64) as usize];
        }
        if lcg.below(16) == 0 {
            return 0;
        }
        let bits = lcg.below(127) as u32;
        let raw = (u128::from(lcg.next()) << 64) | u128::from(lcg.next());
        let magnitude = (if bits == 0 { 0 } else { raw >> (128 - bits) }) as i128;
        if lcg.coin() { -magnitude } else { magnitude }
    };
    (0..count)
        .map(|i| {
            let x = value(&mut lcg, i);
            let y = value(&mut lcg, i / 2);
            (from_i128(x), from_i128(y), x, y)
        })
        .collect()
}
