use super::{
    clean,
    nrzi::{known, xor_llr},
};
use crate::{Bit, Block, ConfigError, SoftBit};

/// Biphase conventions. Each input bit occupies two consecutive half-cells.
///
/// ```
/// use modlib::{Block, line::Manchester};
/// let mut y = Vec::new();
/// Manchester::Thomas.encoder().process(&[0, 1], &mut y);
/// assert_eq!(y, [0, 1, 1, 0]);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Manchester {
    /// A rising mid-bit edge represents one.
    Ieee8023,
    /// G. E. Thomas convention. A rising mid-bit edge represents zero.
    Thomas,
    /// A transition at the start of the cell represents zero.
    Differential {
        /// Level immediately before the first half-cell.
        initial: Bit,
    },
}

impl Manchester {
    /// Starts a matched receiver operating on half-cell LLRs.
    pub fn soft(self) -> SoftManchester {
        SoftManchester {
            mode: self,
            reference: known(self.initial()),
            first: None,
        }
    }

    fn initial(self) -> Bit {
        match self {
            Self::Ieee8023 => 0,
            Self::Thomas => 1,
            Self::Differential { initial } => initial & 1,
        }
    }

    /// Starts an encoder at a cell boundary.
    pub fn encoder(self) -> ManchesterEncoder {
        ManchesterEncoder {
            mode: self,
            reference: self.initial(),
        }
    }

    /// Starts a decoder expecting the first half of a cell.
    pub fn decoder(self) -> ManchesterDecoder {
        ManchesterDecoder {
            mode: self,
            reference: self.initial(),
            first: None,
            violations: 0,
        }
    }
}

/// Emits complementary levels for each bit.
///
/// ```
/// use modlib::{Block, line::Manchester};
/// let mut y = vec![];
/// Manchester::Ieee8023.encoder().process(&[0, 1], &mut y);
/// assert_eq!(y, [1, 0, 0, 1]);
/// ```
#[derive(Clone, Debug)]
pub struct ManchesterEncoder {
    mode: Manchester,
    reference: Bit,
}

impl Block for ManchesterEncoder {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &bit in input {
            let second = (bit & 1) ^ self.reference;
            out.extend([second ^ 1, second]);
            if matches!(self.mode, Manchester::Differential { .. }) {
                self.reference = second;
            }
        }
    }
    fn reset(&mut self) {
        self.reference = self.mode.initial();
    }
}

/// Produces one decision per complete pair. Equal levels produce `None`,
/// preserving the bit position. Differential reception uses the observed
/// final level as the reference for the next pair, even after a violation.
///
/// ```
/// use modlib::{Block, line::Manchester};
/// let mut rx = Manchester::Ieee8023.decoder();
/// let mut y = vec![];
/// rx.process(&[0, 1, 1, 1, 1, 0], &mut y);
/// assert_eq!(y, [Some(1), None, Some(0)]);
/// assert_eq!(rx.violations(), 1);
/// ```
#[derive(Clone, Debug)]
pub struct ManchesterDecoder {
    mode: Manchester,
    reference: Bit,
    first: Option<Bit>,
    violations: usize,
}

impl ManchesterDecoder {
    /// Count of missing mid-bit transitions since reset.
    pub fn violations(&self) -> usize {
        self.violations
    }

    /// Checks for a missing final half-cell. Complete violations are
    /// reported separately by [Self::violations].
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.first.is_some() {
            Err(ConfigError("incomplete Manchester pair"))
        } else {
            Ok(())
        }
    }
}

impl Block for ManchesterDecoder {
    type In = Bit;
    type Out = Option<Bit>;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Option<Bit>>) {
        for &sample in input {
            let level = sample & 1;
            if let Some(first) = self.first.take() {
                let valid = first != level;
                self.violations = self.violations.saturating_add(usize::from(!valid));
                out.push(valid.then_some(level ^ self.reference));
                if matches!(self.mode, Manchester::Differential { .. }) {
                    self.reference = level;
                }
            } else {
                self.first = Some(level);
            }
        }
    }
    fn reset(&mut self) {
        *self = self.mode.decoder();
    }
}

/// Combine the two complementary half-cell measurements by subtraction.
/// Equal confidence in contradictory levels gives an erasure. Differential
/// reception then applies min-sum XOR with the preceding combined level.
///
/// ```
/// use modlib::{Block, line::Manchester};
/// let mut y = Vec::new();
/// Manchester::Ieee8023.soft().process(&[3.0, -2.0, 1.0, 1.0], &mut y);
/// assert_eq!(y, [-5.0, 0.0]);
/// ```
#[derive(Clone, Debug)]
pub struct SoftManchester {
    mode: Manchester,
    reference: SoftBit,
    first: Option<SoftBit>,
}

impl SoftManchester {
    /// Checks that both observations of the final bit have arrived.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.first.is_some() {
            Err(ConfigError("incomplete Manchester pair"))
        } else {
            Ok(())
        }
    }
}

impl Block for SoftManchester {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &sample in input {
            let llr = clean(sample);
            if let Some(first) = self.first.take() {
                let level = clean(llr - first);
                out.push(xor_llr(self.reference, level));
                if matches!(self.mode, Manchester::Differential { .. }) {
                    self.reference = level;
                }
            } else {
                self.first = Some(llr);
            }
        }
    }
    fn reset(&mut self) {
        *self = self.mode.soft();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn differential_edges_and_missing_transitions() -> Result<(), ConfigError> {
        let mode = Manchester::Differential { initial: 1 };
        let mut rx = mode.decoder();
        let mut y = vec![];
        rx.process(&[0, 1, 1], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&[0, 0, 0, 0, 1], &mut y);
        assert_eq!(y, [Some(0), Some(1), None, Some(1)]);
        assert_eq!(rx.violations(), 1);
        rx.finish()?;
        rx.reset();
        assert_eq!(rx.violations(), 0);
        Ok(())
    }

    #[test]
    fn soft_erasure_and_saturation() -> Result<(), ConfigError> {
        let mut rx = Manchester::Thomas.soft();
        let mut y = vec![];
        rx.process(&[f32::NAN], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&[2.0, f32::MAX, -f32::MAX, 1.0, 1.0], &mut y);
        assert_eq!(y, [-2.0, f32::MAX, 0.0]);
        rx.finish()
    }
}
