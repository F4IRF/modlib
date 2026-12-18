use super::clean;
use crate::{Bit, Block, SoftBit};

/// Min-sum XOR with ln(P(0)/P(1)). Equal signs imply bit zero.
pub(super) fn xor_llr(a: SoftBit, b: SoftBit) -> SoftBit {
    let magnitude = a.abs().min(b.abs());
    if (a < 0.0) != (b < 0.0) {
        -magnitude
    } else {
        magnitude
    }
}

pub(super) fn known(level: Bit) -> SoftBit {
    if level & 1 == 0 { f32::MAX } else { -f32::MAX }
}

/// Differential line decoder with a configurable reference level.
/// The initial level precedes the first received sample.
///
/// ```
/// use modlib::{Block, line::Nrzi};
/// let mut y = vec![];
/// Nrzi::space(0).process(&[1, 1, 0], &mut y);
/// assert_eq!(y, [0, 1, 0]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Nrzi {
    initial: Bit,
    previous: Bit,
    invert: Bit,
}

impl Nrzi {
    /// NRZ-M. A mark (one) changes the level. This is binary differential XOR.
    pub fn mark(initial: Bit) -> Self {
        Self {
            initial: initial & 1,
            previous: initial & 1,
            invert: 0,
        }
    }

    /// NRZ-S. A space (zero) changes the level, as in AX.25.
    pub fn space(initial: Bit) -> Self {
        Self {
            invert: 1,
            ..Self::mark(initial)
        }
    }

    /// Creates a matching encoder starting from the configured reference.
    pub fn encoder(mut self) -> NrziEncoder {
        self.reset();
        NrziEncoder(self)
    }

    /// Creates a min-sum receiver with the same initial level.
    pub fn soft(self) -> SoftNrzi {
        SoftNrzi {
            config: self,
            previous: known(self.initial),
        }
    }
}

impl Block for Nrzi {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &sample in input {
            let level = sample & 1;
            out.push(level ^ self.previous ^ self.invert);
            self.previous = level;
        }
    }
    fn reset(&mut self) {
        self.previous = self.initial;
    }
}

/// Accumulate changes to produce a level per input bit.
///
/// ```
/// use modlib::{Block, line::Nrzi};
/// let mut levels = vec![];
/// Nrzi::mark(0).encoder().process(&[1, 0, 1], &mut levels);
/// assert_eq!(levels, [1, 1, 0]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct NrziEncoder(Nrzi);

impl Block for NrziEncoder {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &bit in input {
            self.0.previous ^= (bit & 1) ^ self.0.invert;
            out.push(self.0.previous);
        }
    }
    fn reset(&mut self) {
        self.0.reset();
    }
}

/// A change is as reliable as the weaker of its two levels.
/// An erasure therefore affects at most two consecutive decisions.
///
/// ```
/// use modlib::{Block, line::Nrzi};
/// let mut y = vec![];
/// Nrzi::mark(0).soft().process(&[2.0, -3.0, -1.0], &mut y);
/// assert_eq!(y, [2.0, -2.0, 1.0]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SoftNrzi {
    config: Nrzi,
    previous: SoftBit,
}

impl Block for SoftNrzi {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &sample in input {
            let level = clean(sample);
            let change = xor_llr(self.previous, level);
            out.push(if self.config.invert == 1 {
                -change
            } else {
                change
            });
            self.previous = level;
        }
    }
    fn reset(&mut self) {
        self.previous = known(self.config.initial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn erasure_does_not_poison_later_changes() {
        let mut y = vec![];
        Nrzi::space(1)
            .soft()
            .process(&[2.0, f32::NAN, -5.0, -8.0], &mut y);
        assert_eq!(y, [2.0, 0.0, 0.0, -5.0]);
    }
}
