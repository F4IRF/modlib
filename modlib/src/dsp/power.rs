use crate::{Block, Complex32, ConfigError, SampleRate};

pub(super) fn energy(x: Complex32) -> f64 {
    f64::from(x.re).powi(2) + f64::from(x.im).powi(2)
}

pub(super) fn smoothing(rate: SampleRate, seconds: f64) -> Result<f64, ConfigError> {
    let samples = seconds * f64::from(rate.hz());
    if samples <= 0.0 || !samples.is_finite() {
        return Err(ConfigError("time constant"));
    }
    Ok(-(-1.0 / samples).exp_m1())
}

/// Exponential mean of I² + Q², reported in dBFS. A unit complex sinusoid
/// is 0 dBFS and silence is negative infinity. The first valid sample
/// initializes the mean. Non-finite samples hold the previous value.
///
/// ```
/// use modlib::{Complex32, SampleRate, dsp::PowerMeter};
/// let mut power = PowerMeter::new(SampleRate::new(48000)?, 0.02)?;
/// assert_eq!(power.update(Complex32::new(1.0, 0.0)), 0.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct PowerMeter {
    alpha: f64,
    mean: Option<f64>,
}

impl PowerMeter {
    /// Sets the positive exponential time constant in seconds.
    pub fn new(rate: SampleRate, seconds: f64) -> Result<Self, ConfigError> {
        Ok(Self {
            alpha: smoothing(rate, seconds)?,
            mean: None,
        })
    }

    /// Incorporates one IQ sample and returns the new level in dBFS.
    pub fn update(&mut self, x: Complex32) -> f64 {
        let p = energy(x);
        if p.is_finite() {
            let mean = self.mean.get_or_insert(p);
            *mean += self.alpha * (p - *mean);
        }
        10.0 * self.mean.unwrap_or(0.0).log10()
    }
}

impl Block for PowerMeter {
    type In = Complex32;
    type Out = f64;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<f64>) {
        out.extend(input.iter().map(|&x| self.update(x)));
    }
    fn reset(&mut self) {
        self.mean = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_and_non_finite_samples() -> Result<(), ConfigError> {
        let fs = SampleRate::new(1000)?;
        assert!(PowerMeter::new(fs, 0.0).is_err());
        assert!(PowerMeter::new(fs, f64::NAN).is_err());
        let mut meter = PowerMeter::new(fs, 0.001)?;
        assert_eq!(meter.update(Complex32::default()), f64::NEG_INFINITY);
        let level = meter.update(Complex32::new(f32::MAX, 0.0));
        assert!(level.is_finite());
        assert_eq!(meter.update(Complex32::new(f32::NAN, 0.0)), level);
        Ok(())
    }
}
