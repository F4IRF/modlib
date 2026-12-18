//! Analog baseband modulation and audio recovery.
//!
//! The [Analog] presets pair a normalized real audio source with a complex
//! IQ channel. Feed the receiver at the same sample rate as the transmitter.
//!
//! ```text
//! audio -> pre-emphasis -> phase accumulator -> IQ
//! IQ -> FM discriminator -> divide by deviation -> de-emphasis -> audio
//! ```
//!
//! The discriminator converts a phase difference Δφ to Hz using
//! `f = Fs × Δφ / (2π)`. [FmDiscriminator] also serves frequency-keyed
//! receivers in [crate::digital]. For AM and CW, ensure the front end
//! preserves the carrier and its amplitude.
mod modem;
pub use modem::{Analog, AnalogDemod, AnalogMod};

use crate::{Block, Complex32, Demodulator, SampleRate};
use num_complex::Complex64;
use std::f64::consts::TAU;

/// Signed instantaneous frequency in Hz from `arg(x[n] × conj(x[n−1]))`.
/// The first sample, zeros and non-finite samples break phase continuity
/// and yield zero. Phase increments must stay within ±π.
///
/// ```
/// use modlib::{Complex32, SampleRate, analog::FmDiscriminator};
/// let mut d = FmDiscriminator::new(SampleRate::new(48000)?);
/// d.update(Complex32::new(1.0, 0.0));
/// assert_eq!(d.update(Complex32::new(0.0, 1.0)), 12000.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct FmDiscriminator {
    rate: SampleRate,
    last: Option<Complex64>,
}

impl FmDiscriminator {
    /// Starts with no phase reference.
    pub fn new(rate: SampleRate) -> Self {
        Self { rate, last: None }
    }

    /// Updates the phase reference and returns the signed frequency.
    pub fn update(&mut self, x: Complex32) -> f32 {
        if !x.is_finite() || x == Complex32::default() {
            self.last = None;
            return 0.0;
        }
        let z = Complex64::new(f64::from(x.re), f64::from(x.im));
        self.last.replace(z).map_or(0.0, |prev| {
            ((z * prev.conj()).arg() * f64::from(self.rate.hz()) / TAU) as f32
        })
    }
}

impl Demodulator for FmDiscriminator {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for FmDiscriminator {
    type In = Complex32;
    type Out = f32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<f32>) {
        out.extend(input.iter().map(|&z| self.update(z)));
    }
    fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discontinuities_and_extreme_amplitudes() -> Result<(), crate::ConfigError> {
        let mut d = FmDiscriminator::new(SampleRate::new(8000)?);
        for bad in [0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(d.update(Complex32::new(bad, 0.0)), 0.0);
            assert_eq!(d.update(Complex32::new(f32::MAX, 0.0)), 0.0);
            assert_eq!(d.update(Complex32::new(0.0, -f32::MAX)), -2000.0);
        }
        Ok(())
    }
}
