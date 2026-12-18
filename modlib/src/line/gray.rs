//! Binary-reflected Gray codes and alternative symbol label tables.
//! Position zero is the first physical tone or phase, independently of bit order.

use super::{
    SoftSymbolToBits, SymbolToBits,
    nrzi::xor_llr,
    scores::Peaks,
    soft::{Word, costs},
};
use crate::{Block, ConfigError, SoftBit, Symbol, bits::BitOrder};

/// Binary to reflected Gray code.
pub const fn encode(binary: u32) -> u32 {
    binary ^ (binary >> 1)
}

/// Parallel prefix XOR, the inverse of [encode] for all 32-bit words.
pub const fn decode(mut gray: u32) -> u32 {
    gray ^= gray >> 16;
    gray ^= gray >> 8;
    gray ^= gray >> 4;
    gray ^= gray >> 2;
    gray ^ (gray >> 1)
}

#[derive(Clone, Debug)]
struct Tables {
    forward: Vec<Symbol>,
    reverse: Vec<Symbol>,
}

/// Permute physical indices into bit labels. Use [Self::inverse] at TX.
/// High bits outside the alphabet are ignored by the streaming interface.
///
/// ```
/// use modlib::{Block, line::Gray};
/// let mut labels = Vec::new();
/// Gray::new(4)?.process(&[0, 1, 2, 3], &mut labels);
/// assert_eq!(labels, [0, 1, 3, 2]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Gray {
    width: u8,
    inverse: bool,
    tables: Option<Tables>,
}

impl Gray {
    /// Relabels serial, independent bit LLRs. For joint symbol metrics
    /// prefer [Self::scores] to retain correlations between bits.
    pub fn soft(self, order: BitOrder) -> SoftGray {
        let word = Word::new(SymbolToBits {
            width: self.width,
            order,
        });
        SoftGray { map: self, word }
    }

    /// Demaps groups of symbol scores using this permutation before
    /// computing bit reliabilities. The input is in physical index order.
    pub fn scores(self, order: BitOrder) -> SoftSymbolToBits {
        SoftSymbolToBits::new(
            SymbolToBits {
                width: self.width,
                order,
            },
            Some(self),
        )
    }

    /// DMR levels in order −3, −1, +1, +3 (ETSI TS 102 361-1, Table 10.3).
    pub const DMR: [Symbol; 4] = [0b11, 0b10, 0b00, 0b01];

    /// DVB-S2 phases counterclockwise from +I (EN 302 307-1, Figure 10).
    pub const DVB_S2_8PSK: [Symbol; 8] = [1, 0, 4, 6, 2, 3, 7, 5];

    /// Reflected Gray labeling for a power of two from 2 through 65536.
    pub fn new(alphabet: u32) -> Result<Self, ConfigError> {
        let width = SymbolToBits::new(alphabet, BitOrder::MsbFirst)?.width();
        Ok(Self {
            width,
            inverse: false,
            tables: None,
        })
    }

    /// Builds both directions of a bijection. The number of entries must
    /// be a power of two. Adjacency is up to the application.
    pub fn custom(labels: &[Symbol]) -> Result<Self, ConfigError> {
        if labels.len() > 65536 {
            return Err(ConfigError("label table length"));
        }
        let mut map = Self::new(labels.len() as u32)?;
        let mut reverse = vec![0; labels.len()];
        let mut seen = vec![false; labels.len()];
        for (index, &label) in labels.iter().enumerate() {
            let at = usize::from(label);
            if at >= labels.len() || seen[at] {
                return Err(ConfigError("label permutation"));
            }
            seen[at] = true;
            reverse[at] = index as Symbol;
        }
        map.tables = Some(Tables {
            forward: labels.to_vec(),
            reverse,
        });
        Ok(map)
    }

    /// Exchanges the forward and inverse mappings.
    pub fn inverse(mut self) -> Self {
        self.inverse = !self.inverse;
        self
    }

    /// Converts one position to a label, or one label to a position.
    pub fn map(&self, input: Symbol) -> Symbol {
        let x = u32::from(input) & ((1 << self.width) - 1);
        match (&self.tables, self.inverse) {
            (None, false) => encode(x) as Symbol,
            (None, true) => decode(x) as Symbol,
            (Some(t), false) => t.forward[x as usize],
            (Some(t), true) => t.reverse[x as usize],
        }
    }
}

impl Block for Gray {
    type In = Symbol;
    type Out = Symbol;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Symbol>) {
        out.extend(input.iter().map(|&x| self.map(x)));
    }
    fn reset(&mut self) {}
}

/// Soft permutation of bit groups. Reflected Gray codes use min-sum
/// XOR in O(log M). Custom maps evaluate all M candidate labels.
///
/// ```
/// use modlib::{Block, bits::BitOrder, line::Gray};
/// let mut y = Vec::new();
/// Gray::new(4)?.soft(BitOrder::MsbFirst).process(&[-4.0, 3.0], &mut y);
/// assert_eq!(y, [-4.0, -3.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SoftGray {
    map: Gray,
    word: Word,
}

impl SoftGray {
    /// Checks whether the input ended on a symbol boundary.
    pub fn finish(&self) -> Result<(), ConfigError> {
        self.word.finish()
    }

    fn reflected(&self) -> [f64; 16] {
        let mut result = [0.0; 16];
        let mut higher = f32::MAX;
        for i in (0..usize::from(self.map.width)).rev() {
            let bit = self.word.bits[i] as f32;
            let combined = xor_llr(bit, higher);
            result[i] = f64::from(combined);
            // Decoding takes the prefix XOR. Encoding uses adjacent bits.
            higher = if self.map.inverse { combined } else { bit };
        }
        result
    }

    fn custom(&self) -> [f64; 16] {
        let width = self.map.width;
        let mut peaks = Peaks::new();
        for candidate in 0..(1u32 << width) {
            let mut metric = 0.0;
            for (i, &llr) in self.word.bits[..width as usize].iter().enumerate() {
                let b = ((candidate >> i) & 1) as usize;
                metric -= costs(llr)[b];
            }
            peaks.add(self.map.map(candidate as Symbol), metric, width);
        }
        let mut result = [0.0; 16];
        for i in 0..width {
            result[i as usize] = f64::from(peaks.llr(i));
        }
        result
    }
}

impl Block for SoftGray {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &sample in input {
            if self.word.push(sample) {
                let output = if self.map.tables.is_some() {
                    self.custom()
                } else {
                    self.reflected()
                };
                self.word.emit(&output, out);
            }
        }
    }
    fn reset(&mut self) {
        self.word = Word::new(self.word.format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_bijections() {
        for table in [&[0, 0][..], &[0, 2], &[0, 1, 2]] {
            assert!(Gray::custom(table).is_err());
        }
        assert!(Gray::custom(&vec![0; 65537]).is_err());
    }

    #[test]
    fn adjacent_indices_differ_in_one_bit() {
        for x in 0..65536 {
            assert_eq!((encode(x) ^ encode(x + 1)).count_ones(), 1);
        }
    }

    #[test]
    fn reflected_and_tabulated_reliabilities_agree() -> Result<(), ConfigError> {
        let labels: Vec<_> = (0..8).map(|x| encode(x) as Symbol).collect();
        let mut a = Gray::new(8)?.inverse().soft(BitOrder::MsbFirst);
        let mut b = Gray::custom(&labels)?.inverse().soft(BitOrder::MsbFirst);
        let (mut fast, mut full) = (Vec::new(), Vec::new());
        a.process(&[-1.0], &mut fast);
        assert!(a.finish().is_err());
        a.process(&[4.0, -0.5], &mut fast);
        a.finish()?;
        b.process(&[-1.0, 4.0, -0.5], &mut full);
        assert_eq!(fast, [-1.0, -1.0, 0.5]);
        assert_eq!(fast, full);
        Ok(())
    }
}
