use super::power::energy;
use crate::{Block, Complex32, ConfigError};

/// Blanks impulsive noise above an absolute amplitude threshold, including
/// a configurable number of following samples. Non-finite values also trigger it.
///
/// ```
/// use modlib::{Block, Complex32, dsp::NoiseBlanker};
/// let mut out = Vec::new();
/// NoiseBlanker::new(1.0, 0)?.process(&[Complex32::new(2.0, 0.0)], &mut out);
/// assert_eq!(out[0], Complex32::default());
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct NoiseBlanker {
    limit: f64,
    hold: usize,
    remaining: usize,
}

impl NoiseBlanker {
    /// Sets the positive linear amplitude limit and trailing blank duration.
    pub fn new(amplitude: f32, hold: usize) -> Result<Self, ConfigError> {
        if !amplitude.is_finite() || amplitude <= 0.0 {
            return Err(ConfigError("blanker threshold"));
        }
        Ok(Self {
            limit: f64::from(amplitude).powi(2),
            hold,
            remaining: 0,
        })
    }
}

impl Block for NoiseBlanker {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            if !x.is_finite() || energy(x) > self.limit {
                self.remaining = self.hold;
            } else if self.remaining > 0 {
                self.remaining -= 1;
            } else {
                out.push(x);
                continue;
            }
            out.push(Complex32::default());
        }
    }
    fn reset(&mut self) {
        self.remaining = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_boundary_is_preserved() -> Result<(), ConfigError> {
        assert!(NoiseBlanker::new(f32::NAN, 0).is_err());
        let mut out = Vec::new();
        NoiseBlanker::new(1.0, 0)?.process(
            &[Complex32::new(1.0, 0.0), Complex32::new(1.0, 1.0)],
            &mut out,
        );
        assert_eq!(out[0].re, 1.0);
        assert_eq!(out[1].re, 0.0);
        Ok(())
    }
}
