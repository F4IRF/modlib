use super::Sample;
use crate::{Block, Complex32, ConfigError, SampleRate};
use std::f64::consts::TAU;

/// One-pole DC rejection with transfer function
/// (1+r)/2 × (1 − z⁻¹)/(1 − r z⁻¹). Gain is unity at Nyquist.
/// Non-finite input clears the state and emits zero.
///
/// ```
/// use modlib::{Block, SampleRate, dsp::DcBlocker};
/// let mut y = Vec::new();
/// DcBlocker::new(SampleRate::new(48000)?, 50.0)?.process(&[1.0; 2048], &mut y);
/// assert!(y[2047] < 0.001);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct DcBlocker<T> {
    pole: f32,
    previous: T,
    output: T,
}

impl<T: Sample> DcBlocker<T> {
    /// Sets the −3 dB corner in Hz strictly between DC and Nyquist.
    pub fn new(rate: SampleRate, cutoff_hz: f64) -> Result<Self, ConfigError> {
        let f = cutoff_hz / f64::from(rate.hz());
        if !(f > 0.0 && f < 0.5) {
            return Err(ConfigError("DC corner"));
        }
        let t = (TAU * 0.5 * f).tan();
        let pole = ((1.0 - t) / (1.0 + t)) as f32;
        if pole.abs() >= 1.0 {
            return Err(ConfigError("DC pole precision"));
        }
        Ok(Self {
            pole,
            previous: T::default(),
            output: T::default(),
        })
    }
}

impl<T: Sample + Into<Complex32>> Block for DcBlocker<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        for &x in input {
            self.output = (x - self.previous) * ((1.0 + self.pole) * 0.5) + self.output * self.pole;
            self.previous = x;
            if !self.output.into().is_finite() {
                self.reset();
            }
            out.push(self.output);
        }
    }
    fn reset(&mut self) {
        self.previous = T::default();
        self.output = T::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corner_and_invalid_samples() -> Result<(), ConfigError> {
        let fs = SampleRate::new(4)?;
        for f in [0.0, 2.0, 1e-30, f64::NAN] {
            assert!(DcBlocker::<f32>::new(fs, f).is_err());
        }
        let mut y = Vec::new();
        DcBlocker::new(fs, 1.0)?.process(&[1.0_f32, f32::NAN, 1.0], &mut y);
        assert_eq!(y, [0.5, 0.0, 0.5]);
        Ok(())
    }
}
