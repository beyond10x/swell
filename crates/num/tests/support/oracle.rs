//! An oracle of magnitudes on 32-bit digits for the BigInt tests, independent of `nat.rs`, of
//! `bigint/` and of the operands of `pairs.rs`: digits least significant first, trimmed, and
//! schoolbook arithmetic on `u64`.

use std::cmp::Ordering;

pub type Mag = Vec<u32>;

pub fn trim(mut m: Mag) -> Mag {
    while m.last() == Some(&0) {
        m.pop();
    }
    m
}

pub fn of_limbs(limbs: &[u64]) -> Mag {
    trim(
        limbs
            .iter()
            .flat_map(|&l| [l as u32, (l >> 32) as u32])
            .collect(),
    )
}

pub fn limbs(m: &[u32]) -> Vec<u64> {
    m.chunks(2)
        .map(|c| u64::from(c[0]) | (c.get(1).map_or(0, |&h| u64::from(h)) << 32))
        .collect()
}

pub fn cmp(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

pub fn add(a: &[u32], b: &[u32]) -> Mag {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry = 0u64;
    for i in 0..n {
        let s = u64::from(a.get(i).copied().unwrap_or(0))
            + u64::from(b.get(i).copied().unwrap_or(0))
            + carry;
        out.push(s as u32);
        carry = s >> 32;
    }
    out.push(carry as u32);
    trim(out)
}

pub fn sub(a: &[u32], b: &[u32]) -> Mag {
    assert_ne!(cmp(a, b), Ordering::Less, "oracle: a − b with a < b");
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    for (i, &x) in a.iter().enumerate() {
        let mut d = i64::from(x) - i64::from(b.get(i).copied().unwrap_or(0)) - borrow;
        borrow = 0;
        if d < 0 {
            d += 1 << 32;
            borrow = 1;
        }
        out.push(d as u32);
    }
    trim(out)
}

pub fn mul(a: &[u32], b: &[u32]) -> Mag {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u64;
        for (j, &y) in b.iter().enumerate() {
            let t = u64::from(x) * u64::from(y) + u64::from(out[i + j]) + carry;
            out[i + j] = t as u32;
            carry = t >> 32;
        }
        out[i + b.len()] = carry as u32;
    }
    trim(out)
}

pub fn mul_small_add(a: &[u32], m: u32, add: u32) -> Mag {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = u64::from(add);
    for &x in a {
        let t = u64::from(x) * u64::from(m) + carry;
        out.push(t as u32);
        carry = t >> 32;
    }
    out.push(carry as u32);
    trim(out)
}

pub fn shl_words(a: &[u32], words: usize) -> Mag {
    if a.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; words];
    out.extend_from_slice(a);
    out
}

pub fn bit_len(a: &[u32]) -> u64 {
    match a.last() {
        None => 0,
        Some(&top) => (a.len() as u64 - 1) * 32 + u64::from(32 - top.leading_zeros()),
    }
}

pub fn bit(a: &[u32], i: u64) -> bool {
    a.get((i / 32) as usize)
        .is_some_and(|&w| (w >> (i % 32)) & 1 == 1)
}

pub fn any_below(a: &[u32], n: u64) -> bool {
    let w = (n / 32) as usize;
    let b = (n % 32) as u32;
    a.iter().take(w).any(|&x| x != 0)
        || (b != 0 && a.get(w).is_some_and(|&x| x & ((1u32 << b) - 1) != 0))
}

pub fn shr(a: &[u32], s: u64) -> Mag {
    let w = (s / 32) as usize;
    let b = (s % 32) as u32;
    let mut out = Vec::new();
    for i in w..a.len() {
        let lo = a[i] >> b;
        let hi = if b == 0 {
            0
        } else {
            a.get(i + 1).map_or(0, |&h| h << (32 - b))
        };
        out.push(lo | hi);
    }
    trim(out)
}

pub fn pow2(k: u64) -> Mag {
    let mut m = vec![0u32; (k / 32) as usize + 1];
    *m.last_mut().unwrap() = 1 << (k % 32);
    m
}

/// The Number nearest to ±a, ties to even: the top 53 bits, the half bit and the bits
/// below it, then the power of two by doubling (∞ once it overflows).
pub fn to_f64(negative: bool, a: &[u32]) -> f64 {
    let length = bit_len(a);
    let magnitude = if length <= 53 {
        limbs(a).first().copied().unwrap_or(0) as f64
    } else {
        let shift = length - 53;
        let mut s = limbs(&shr(a, shift)).first().copied().unwrap_or(0);
        if bit(a, shift - 1) && (any_below(a, shift - 1) || s & 1 == 1) {
            s += 1;
        }
        let mut f = s as f64;
        for _ in 0..shift {
            f *= 2.0;
            if f.is_infinite() {
                break;
            }
        }
        f
    };
    if negative { -magnitude } else { magnitude }
}

/// The value of digits in `radix`, most significant first, by groups that fit a digit.
pub fn from_digits(radix: u32, digits: &[u8]) -> Mag {
    let mut g = 0;
    let mut p = 1u64;
    while p * u64::from(radix) <= u64::from(u32::MAX) {
        p *= u64::from(radix);
        g += 1;
    }
    let mut m = Vec::new();
    for chunk in digits.chunks(g) {
        let (mut value, mut mult) = (0u32, 1u32);
        for &d in chunk {
            assert!(u32::from(d) < radix);
            value = value * radix + u32::from(d);
            mult *= radix;
        }
        m = mul_small_add(&m, mult, value);
    }
    m
}
