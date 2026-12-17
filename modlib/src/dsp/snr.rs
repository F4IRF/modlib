use super::power::energy;
use crate::{Block, Complex32, ConfigError};

/// M2M4 SNR for constant-envelope signals in circular white Gaussian noise
/// (Pauluzzi and Beaulieu, 2000). Emits one estimate in dB per disjoint
/// time window. A non-finite or unidentifiable window yields `None`.
/// The estimator becomes unreliable at very low SNR.
///
/// ```
/// use modlib::{Block,Complex32,dsp::SnrEstimator};
/// let mut out=Vec::new();
/// SnrEstimator::new(256)?.process(&[Complex32::new(1.0,0.0);256],&mut out);
/// assert_eq!(out,[Some(f64::INFINITY)]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct SnrEstimator {
    length: usize,
    count: usize,
    second: f64,
    fourth: f64,
}

impl SnrEstimator {
    /// Sets the integration window in samples (at least two).
    pub fn new(length: usize) -> Result<Self, ConfigError> {
        if length < 2 {
            return Err(ConfigError("SNR window"));
        }
        Ok(Self {
            length,
            count: 0,
            second: 0.0,
            fourth: 0.0,
        })
    }

    fn estimate(&self) -> Option<f64> {
        let total = self.second / self.length as f64;
        let signal = (2.0 * total * total - self.fourth / self.length as f64).sqrt();
        snr_db(signal, total - signal)
    }
}

fn snr_db(signal: f64, noise: f64) -> Option<f64> {
    if signal <= 0.0 || !signal.is_finite() || !noise.is_finite() || noise < 0.0 {
        return None;
    }
    Some(10.0 * (signal / noise).log10())
}

impl Block for SnrEstimator {
    type In = Complex32;
    type Out = Option<f64>;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Option<f64>>) {
        for &x in input {
            let p = energy(x);
            self.second += p;
            self.fourth += p * p;
            self.count += 1;
            if self.count == self.length {
                out.push(self.estimate());
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.count = 0;
        self.second = 0.0;
        self.fourth = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undefined_windows_do_not_contaminate_the_next() -> Result<(), ConfigError> {
        assert!(SnrEstimator::new(1).is_err());
        let mut snr = SnrEstimator::new(2)?;
        let mut out = Vec::new();
        for x in [0.0, f32::NAN, 1.0] {
            snr.process(&[Complex32::new(x, 0.0); 2], &mut out);
        }
        assert_eq!(out, [None, None, Some(f64::INFINITY)]);
        Ok(())
    }
}
