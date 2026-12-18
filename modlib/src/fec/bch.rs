use super::{
    BlockCode, Gf2m, Uncorrectable,
    block::binary,
    cyclic::{Locator, factor},
};
use crate::ConfigError;

/// Narrow-sense primitive binary BCH. Roots α through α^(2t) determine
/// the generator and hence k. Shortening removes leading data zeros.
/// Each byte carries one bit, highest polynomial coefficient first.
///
/// ```
/// use modlib::fec::{Bch, BlockCode};
/// let code = Bch::bch_31_21().extended();
/// assert_eq!((code.n(), code.k()), (32, 21));
/// ```
#[derive(Clone, Debug)]
pub struct Bch {
    field: Gf2m,
    length: usize,
    generator: Vec<u8>,
    locator: Locator,
    syndromes: Vec<u16>,
    positions: Vec<usize>,
    extended: bool,
}

impl Bch {
    /// n is the shortened length before optional parity. Supports t up to 128.
    pub fn new(field: Gf2m, n: usize, t: usize) -> Result<Self, ConfigError> {
        let period = field.size() - 1;
        if !(1..=128).contains(&t) || n > period || 2 * t >= n {
            return Err(ConfigError("BCH dimensions"));
        }
        let mut used = vec![false; period];
        let mut poly = vec![1];
        // Close the root set under squaring to get binary coefficients.
        for start in 1..=2 * t {
            let mut j = start;
            while !used[j] {
                used[j] = true;
                poly.push(0);
                if poly.len() > n {
                    return Err(ConfigError("BCH parity length"));
                }
                factor(&field, &mut poly, field.alpha(j as i64));
                j = (j * 2) % period;
            }
        }
        Ok(Self {
            field,
            length: n,
            generator: poly.into_iter().map(|c| c as u8).collect(),
            locator: Locator::new(2 * t),
            syndromes: vec![0; 2 * t],
            positions: Vec::with_capacity(t),
            extended: false,
        })
    }

    /// Binary (31,21) double-error-correcting code, generator 0x769.
    pub fn bch_31_21() -> Self {
        Self::new(Gf2m::new(5, 0x25).expect("fixed field"), 31, 2).expect("fixed code")
    }

    /// Appends overall even parity, increasing the minimum distance by one.
    pub fn extended(mut self) -> Self {
        self.extended = true;
        self
    }

    fn calculate(&mut self, word: &[u8]) -> bool {
        for (i, s) in self.syndromes.iter_mut().enumerate() {
            let x = self.field.alpha(i as i64 + 1);
            *s = word[..self.length]
                .iter()
                .fold(0, |r, &b| self.field.product(r, x) ^ u16::from(b));
        }
        self.syndromes.iter().any(|&s| s != 0)
    }
}

impl BlockCode for Bch {
    fn n(&self) -> usize {
        self.length + usize::from(self.extended)
    }
    fn k(&self) -> usize {
        self.length + 1 - self.generator.len()
    }
    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable> {
        binary(data, self.k())?;
        if out.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        out.fill(0);
        out[..data.len()].copy_from_slice(data);
        for i in 0..data.len() {
            if out[i] == 1 {
                for (b, &g) in out[i..].iter_mut().zip(&self.generator) {
                    *b ^= g;
                }
            }
        }
        out[..data.len()].copy_from_slice(data);
        if self.extended {
            out[self.length] = out[..self.length].iter().fold(0, |a, b| a ^ b);
        }
        Ok(())
    }

    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        binary(word, self.n())?;
        self.positions.clear();
        if self.calculate(word) {
            self.locator.locate(
                &self.field,
                &self.syndromes,
                self.length,
                1,
                &mut self.positions,
            )?;
            for &i in &self.positions {
                word[i] ^= 1;
            }
            if self.calculate(word) {
                return Err(Uncorrectable::Capacity);
            }
        }
        let mut count = self.positions.len();
        if self.extended && word.iter().fold(0, |a, b| a ^ b) != 0 {
            if count == self.syndromes.len() / 2 {
                return Err(Uncorrectable::Capacity);
            }
            word[self.length] ^= 1;
            count += 1;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generator_and_shortening() -> Result<(), ConfigError> {
        let code = Bch::bch_31_21();
        let poly = code
            .generator
            .iter()
            .fold(0u16, |a, &b| a * 2 + u16::from(b));
        assert_eq!(poly, 0x769);
        assert!(code.encode_into(&[0; 21], &mut []).is_err());
        let f = Gf2m::new(5, 0x25)?;
        assert!(Bch::new(f.clone(), 32, 2).is_err());
        assert!(Bch::new(f.clone(), 8, 2).is_err());
        assert_eq!(Bch::new(f, 25, 2)?.k(), 15);
        Ok(())
    }
}
