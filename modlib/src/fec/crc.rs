use super::{BlockCode, Uncorrectable, block::binary};
use crate::ConfigError;

/// Single-error correction by CRC syndrome on a fixed-length binary word.
/// Uses MSB-first polynomial division with zero initialization, no final
/// XOR and no masked parity. Multiple-bit errors can mimic a single error.
///
/// ```
/// use modlib::fec::{BlockCode, Crc};
/// let code = Crc::ads_b();
/// assert_eq!((code.n(), code.k()), (112, 88));
/// ```
#[derive(Clone, Debug)]
pub struct Crc {
    generator: u64,
    width: usize,
    positions: Vec<u64>,
}

impl Crc {
    /// Total word length including parity, and polynomial including its
    /// leading term. Supports degrees 1 through 32 and up to 65536 bits.
    pub fn new(n: usize, generator: u64) -> Result<Self, ConfigError> {
        if generator < 3 || generator & 1 == 0 || generator >= 1 << 33 {
            return Err(ConfigError("CRC generator"));
        }
        let width = generator.ilog2() as usize;
        if n <= width || n > 65536 {
            return Err(ConfigError("CRC word length"));
        }
        let mut code = Self {
            generator,
            width,
            positions: vec![0; n],
        };
        let mut remainder = 1;
        for i in (0..n).rev() {
            code.positions[i] = remainder;
            remainder = code.advance(remainder);
        }
        Ok(code)
    }
    /// 112-bit ADS-B with plain parity, generator 0x1FFF409.
    pub fn ads_b() -> Self {
        Self::new(112, 0x1fff409).expect("fixed dimensions")
    }
    fn advance(&self, r: u64) -> u64 {
        let shifted = r << 1;
        if shifted >> self.width == 1 {
            shifted ^ self.generator
        } else {
            shifted
        }
    }
    fn syndrome(&self, bits: &[u8]) -> u64 {
        bits.iter()
            .zip(&self.positions)
            .filter(|&(b, _)| *b == 1)
            .fold(0, |acc, (_, x)| acc ^ x)
    }
}

impl BlockCode for Crc {
    fn n(&self) -> usize {
        self.positions.len()
    }
    fn k(&self) -> usize {
        self.n() - self.width
    }
    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable> {
        binary(data, self.k())?;
        if out.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        out[..self.k()].copy_from_slice(data);
        let parity = self.syndrome(data);
        for (i, p) in out[self.k()..].iter_mut().enumerate() {
            *p = ((parity >> (self.width - 1 - i)) & 1) as u8;
        }
        Ok(())
    }
    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        binary(word, self.n())?;
        let s = self.syndrome(word);
        if s == 0 {
            return Ok(0);
        }
        let mut hits = self.positions.iter().enumerate().filter(|&(_, v)| *v == s);
        let (i, _) = hits.next().ok_or(Uncorrectable::Capacity)?;
        if hits.next().is_some() {
            return Err(Uncorrectable::Ambiguous);
        }
        word[i] ^= 1;
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_syndromes_are_rejected() -> Result<(), ConfigError> {
        assert!(Crc::new(32, 0).is_err());
        assert!(Crc::new(1, 7).is_err());
        assert!(Crc::new(8, 3)?.encode_into(&[0; 7], &mut []).is_err());
        assert_eq!(
            Crc::new(4, 3)?.decode(&[0, 0, 1, 0]),
            Err(Uncorrectable::Ambiguous)
        );
        Ok(())
    }
}
