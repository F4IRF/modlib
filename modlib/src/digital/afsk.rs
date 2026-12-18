use crate::{Block, ConfigError, SampleRate, Symbol};
use std::f64::consts::TAU;

/// Two-tone FSK on real audio. Label zero selects space, one selects mark.
/// For FM packet radio feed the audio into [crate::analog::AnalogMod]
/// and the recovered audio into [AfskDemod].
///
/// ```
/// use modlib::{SampleRate, digital::Afsk};
/// let (tx, rx) = Afsk::BELL_202.link(SampleRate::new(48000)?, 40)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Afsk {
    /// Frequency of label one in Hz.
    pub mark: f64,
    /// Frequency of label zero in Hz.
    pub space: f64,
}

impl Afsk {
    /// Bell 202 forward channel.
    pub const BELL_202: Self = Self {
        mark: 1200.0,
        space: 2200.0,
    };
    /// V.23 forward channel at 1200 baud.
    pub const V23: Self = Self {
        mark: 1300.0,
        space: 2100.0,
    };
    /// Validates the audio tones and designs two phase-independent
    /// matched subspaces for 4 to 65536 samples per symbol.
    pub fn link(self, rate: SampleRate, sps: usize) -> Result<(AfskMod, AfskDemod), ConfigError> {
        let step = [self.space, self.mark].map(|f| TAU * f / f64::from(rate.hz()));
        if !(4..=65536).contains(&sps)
            || self.space == self.mark
            || step.iter().any(|&w| !(0.0 < w && w < std::f64::consts::PI))
        {
            return Err(ConfigError("AFSK tones or duration"));
        }
        let mut basis = vec![[0.0; 4]; sps];
        for (i, w) in step.iter().enumerate() {
            let col = 2 * i;
            for (k, row) in basis.iter_mut().enumerate() {
                (row[col + 1], row[col]) = (k as f64 * w).sin_cos();
            }
            // Orthogonalize within each tone, including noninteger cycles.
            let norm = basis.iter().map(|r| r[col].powi(2)).sum::<f64>().sqrt();
            for r in &mut basis {
                r[col] /= norm;
            }
            let cross = basis.iter().map(|r| r[col] * r[col + 1]).sum::<f64>();
            for r in &mut basis {
                r[col + 1] -= cross * r[col];
            }
            let norm = basis.iter().map(|r| r[col + 1].powi(2)).sum::<f64>().sqrt();
            if norm < 1e-10 {
                return Err(ConfigError("AFSK tone resolution"));
            }
            for r in &mut basis {
                r[col + 1] /= norm;
            }
        }
        Ok((
            AfskMod {
                step,
                phase: 0.0,
                sps,
            },
            AfskDemod {
                basis,
                pos: 0,
                sums: [0.0; 4],
            },
        ))
    }
}

/// Phase-continuous audio generator. Only the low bit of each label is used.
///
/// ```
/// use modlib::{Block, SampleRate, digital::Afsk};
/// let (mut tx, _) = Afsk::V23.link(SampleRate::new(48000)?, 40)?;
/// let mut y = Vec::new();
/// tx.process(&[0, 1], &mut y);
/// assert_eq!(y.len(), 80);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct AfskMod {
    step: [f64; 2],
    phase: f64,
    sps: usize,
}
impl Block for AfskMod {
    type In = Symbol;
    type Out = f32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<f32>) {
        for &bit in input {
            for _ in 0..self.sps {
                out.push(self.phase.sin() as f32);
                self.phase = (self.phase + self.step[usize::from(bit & 1)]).rem_euclid(TAU);
            }
        }
    }
    fn reset(&mut self) {
        self.phase = 0.0;
    }
}

/// Noncoherent AFSK detector. Chooses the tone explaining the most energy
/// over each aligned symbol interval.
///
/// ```
/// use modlib::{Block, SampleRate, digital::Afsk};
/// let (_, mut rx) = Afsk::V23.link(SampleRate::new(48000)?, 40)?;
/// let mut bits = Vec::new();
/// rx.process(&[0.0; 39], &mut bits);
/// assert!(bits.is_empty());
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct AfskDemod {
    basis: Vec<[f64; 4]>,
    pos: usize,
    sums: [f64; 4],
}
impl Block for AfskDemod {
    type In = f32;
    type Out = Symbol;
    fn process(&mut self, input: &[f32], out: &mut Vec<Symbol>) {
        for &x in input {
            for (sum, coefficient) in self.sums.iter_mut().zip(self.basis[self.pos]) {
                *sum += f64::from(x) * coefficient;
            }
            self.pos += 1;
            if self.pos == self.basis.len() {
                let [a, b, c, d] = self.sums;
                out.push(u16::from(c * c + d * d > a * a + b * b));
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.sums = [0.0; 4];
        self.pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_tones() -> Result<(), ConfigError> {
        let r = SampleRate::new(8000)?;
        assert!(Afsk::V23.link(r, 0).is_err());
        for mark in [0.0, 4000.0, 2200.0, 1e-20] {
            assert!(
                Afsk {
                    mark,
                    space: 2200.0
                }
                .link(r, 10)
                .is_err()
            );
        }
        Ok(())
    }
}
