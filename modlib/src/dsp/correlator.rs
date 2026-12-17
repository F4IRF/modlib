use super::{Sample, fir::History};
use crate::{Block, Complex32, ConfigError};
use num_complex::Complex64;

/// One threshold crossing, with the position of the first matching sample.
///
/// ```
/// use modlib::dsp::Detection;
/// let hit = Detection {
///     start: 23,
///     score: 0.96,
/// };
/// assert!(hit.score > 0.9);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    /// Zero-based sample offset since reset.
    pub start: u64,
    /// Magnitude of normalized correlation in [0, 1].
    pub score: f64,
}

/// Sliding matched filter for a real or complex reference. The normalized
/// inner product is insensitive to gain and constant phase. Emits every
/// complete window reaching the threshold, including overlapping matches.
///
/// ```
/// use modlib::{Block, dsp::Correlator};
/// let mut hits = Vec::new();
/// Correlator::new(&[1.0_f32, -1.0], 0.99)?.process(&[0.0, 2.0, -2.0], &mut hits);
/// assert_eq!(hits[0].start, 1);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Correlator<T> {
    reference: Vec<Complex64>,
    energy: f64,
    threshold: f64,
    history: History<T>,
    count: u64,
}

fn wide(x: Complex32) -> Complex64 {
    Complex64::new(f64::from(x.re), f64::from(x.im))
}

impl<T: Sample + Into<Complex32>> Correlator<T> {
    /// Copies a finite reference with positive energy. Threshold is in (0, 1].
    pub fn new(reference: &[T], threshold: f64) -> Result<Self, ConfigError> {
        if !(0.0 < threshold && threshold <= 1.0) {
            return Err(ConfigError("correlation threshold"));
        }
        let reference: Vec<_> = reference
            .iter()
            .rev()
            .map(|&x| wide(x.into()).conj())
            .collect();
        let energy = reference.iter().map(|z| z.norm_sqr()).sum::<f64>();
        if energy == 0.0 || !energy.is_finite() {
            return Err(ConfigError("reference energy"));
        }
        Ok(Self {
            history: History::new(reference.len()),
            reference,
            energy,
            threshold,
            count: 0,
        })
    }

    fn score(&self) -> Option<f64> {
        let mut dot = Complex64::default();
        let mut energy = 0.0;
        for (&r, &x) in self.reference.iter().zip(self.history.samples()) {
            let z = wide(x.into());
            dot += r * z;
            energy += z.norm_sqr();
        }
        let score = (dot.norm_sqr() / (energy * self.energy)).sqrt();
        (score >= self.threshold).then(|| score.min(1.0))
    }
}

impl<T: Sample + Into<Complex32>> Block for Correlator<T> {
    type In = T;
    type Out = Detection;
    fn process(&mut self, input: &[T], out: &mut Vec<Detection>) {
        let size = self.reference.len() as u64;
        for &x in input {
            self.history.push(x);
            self.count = self.count.saturating_add(1);
            if self.count >= size {
                if let Some(score) = self.score() {
                    out.push(Detection {
                        start: self.count - size,
                        score,
                    });
                }
            }
        }
    }
    fn reset(&mut self) {
        self.history.reset();
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_energy_and_invalid_inputs() -> Result<(), ConfigError> {
        for reference in [&[][..], &[0.0_f32], &[f32::NAN]] {
            assert!(Correlator::new(reference, 0.5).is_err());
        }
        assert!(Correlator::new(&[1.0_f32], f64::NAN).is_err());
        let mut out = Vec::new();
        Correlator::new(&[1.0_f32, 1.0], 1.0)?.process(&[0.0, 0.0, f32::NAN, 1.0, 1.0], &mut out);
        assert_eq!(
            out,
            [Detection {
                start: 3,
                score: 1.0
            }]
        );
        Ok(())
    }
}
