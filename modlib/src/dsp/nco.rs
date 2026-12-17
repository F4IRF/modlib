use crate::{Complex32, ConfigError, SampleRate};
use std::f64::consts::TAU;

const TURN: f64 = 18446744073709551616.0; // 2^64

/// Numerically controlled oscillator with a wrapping 64-bit phase in turns.
/// The first sample has zero phase. Retuning preserves the current phase.
///
/// ```
/// use modlib::{SampleRate, dsp::Nco};
/// let mut tone = Nco::new(SampleRate::new(8_000)?, 2_000.0)?;
/// assert_eq!(tone.next_sample().re, 1.0);
/// assert_eq!(tone.next_sample().im, 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Nco {
    rate: SampleRate,
    phase: u64,
    step: u64,
}

impl Nco {
    /// Creates an oscillator. Frequencies must be finite and within ±Fs/2.
    pub fn new(rate: SampleRate, frequency_hz: f64) -> Result<Self, ConfigError> {
        let mut nco = Self {
            rate,
            phase: 0,
            step: 0,
        };
        nco.tune(frequency_hz)?;
        Ok(nco)
    }

    /// Changes the frequency. An invalid frequency leaves the oscillator unchanged.
    pub fn tune(&mut self, frequency_hz: f64) -> Result<(), ConfigError> {
        let turns = frequency_hz / f64::from(self.rate.hz());
        if !(-0.5..=0.5).contains(&turns) {
            return Err(ConfigError("oscillator frequency"));
        }
        self.step = (turns * TURN).round() as i128 as u64;
        Ok(())
    }

    /// Emits one unit phasor, then advances the oscillator.
    pub fn next_sample(&mut self) -> Complex32 {
        let (sin, cos) = (self.phase as f64 * (TAU / TURN)).sin_cos();
        self.phase = self.phase.wrapping_add(self.step);
        Complex32::new(cos as f32, sin as f32)
    }

    /// Restarts at zero phase with the current tuning.
    pub fn reset(&mut self) {
        self.phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuning_bounds_and_continuity() -> Result<(), ConfigError> {
        let rate = SampleRate::new(8)?;
        let mut nco = Nco::new(rate, -2.0)?;
        nco.next_sample();
        for bad in [f64::NAN, f64::INFINITY, -4.01, 4.01] {
            assert!(nco.tune(bad).is_err());
        }
        nco.tune(0.0)?;
        assert_eq!(nco.next_sample().im, -1.0);
        nco.tune(4.0)?;
        assert_eq!(nco.next_sample().im, -1.0);
        assert_eq!(nco.next_sample().im, 1.0);
        nco.reset();
        assert_eq!(nco.next_sample().re, 1.0);
        Ok(())
    }
}
