use crate::{Block, Complex32, ConfigError, SampleRate};
use num_complex::Complex64;
use std::f64::consts::TAU;

/// Coarse frequency estimator for a dominant carrier or a narrowband signal
/// with symmetric modulation. The argument of the lag-one autocorrelation
/// gives mean phase advance. Returns a signed offset in Hz per measurement
/// window, or `None` if the correlation is zero or non-finite. Apply the
/// result with [super::Mixer::tune].
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, dsp::Afc};
/// let mut y = Vec::new();
/// Afc::new(SampleRate::new(48000)?, 32)?
///     .process(&[Complex32::new(1.0, 0.0); 32], &mut y);
/// assert_eq!(y, [Some(0.0)]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Afc {
    scale: f64,
    length: usize,
    count: usize,
    last: Complex64,
    correlation: Complex64,
}

impl Afc {
    /// Integrate over disjoint windows of at least two samples.
    pub fn new(rate: SampleRate, length: usize) -> Result<Self, ConfigError> {
        if length < 2 {
            return Err(ConfigError("AFC length"));
        }
        Ok(Self {
            scale: f64::from(rate.hz()) / TAU,
            length,
            count: 0,
            last: Complex64::default(),
            correlation: Complex64::default(),
        })
    }
}

impl Block for Afc {
    type In = Complex32;
    type Out = Option<f64>;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Option<f64>>) {
        for &x in input {
            let z = Complex64::new(f64::from(x.re), f64::from(x.im));
            if self.count != 0 {
                self.correlation += z * self.last.conj();
            }
            self.last = z;
            self.count += 1;
            if self.count == self.length {
                let r = self.correlation;
                out.push((r.is_finite() && r.norm_sqr() > 0.0).then(|| r.arg() * self.scale));
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.count = 0;
        self.correlation = Complex64::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undefined_estimate() -> Result<(), ConfigError> {
        let fs = SampleRate::new(48000)?;
        assert!(Afc::new(fs, 1).is_err());
        let mut y = Vec::new();
        Afc::new(fs, 2)?.process(&[Complex32::default(); 4], &mut y);
        assert_eq!(y, [None, None]);
        Ok(())
    }
}
