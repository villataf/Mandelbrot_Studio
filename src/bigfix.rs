//! Fixed-point numbers with far more digits than 64-bit floating point, for the centre of
//! very deep zooms and for the reference orbit of the perturbation method.
//!
//! A [`Big`] is a two's complement fixed-point number of [`LIMBS`] 64-bit words, least
//! significant first: the last word is the (signed) integer part, the others the fraction
//! (704 bits, about 212 decimal digits).

/// Words in a [`Big`].
pub const LIMBS: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Big(pub [u64; LIMBS]);

const TWO64: f64 = 18_446_744_073_709_551_616.0;

impl Big {
    pub const ZERO: Big = Big([0; LIMBS]);

    pub fn is_neg(&self) -> bool {
        (self.0[LIMBS - 1] as i64) < 0
    }

    pub fn neg(&self) -> Big {
        let mut out = [0u64; LIMBS];
        let mut carry = 1u64;
        for i in 0..LIMBS {
            let (v, c) = (!self.0[i]).overflowing_add(carry);
            out[i] = v;
            carry = c as u64;
        }
        Big(out)
    }

    pub fn abs(&self) -> Big {
        if self.is_neg() {
            self.neg()
        } else {
            *self
        }
    }

    pub fn add(&self, o: &Big) -> Big {
        let mut out = [0u64; LIMBS];
        let mut carry = 0u64;
        for i in 0..LIMBS {
            let (a, c1) = self.0[i].overflowing_add(o.0[i]);
            let (b, c2) = a.overflowing_add(carry);
            out[i] = b;
            carry = (c1 | c2) as u64;
        }
        Big(out)
    }

    pub fn sub(&self, o: &Big) -> Big {
        self.add(&o.neg())
    }

    /// The nearest representable value (fractions below 2⁻⁷⁰⁴ are dropped).
    pub fn from_f64(v: f64) -> Big {
        if !v.is_finite() || v == 0.0 {
            return Big::ZERO;
        }
        let a = v.abs().min(9.0e18);
        let int = a.floor();
        let mut frac = a - int;
        let mut out = [0u64; LIMBS];
        out[LIMBS - 1] = int as u64;
        for i in (0..LIMBS - 1).rev() {
            if frac == 0.0 {
                break;
            }
            frac *= TWO64;
            let limb = frac.floor();
            out[i] = limb as u64;
            frac -= limb;
        }
        let b = Big(out);
        if v < 0.0 {
            b.neg()
        } else {
            b
        }
    }

    pub fn to_f64(&self) -> f64 {
        if self.is_neg() {
            return -self.neg().to_f64();
        }
        let mut v = self.0[LIMBS - 1] as f64;
        let mut scale = 1.0 / TWO64;
        for i in (0..LIMBS - 1).rev() {
            v += self.0[i] as f64 * scale;
            scale /= TWO64;
        }
        v
    }

    /// Read a decimal number such as `-0.7436438870371587`, `1.5e-30` or `-1,25`.
    pub fn parse(s: &str) -> Option<Big> {
        let cleaned: String = s
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '_')
            .map(|c| if c == ',' { '.' } else { c })
            .collect();
        let (neg, body) = match cleaned.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
        };
        let (mantissa, exp) = match body.find(['e', 'E']) {
            Some(i) => (&body[..i], body[i + 1..].parse::<i32>().ok()?),
            None => (body, 0),
        };
        let (ip, fp) = match mantissa.find('.') {
            Some(i) => (&mantissa[..i], &mantissa[i + 1..]),
            None => (mantissa, ""),
        };
        if (ip.is_empty() && fp.is_empty())
            || !ip.chars().all(|c| c.is_ascii_digit())
            || !fp.chars().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        // All digits, with the position of the decimal point moved by the exponent.
        let digits: Vec<u8> = ip.bytes().chain(fp.bytes()).map(|b| b - b'0').collect();
        let point = ip.len() as i64 + exp as i64;
        if point > 19 {
            return None;
        }
        let mut int: u64 = 0;
        for i in 0..point.max(0) as usize {
            int = int.checked_mul(10)?.checked_add(*digits.get(i).unwrap_or(&0) as u64)?;
        }
        // Fraction digits, from the last to the first: f = (d + f) / 10.
        let mut frac = [0u64; LIMBS];
        let first_frac = point.max(0) as usize;
        let leading_zeros = (-point).max(0) as usize;
        let frac_digits: Vec<u8> = std::iter::repeat_n(0u8, leading_zeros)
            .chain(digits.iter().skip(first_frac).copied())
            .take(260)
            .collect();
        for &d in frac_digits.iter().rev() {
            // frac = (frac + d) / 10, with d sitting in the integer place.
            let mut rem: u128 = d as u128;
            for i in (0..LIMBS - 1).rev() {
                let cur = (rem << 64) | frac[i] as u128;
                frac[i] = (cur / 10) as u64;
                rem = cur % 10;
            }
        }
        frac[LIMBS - 1] = int;
        let b = Big(frac);
        Some(if neg { b.neg() } else { b })
    }

    /// The value with `digits` decimals, rounded.
    pub fn to_decimal(&self, digits: usize) -> String {
        let digits = digits.min(230);
        let neg = self.is_neg();
        // Round: add half a unit in the last place shown.
        let half = Big::parse(&format!("0.{}5", "0".repeat(digits))).unwrap_or(Big::ZERO);
        let a = self.abs().add(&half);
        let mut s = String::new();
        if neg && a != half {
            s.push('-');
        }
        s.push_str(&a.0[LIMBS - 1].to_string());
        if digits > 0 {
            s.push('.');
            let mut frac = a.0;
            frac[LIMBS - 1] = 0;
            for _ in 0..digits {
                let mut carry: u128 = 0;
                for limb in frac.iter_mut().take(LIMBS - 1) {
                    let cur = *limb as u128 * 10 + carry;
                    *limb = cur as u64;
                    carry = cur >> 64;
                }
                s.push(char::from(b'0' + carry as u8));
            }
        }
        if s == "-0" || s.starts_with("-0.") && s[1..].bytes().all(|b| b == b'0' || b == b'.') {
            s.remove(0);
        }
        s
    }
}

/// A working number for the reference orbit: the top `k` words of a [`Big`] (one integer
/// word and `k − 1` fraction words), so shallow zooms don't pay for digits they don't need.
#[derive(Clone, Copy)]
pub struct Num {
    w: [u64; LIMBS],
    k: usize,
}

impl Num {
    pub fn from_big(b: &Big, k: usize) -> Num {
        let k = k.clamp(2, LIMBS);
        let mut w = [0u64; LIMBS];
        w[..k].copy_from_slice(&b.0[LIMBS - k..]);
        Num { w, k }
    }

    pub fn zero(k: usize) -> Num {
        Num { w: [0; LIMBS], k: k.clamp(2, LIMBS) }
    }

    fn is_neg(&self) -> bool {
        (self.w[self.k - 1] as i64) < 0
    }

    fn neg(&self) -> Num {
        let mut out = *self;
        let mut carry = 1u64;
        for i in 0..self.k {
            let (v, c) = (!self.w[i]).overflowing_add(carry);
            out.w[i] = v;
            carry = c as u64;
        }
        out
    }

    pub fn add(&self, o: &Num) -> Num {
        let mut out = *self;
        let mut carry = 0u64;
        for i in 0..self.k {
            let (a, c1) = self.w[i].overflowing_add(o.w[i]);
            let (b, c2) = a.overflowing_add(carry);
            out.w[i] = b;
            carry = (c1 | c2) as u64;
        }
        out
    }

    pub fn sub(&self, o: &Num) -> Num {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Num) -> Num {
        let k = self.k;
        let neg = self.is_neg() != o.is_neg();
        let a = if self.is_neg() { self.neg() } else { *self };
        let b = if o.is_neg() { o.neg() } else { *o };
        let mut prod = [0u64; 2 * LIMBS];
        for i in 0..k {
            if a.w[i] == 0 {
                continue;
            }
            let mut carry: u128 = 0;
            for j in 0..k {
                let cur = a.w[i] as u128 * b.w[j] as u128 + prod[i + j] as u128 + carry;
                prod[i + j] = cur as u64;
                carry = cur >> 64;
            }
            let mut idx = i + k;
            while carry != 0 && idx < 2 * k {
                let cur = prod[idx] as u128 + carry;
                prod[idx] = cur as u64;
                carry = cur >> 64;
                idx += 1;
            }
        }
        let mut out = Num { w: [0; LIMBS], k };
        out.w[..k].copy_from_slice(&prod[k - 1..2 * k - 1]);
        if neg {
            out.neg()
        } else {
            out
        }
    }

    pub fn to_f64(&self) -> f64 {
        if self.is_neg() {
            return -self.neg().to_f64();
        }
        let k = self.k;
        let mut v = self.w[k - 1] as f64;
        let mut scale = 1.0 / TWO64;
        for i in (0..k - 1).rev() {
            v += self.w[i] as f64 * scale;
            scale /= TWO64;
        }
        v
    }
}

/// Words needed for a reference orbit whose pixels are `pixel` apart: enough fraction bits
/// for the pixel size plus 64 bits of margin.
pub fn limbs_for(pixel: f64) -> usize {
    let bits = (-pixel.max(1e-300).log2()).max(0.0) + 64.0;
    (1 + (bits / 64.0).ceil() as usize).clamp(2, LIMBS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f64_round_trip_and_arithmetic() {
        for v in [0.0, 1.5, -0.743_643_887_037_158_7, 3.999_999, -2.0, 1e-30, -7.25e-100] {
            assert_eq!(Big::from_f64(v).to_f64(), v, "{v}");
        }
        let a = Big::from_f64(-0.75);
        let b = Big::from_f64(0.25);
        assert_eq!(a.add(&b).to_f64(), -0.5);
        assert_eq!(a.sub(&b).to_f64(), -1.0);
        // A step far below what f64 can add to -0.75 survives.
        let tiny = Big::from_f64(1e-60);
        let c = a.add(&tiny);
        assert_ne!(c, a);
        assert_eq!(c.sub(&a).to_f64(), 1e-60);
    }

    #[test]
    fn decimal_text() {
        let s = "-0.743643887037158704752191506114774";
        let b = Big::parse(s).unwrap();
        assert_eq!(b.to_decimal(33), s);
        assert_eq!(Big::parse("1,5e-3").unwrap().to_decimal(4), "0.0015");
        assert_eq!(Big::parse("2").unwrap().to_decimal(2), "2.00");
        assert_eq!(Big::parse("-0.0000001").unwrap().to_decimal(3), "0.000");
        assert!(Big::parse("abc").is_none());
        assert!((Big::parse("-1.25").unwrap().to_f64() + 1.25).abs() < 1e-15);
    }

    #[test]
    fn multiplication() {
        for k in [2, 3, 6, LIMBS] {
            let a = Num::from_big(&Big::from_f64(-1.5), k);
            let b = Num::from_big(&Big::from_f64(0.75), k);
            assert_eq!(a.mul(&b).to_f64(), -1.125);
            assert_eq!(a.mul(&a).to_f64(), 2.25);
            assert_eq!(a.add(&b).to_f64(), -0.75);
        }
        // (1 + 2⁻¹⁰⁰)² = 1 + 2⁻⁹⁹ + …: the tiny part must survive at 3 words.
        let mut big = Big::from_f64(1.0);
        big.0[LIMBS - 3] = 1 << 28; // 2^-100
        let n = Num::from_big(&big, 3);
        let sq = n.mul(&n).sub(&Num::from_big(&Big::from_f64(1.0), 3));
        assert!((sq.to_f64() / 2f64.powi(-99) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn limb_count() {
        assert_eq!(limbs_for(1e-3), 3);
        assert!(limbs_for(1e-100) >= 7);
        assert_eq!(limbs_for(1e-300), LIMBS);
    }
}
