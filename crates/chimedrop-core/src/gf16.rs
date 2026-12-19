//! Arithmetic in GF(2^4) with primitive polynomial x^4 + x + 1 and generator alpha = 2.
//!
//! Every element fits in 4 bits, so one element is exactly one ChimeDrop tone.

/// Number of non-zero field elements (the multiplicative group order).
pub const ORDER: usize = 15;
const PRIMITIVE: u8 = 0b1_0011;

const fn build_tables() -> ([u8; 2 * ORDER], [u8; 16]) {
    let mut exp = [0u8; 2 * ORDER];
    let mut log = [0u8; 16];
    let mut x: u8 = 1;
    let mut i = 0;
    while i < ORDER {
        exp[i] = x;
        exp[i + ORDER] = x;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x10 != 0 {
            x ^= PRIMITIVE;
        }
        i += 1;
    }
    (exp, log)
}

const TABLES: ([u8; 2 * ORDER], [u8; 16]) = build_tables();
const EXP: [u8; 2 * ORDER] = TABLES.0;
const LOG: [u8; 16] = TABLES.1;

/// alpha^power, for any power (reduced mod 15).
pub fn alpha_pow(power: usize) -> u8 {
    EXP[power % ORDER]
}

/// Discrete log of a non-zero element; `None` for zero.
pub fn log(a: u8) -> Option<usize> {
    if a == 0 || a > 15 {
        None
    } else {
        Some(LOG[a as usize] as usize)
    }
}

/// Field multiplication.
pub fn mul(a: u8, b: u8) -> u8 {
    match (log(a), log(b)) {
        (Some(la), Some(lb)) => EXP[la + lb],
        _ => 0,
    }
}

/// Multiplicative inverse; `None` for zero.
pub fn inv(a: u8) -> Option<u8> {
    log(a).map(|la| EXP[(ORDER - la) % ORDER])
}

/// Field division `a / b`; `None` when `b` is zero.
pub fn div(a: u8, b: u8) -> Option<u8> {
    inv(b).map(|ib| mul(a, ib))
}

/// Evaluate a polynomial with ascending coefficients (`p[i]` is the coefficient of x^i).
pub fn poly_eval(p: &[u8], x: u8) -> u8 {
    p.iter().rev().fold(0u8, |acc, &c| mul(acc, x) ^ c)
}

/// Multiply two polynomials with ascending coefficients.
pub fn poly_mul(a: &[u8], b: &[u8]) -> Vec<u8> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u8; a.len() + b.len() - 1];
    for (i, &ai) in a.iter().enumerate() {
        if ai == 0 {
            continue;
        }
        for (j, &bj) in b.iter().enumerate() {
            out[i + j] ^= mul(ai, bj);
        }
    }
    out
}

/// Degree of a polynomial, ignoring trailing zero coefficients. Zero polynomial has degree 0.
pub fn poly_degree(p: &[u8]) -> usize {
    p.iter().rposition(|&c| c != 0).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_generates_every_nonzero_element() {
        let mut seen = [false; 16];
        for i in 0..ORDER {
            seen[alpha_pow(i) as usize] = true;
        }
        assert!(!seen[0]);
        assert!(seen[1..].iter().all(|&s| s));
    }

    #[test]
    fn field_axioms_hold_exhaustively() {
        for a in 0..16u8 {
            assert_eq!(mul(a, 1), a);
            assert_eq!(mul(a, 0), 0);
            if a != 0 {
                let ia = inv(a);
                assert_eq!(ia.map(|x| mul(a, x)), Some(1), "inverse of {a}");
            }
            for b in 0..16u8 {
                assert_eq!(mul(a, b), mul(b, a));
                for c in 0..16u8 {
                    assert_eq!(mul(mul(a, b), c), mul(a, mul(b, c)));
                    assert_eq!(mul(a, b ^ c), mul(a, b) ^ mul(a, c));
                }
            }
        }
        assert_eq!(inv(0), None);
        assert_eq!(div(3, 0), None);
    }

    #[test]
    fn poly_eval_matches_manual_expansion() {
        // p(x) = 1 + 2x + 3x^2 at x = 4
        let x = 4u8;
        let manual = 1 ^ mul(2, x) ^ mul(3, mul(x, x));
        assert_eq!(poly_eval(&[1, 2, 3], x), manual);
    }
}
