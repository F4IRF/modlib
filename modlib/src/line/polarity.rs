use super::clean;
use crate::{Bit, Block, SoftBit};

/// NRZ-L maps one bit to one level, optionally complemented.
///
/// ```
/// use modlib::{Block, line::Nrz};
/// let mut y = Vec::new();
/// Nrz::Normal.process(&[0, 1, 0], &mut y);
/// assert_eq!(y, [0, 1, 0]);
/// ```
pub type Nrz = Polarity;

/// Resolve a possible inversion using an already aligned known word.
/// Encoding and decoding apply the same transformation.
///
/// ```
/// use modlib::line::Polarity;
/// assert_eq!(Polarity::detect(&[1, 1, 0], &[0, 0, 1], 0), Some(Polarity::Inverted));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    /// Preserve the input level.
    Normal,
    /// Complement the input level.
    Inverted,
}

impl Polarity {
    /// Returns the closer polarity if the Hamming distance is at most
    /// `max_errors`. Rejects unequal lengths, empty words and ties.
    pub fn detect(reference: &[Bit], received: &[Bit], max_errors: usize) -> Option<Self> {
        if reference.len() != received.len() {
            return None;
        }
        let errors = reference
            .iter()
            .zip(received)
            .filter(|&(a, b)| (a ^ b) & 1 != 0)
            .count();
        let other = reference.len() - errors;
        if errors == other || errors.min(other) > max_errors {
            return None;
        }
        Some(if errors < other {
            Self::Normal
        } else {
            Self::Inverted
        })
    }

    /// Selects the sign of the correlation weighted by LLR magnitudes.
    /// The minimum absolute correlation is normalized to [0, 1].
    pub fn detect_soft(reference: &[Bit], received: &[SoftBit], minimum: f64) -> Option<Self> {
        if reference.len() != received.len() || !(0.0..=1.0).contains(&minimum) {
            return None;
        }
        let mut sum = 0.0;
        let mut weight = 0.0;
        for (&bit, &sample) in reference.iter().zip(received) {
            let llr = f64::from(clean(sample));
            sum += if bit & 1 == 0 { llr } else { -llr };
            weight += llr.abs();
        }
        if sum == 0.0 || sum.abs() < minimum * weight {
            return None;
        }
        Some(if sum > 0.0 {
            Self::Normal
        } else {
            Self::Inverted
        })
    }

    /// Preserves the confidence of every bit during polarity correction.
    pub fn soft(self) -> SoftPolarity {
        SoftPolarity(self)
    }
}

impl Block for Polarity {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        let mask = u8::from(*self == Self::Inverted);
        out.extend(input.iter().map(|b| (b & 1) ^ mask));
    }
    fn reset(&mut self) {}
}

/// NRZ-L correction of soft decisions.
///
/// ```
/// use modlib::{Block, line::Polarity};
/// let mut out = vec![];
/// Polarity::Inverted.soft().process(&[2.0, -0.5], &mut out);
/// assert_eq!(out, [-2.0, 0.5]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SoftPolarity(Polarity);

impl Block for SoftPolarity {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        let factor = if self.0 == Polarity::Normal {
            1.0
        } else {
            -1.0
        };
        out.extend(input.iter().map(|&x| factor * clean(x)));
    }
    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::Polarity;

    #[test]
    fn ambiguous_and_invalid_words() {
        assert_eq!(
            Polarity::Normal,
            Polarity::detect(&[0; 3], &[0, 1, 0], 1).expect("one error")
        );
        assert_eq!(Polarity::detect(&[0; 3], &[0, 1, 0], 0), None);
        assert_eq!(Polarity::detect(&[0; 2], &[0, 1], 1), None);
        assert_eq!(Polarity::detect(&[], &[1], 0), None);
        assert_eq!(Polarity::detect_soft(&[0], &[f32::NAN], 0.0), None);
        assert_eq!(Polarity::detect_soft(&[0], &[], 0.0), None);
        assert_eq!(Polarity::detect_soft(&[0, 1], &[0.2, 0.3], 0.5), None);
    }
}
