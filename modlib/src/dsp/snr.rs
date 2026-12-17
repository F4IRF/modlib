use super::power::energy;
use crate::{Block, Complex32, ConfigError};

/// M2M4 SNR for constant-envelope signals in circular white Gaussian noise
/// (Pauluzzi and Beaulieu, 2000). Emits one estimate in dB per disjoint
/// time window. A non-finite or unidentifiable window yields `None`.
/// The estimator becomes unreliable at very low SNR.
///
/// ```
/// use modlib::{Block, Complex32, dsp::SnrEstimator};
/// let mut out = Vec::new();
/// SnrEstimator::new(256)?.process(&[Complex32::new(1.0, 0.0); 256], &mut out);
/// assert_eq!(out, [Some(f64::INFINITY)]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct SnrEstimator {
    length: usize,
    count: usize,
    mean: f64,
    m2: f64,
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
            mean: 0.0,
            m2: 0.0,
        })
    }

    /// Estimates full-band SNR in dB from one linear PSD frame. Bins
    /// outside the signal range estimate the white noise floor, which is
    /// also subtracted inside the range. Returns `None` if either region
    /// is empty, the data are invalid or no signal is resolved.
    pub fn spectral(psd: &[f64], signal: std::ops::Range<usize>) -> Option<f64> {
        if signal.is_empty()
            || signal.end > psd.len()
            || signal.len() == psd.len()
            || psd.iter().any(|&p| p < 0.0 || !p.is_finite())
        {
            return None;
        }
        let outside = psd[..signal.start]
            .iter()
            .chain(&psd[signal.end..])
            .sum::<f64>();
        let floor = outside / (psd.len() - signal.len()) as f64;
        let power = psd[signal.clone()].iter().sum::<f64>() - floor * signal.len() as f64;
        snr_db(power, floor * psd.len() as f64)
    }

    fn estimate(&self) -> Option<f64> {
        // M4 - M2² is the variance of instantaneous power. Recover
        // noise from the difference of squares to avoid cancellation
        // when the signal accounts for almost all the received power.
        let variance = self.m2 / self.length as f64;
        let signal = (self.mean * self.mean - variance).sqrt();
        snr_db(signal, variance / (self.mean + signal))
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
            // Welford's online mean and sum of squared deviations.
            self.count += 1;
            let delta = p - self.mean;
            self.mean += delta / self.count as f64;
            self.m2 += delta * (p - self.mean);
            if self.count == self.length {
                out.push(self.estimate());
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.count = 0;
        self.mean = 0.0;
        self.m2 = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectral_bounds() {
        for band in [0..0, 0..3, 2..4] {
            assert_eq!(SnrEstimator::spectral(&[1.0, 1.0, 1.0], band), None);
        }
        assert_eq!(SnrEstimator::spectral(&[1.0, f64::NAN], 0..1), None);
        assert_eq!(SnrEstimator::spectral(&[1.0, 1.0], 0..1), None);
        assert_eq!(SnrEstimator::spectral(&[1.0, 31.0, 1.0], 1..2), Some(10.0));
    }

    #[test]
    fn constant_power_and_nearly_noiseless_input() -> Result<(), ConfigError> {
        let mut y = Vec::new();
        let mut snr = SnrEstimator::new(1024)?;
        let mut x = [Complex32::new(0.3, 0.1); 1024];
        snr.process(&x, &mut y);
        assert_eq!(y, [Some(f64::INFINITY)]);
        x[100].re = f32::from_bits(x[100].re.to_bits() + 1);
        snr.process(&x, &mut y);
        assert!(y[1].is_some_and(|db| db.is_finite() && db > 140.0));
        Ok(())
    }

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
