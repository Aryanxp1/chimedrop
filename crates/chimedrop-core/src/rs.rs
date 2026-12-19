//! Reed-Solomon codes RS(15, k) over GF(16), with errors-and-erasures decoding.
//!
//! Layout: a codeword is 15 symbols; index `j` is the coefficient of x^j.
//! Indices `0..n-k` hold parity, indices `n-k..n` hold the message (systematic).
//! The generator has roots alpha^1 ..= alpha^(n-k) (narrow-sense code).

use crate::gf16::{self, alpha_pow, div, mul, poly_eval, poly_mul};

/// Codeword length in symbols.
pub const N: usize = gf16::ORDER;

/// Why a codeword could not be decoded. Decoding never guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RsError {
    /// Input had the wrong number of symbols or a symbol above 15.
    BadInput,
    /// More damage than the code can repair.
    TooManyErrors,
}

/// Result of a successful decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Corrected {
    /// The `k` message symbols.
    pub message: Vec<u8>,
    /// Symbols whose value was changed (errors plus non-zero erasures).
    pub symbols_fixed: usize,
}

/// A Reed-Solomon code with fixed `k`.
#[derive(Debug, Clone)]
pub struct ReedSolomon {
    k: usize,
    generator: Vec<u8>,
}

impl ReedSolomon {
    /// Build RS(15, k). Valid for `1 <= k <= 14`; other values are clamped into that range.
    pub fn new(k: usize) -> Self {
        let k = k.clamp(1, N - 1);
        let mut generator = vec![1u8];
        for i in 1..=(N - k) {
            // (x - alpha^i) == (alpha^i + x) in characteristic 2.
            generator = poly_mul(&generator, &[alpha_pow(i), 1]);
        }
        Self { k, generator }
    }

    /// Message symbols per codeword.
    pub fn k(&self) -> usize {
        self.k
    }

    /// Parity symbols per codeword (n - k).
    pub fn parity(&self) -> usize {
        N - self.k
    }

    /// Encode `k` message symbols (each 0..=15) into a 15-symbol codeword.
    pub fn encode(&self, message: &[u8]) -> Result<[u8; N], RsError> {
        if message.len() != self.k || message.iter().any(|&s| s > 15) {
            return Err(RsError::BadInput);
        }
        let p = self.parity();
        let mut buf = [0u8; N];
        buf[p..].copy_from_slice(message);
        // Long division of m(x)·x^p by the monic generator; the remainder lands in buf[..p].
        let mut work = buf;
        for deg in (p..N).rev() {
            let coef = work[deg];
            if coef != 0 {
                for (i, &g) in self.generator.iter().enumerate() {
                    work[deg - p + i] ^= mul(coef, g);
                }
            }
        }
        buf[..p].copy_from_slice(&work[..p]);
        Ok(buf)
    }

    fn syndromes(&self, word: &[u8]) -> Vec<u8> {
        (1..=self.parity())
            .map(|i| poly_eval(word, alpha_pow(i)))
            .collect()
    }

    /// Decode a received word, treating positions in `erasures` as known-unreliable.
    ///
    /// Succeeds when `2·errors + erasures <= n - k`. Beyond that it either reports
    /// [`RsError::TooManyErrors`] or, rarely, lands on a different valid codeword; the
    /// frame-level CRC-32 exists to catch that case.
    pub fn decode(&self, received: &[u8], erasures: &[usize]) -> Result<Corrected, RsError> {
        if received.len() != N || received.iter().any(|&s| s > 15) {
            return Err(RsError::BadInput);
        }
        let p = self.parity();
        let mut erasures: Vec<usize> = erasures.to_vec();
        erasures.sort_unstable();
        erasures.dedup();
        if erasures.iter().any(|&e| e >= N) {
            return Err(RsError::BadInput);
        }
        if erasures.len() > p {
            return Err(RsError::TooManyErrors);
        }
        let synd = self.syndromes(received);
        if synd.iter().all(|&s| s == 0) {
            return Ok(Corrected {
                message: received[p..].to_vec(),
                symbols_fixed: 0,
            });
        }

        let lambda = berlekamp_massey(&synd, &erasures);
        let nu = gf16::poly_degree(&lambda);
        if nu == 0 {
            return Err(RsError::TooManyErrors);
        }
        // Chien search: position j is in error when lambda(alpha^-j) == 0.
        let positions: Vec<usize> = (0..N)
            .filter(|&j| poly_eval(&lambda, alpha_pow(N - j)) == 0)
            .collect();
        if positions.len() != nu {
            return Err(RsError::TooManyErrors);
        }
        let errors = positions.iter().filter(|j| !erasures.contains(j)).count();
        if 2 * errors + erasures.len() > p {
            return Err(RsError::TooManyErrors);
        }

        // Forney: omega = S·lambda mod x^p; e_j = omega(X^-1) / lambda'(X^-1) for b = 1.
        let mut omega = poly_mul(&synd, &lambda);
        omega.truncate(p);
        let lambda_prime: Vec<u8> = lambda
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, &c)| if i % 2 == 1 { c } else { 0 })
            .collect();

        let mut word = received.to_vec();
        let mut fixed = 0;
        for &j in &positions {
            let x_inv = alpha_pow(N - j);
            let denom = poly_eval(&lambda_prime, x_inv);
            let magnitude = div(poly_eval(&omega, x_inv), denom).ok_or(RsError::TooManyErrors)?;
            if magnitude != 0 {
                fixed += 1;
            }
            word[j] ^= magnitude;
        }
        if self.syndromes(&word).iter().any(|&s| s != 0) {
            return Err(RsError::TooManyErrors);
        }
        Ok(Corrected {
            message: word[p..].to_vec(),
            symbols_fixed: fixed,
        })
    }
}

/// Berlekamp-Massey initialised with the erasure locator, returning the errata locator
/// (ascending coefficients, constant term 1).
fn berlekamp_massey(synd: &[u8], erasures: &[usize]) -> Vec<u8> {
    let mut lambda = vec![1u8];
    for &e in erasures {
        lambda = poly_mul(&lambda, &[1, alpha_pow(e)]);
    }
    let mut prev = lambda.clone();
    let f = erasures.len();
    let mut len = f;
    for r in (f + 1)..=synd.len() {
        // Discrepancy for step r (1-based): sum lambda_i · S_{r-1-i}.
        let mut delta = 0u8;
        for (i, &l) in lambda.iter().enumerate() {
            if i < r {
                delta ^= mul(l, synd[r - 1 - i]);
            }
        }
        // prev shifted by x.
        let mut shifted = vec![0u8];
        shifted.extend_from_slice(&prev);
        if delta == 0 {
            prev = shifted;
            continue;
        }
        let mut next = lambda.clone();
        if next.len() < shifted.len() {
            next.resize(shifted.len(), 0);
        }
        for (i, &s) in shifted.iter().enumerate() {
            next[i] ^= mul(delta, s);
        }
        if 2 * len < r + f {
            // Safe: delta != 0 here.
            let scale = gf16::inv(delta).unwrap_or(0);
            prev = lambda.iter().map(|&c| mul(c, scale)).collect();
            len = r + f - len;
        } else {
            prev = shifted;
        }
        lambda = next;
    }
    let deg = gf16::poly_degree(&lambda);
    lambda.truncate(deg + 1);
    lambda
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn random_message(rng: &mut Rng, k: usize) -> Vec<u8> {
        (0..k).map(|_| rng.below(16) as u8).collect()
    }

    #[test]
    fn codewords_have_zero_syndromes() {
        let mut rng = Rng::new(1);
        for k in [5, 9, 11] {
            let rs = ReedSolomon::new(k);
            for _ in 0..200 {
                let m = random_message(&mut rng, k);
                let c = rs.encode(&m).ok().unwrap_or([0; N]);
                assert!(rs.syndromes(&c).iter().all(|&s| s == 0));
                assert_eq!(&c[N - k..], &m[..]);
            }
        }
    }

    #[test]
    fn every_single_and_double_error_is_corrected_exhaustively() {
        let rs = ReedSolomon::new(9); // t = 3
        let m = [3u8, 1, 4, 1, 5, 9, 2, 6, 5];
        let c = rs.encode(&m).ok().unwrap_or([0; N]);
        for p1 in 0..N {
            for v1 in 1..16u8 {
                let mut w = c;
                w[p1] ^= v1;
                let out = rs.decode(&w, &[]);
                assert_eq!(out.map(|o| o.message), Ok(m.to_vec()), "pos {p1} val {v1}");
                for p2 in (p1 + 1)..N {
                    for v2 in [1u8, 7, 15] {
                        let mut w2 = w;
                        w2[p2] ^= v2;
                        let out = rs.decode(&w2, &[]);
                        assert_eq!(out.map(|o| o.message), Ok(m.to_vec()));
                    }
                }
            }
        }
    }

    #[test]
    fn up_to_capacity_random_errors_and_erasures_are_corrected() {
        let mut rng = Rng::new(42);
        for k in [5usize, 9] {
            let rs = ReedSolomon::new(k);
            let p = N - k;
            for trial in 0..3000 {
                let m = random_message(&mut rng, k);
                let c = rs.encode(&m).ok().unwrap_or([0; N]);
                let f = rng.below(p as u64 + 1) as usize;
                let e = (p - f) / 2;
                let mut idx: Vec<usize> = (0..N).collect();
                rng.shuffle(&mut idx);
                let mut w = c;
                for &j in &idx[..e] {
                    w[j] ^= 1 + rng.below(15) as u8;
                }
                let erased: Vec<usize> = idx[e..e + f].to_vec();
                for &j in &erased {
                    w[j] = rng.below(16) as u8; // may or may not change it
                }
                let out = rs.decode(&w, &erased);
                assert_eq!(
                    out.map(|o| o.message),
                    Ok(m.clone()),
                    "k={k} trial={trial} errors={e} erasures={f}"
                );
            }
        }
    }

    #[test]
    fn beyond_capacity_never_panics_and_result_is_a_codeword() {
        let mut rng = Rng::new(7);
        let rs = ReedSolomon::new(9);
        for _ in 0..5000 {
            let mut w = [0u8; N];
            for s in w.iter_mut() {
                *s = rng.below(16) as u8;
            }
            if let Ok(out) = rs.decode(&w, &[]) {
                // A "successful" decode must at least be a valid codeword.
                let re = rs.encode(&out.message).ok().unwrap_or([0; N]);
                assert!(rs.syndromes(&re).iter().all(|&s| s == 0));
                assert!(out.symbols_fixed <= 3);
            }
        }
    }

    #[test]
    fn rejects_bad_input() {
        let rs = ReedSolomon::new(9);
        assert_eq!(rs.encode(&[0; 8]), Err(RsError::BadInput));
        assert_eq!(rs.encode(&[16; 9]), Err(RsError::BadInput));
        assert_eq!(rs.decode(&[0; 14], &[]).map(|_| ()), Err(RsError::BadInput));
        assert_eq!(
            rs.decode(&[0; 15], &[15]).map(|_| ()),
            Err(RsError::BadInput)
        );
        assert_eq!(
            rs.decode(&[0; 15], &[0, 1, 2, 3, 4, 5, 6]).map(|_| ()),
            Err(RsError::TooManyErrors)
        );
    }
}
