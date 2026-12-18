use std::fmt;

/// Decoded payload and the number of changed channel symbols.
///
/// ```
/// use modlib::fec::{BlockCode, Hamming};
/// let mut code = Hamming::new(7, 4, false)?;
/// let word = code.encode(&[1, 0, 0, 1])?;
/// assert_eq!(code.decode(&word)?.errors_fixed, 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Corrected<T> {
    /// Information symbols without parity.
    pub data: T,
    /// Number of changed bits for binary codes or changed bytes for byte codes.
    pub errors_fixed: usize,
}

/// Failure to validate input or recover a codeword.
///
/// ```
/// use modlib::fec::{BlockCode, Hamming, Uncorrectable};
/// let mut code = Hamming::new(8, 4, true)?;
/// assert_eq!(code.decode(&[]), Err(Uncorrectable::Length));
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Uncorrectable {
    /// Incomplete or oversized word.
    Length,
    /// Invalid symbol or erasure position.
    Value,
    /// No candidate satisfying the decoder's checks.
    Capacity,
    /// Several candidates have the same metric.
    Ambiguous,
}

impl fmt::Display for Uncorrectable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Length => "invalid codeword length",
            Self::Value => "invalid channel symbol or position",
            Self::Capacity => "codeword could not be corrected",
            Self::Ambiguous => "ambiguous decoding",
        })
    }
}
impl std::error::Error for Uncorrectable {}

/// Systematic codes transmit k data symbols followed by n−k checks.
/// Beyond the designed correction radius a different valid word may
/// be closer. Use an independent integrity check for such channels.
///
/// ```
/// use modlib::fec::{BlockCode, Hamming};
/// let mut c = Hamming::new(8, 4, true)?;
/// let mut word = c.encode(&[0, 1, 0, 1])?;
/// word[2] ^= 1;
/// assert_eq!(c.decode(&word)?.data, [0, 1, 0, 1]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait BlockCode {
    /// Number of information symbols.
    fn k(&self) -> usize;
    /// Transmitted word length.
    fn n(&self) -> usize;
    /// Writes a complete codeword into a buffer of exactly n elements.
    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable>;
    /// Repairs a complete word in place. Discard its contents on failure.
    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable>;
    /// Allocating convenience wrapper for one payload.
    fn encode(&self, data: &[u8]) -> Result<Vec<u8>, Uncorrectable> {
        let mut word = vec![0; self.n()];
        self.encode_into(data, &mut word)?;
        Ok(word)
    }
    /// Decodes one word without modifying the input.
    fn decode(&mut self, input: &[u8]) -> Result<Corrected<Vec<u8>>, Uncorrectable> {
        if input.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        let mut data = input.to_vec();
        let errors_fixed = self.correct(&mut data)?;
        data.truncate(self.k());
        Ok(Corrected { data, errors_fixed })
    }
}

pub(super) fn binary(bits: &[u8], length: usize) -> Result<(), Uncorrectable> {
    if bits.len() != length {
        Err(Uncorrectable::Length)
    } else if bits.iter().any(|&b| b > 1) {
        Err(Uncorrectable::Value)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failures_are_distinguishable() {
        let cases = [
            (Uncorrectable::Length, "invalid codeword length"),
            (Uncorrectable::Value, "invalid channel symbol or position"),
            (Uncorrectable::Capacity, "codeword could not be corrected"),
            (Uncorrectable::Ambiguous, "ambiguous decoding"),
        ];
        for (error, message) in cases {
            assert_eq!(error.to_string(), message);
        }
    }
}
