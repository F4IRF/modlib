use super::{Gray, SymbolToBits, clean};
use crate::{Block, ConfigError, SoftBit, Symbol};

#[derive(Clone, Debug)]
pub(super) struct Peaks([[f64; 2]; 16]);

impl Peaks {
    pub fn new() -> Self {
        Self([[f64::NEG_INFINITY; 2]; 16])
    }

    pub fn add(&mut self, label: Symbol, score: f64, width: u8) {
        for (i, pair) in self.0[..width as usize].iter_mut().enumerate() {
            let peak = &mut pair[usize::from((label >> i) & 1)];
            *peak = peak.max(score);
        }
    }

    pub fn llr(&self, shift: u8) -> SoftBit {
        let [zero, one] = self.0[shift as usize];
        clean((zero - one) as f32)
    }
}

impl SymbolToBits {
    /// Converts groups of M log-likelihoods in natural symbol order into
    /// log2(M) LLRs. For distances use negative squared distance divided by N₀.
    pub fn soft(self) -> SoftSymbolToBits {
        SoftSymbolToBits::new(self, None)
    }
}

/// Max-log demapper. For each bit, subtracts the best score for one
/// from the best score for zero. NaN erases the entire symbol.
/// A group can span any number of chunks.
///
/// ```
/// use modlib::{Block, bits::BitOrder, line::SymbolToBits};
/// let mut y = Vec::new();
/// let mut rx = SymbolToBits::new(4, BitOrder::MsbFirst)?.soft();
/// rx.process(&[-4.0, -5.0, 0.0, -1.0], &mut y);
/// assert_eq!(y, [-4.0, 1.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SoftSymbolToBits {
    format: SymbolToBits,
    map: Option<Gray>,
    peaks: Peaks,
    index: u32,
    erased: bool,
}

impl SoftSymbolToBits {
    pub(super) fn new(format: SymbolToBits, map: Option<Gray>) -> Self {
        Self {
            format,
            map,
            peaks: Peaks::new(),
            index: 0,
            erased: false,
        }
    }

    /// Rejects a partial group of scores without discarding it.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.index == 0 {
            Ok(())
        } else {
            Err(ConfigError("incomplete symbol scores"))
        }
    }
}

impl Block for SoftSymbolToBits {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &score in input {
            self.erased |= score.is_nan();
            let index = self.index as Symbol;
            let label = self.map.as_ref().map_or(index, |m| m.map(index));
            self.peaks.add(label, f64::from(score), self.format.width);
            self.index += 1;
            if self.index == 1 << self.format.width {
                for i in 0..self.format.width {
                    out.push(if self.erased {
                        0.0
                    } else {
                        self.peaks.llr(self.format.shift(i))
                    });
                }
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.peaks = Peaks::new();
        self.index = 0;
        self.erased = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bits::BitOrder;

    #[test]
    fn erasures_infinities_and_partial_groups() -> Result<(), ConfigError> {
        let mut rx = SymbolToBits::new(2, BitOrder::MsbFirst)?.soft();
        let mut y = vec![];
        rx.process(&[f32::NAN], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&[1.0, 0.0, f32::NEG_INFINITY, -2.0, 1.0], &mut y);
        rx.finish()?;
        assert_eq!(y, [0.0, f32::MAX, -3.0]);
        Ok(())
    }
}
