use super::power::{energy, smoothing};
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Automatic gain control from a smoothed envelope. Rising levels use
/// attack, falling levels use release. Gain is limited during silence.
/// Non-finite samples are muted without changing the level estimate.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, dsp::Agc};
/// let mut y = Vec::new();
/// let mut agc = Agc::new(SampleRate::new(48000)?, 0.5, 0.001, 0.1, 100.0)?;
/// agc.process(&[Complex32::new(0.125, 0.0)], &mut y);
/// assert_eq!(y[0].re, 0.5);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Agc {
    attack: f64,
    release: f64,
    target: f64,
    max_gain: f64,
    envelope: Option<f64>,
}

impl Agc {
    /// Target amplitude and maximum gain are positive linear values.
    /// Attack and release time constants are in seconds.
    pub fn new(
        rate: SampleRate,
        target: f32,
        attack: f64,
        release: f64,
        max_gain: f32,
    ) -> Result<Self, ConfigError> {
        if ![target, max_gain].iter().all(|&x| x > 0.0 && x.is_finite()) {
            return Err(ConfigError("AGC level or gain"));
        }
        Ok(Self {
            attack: smoothing(rate, attack)?,
            release: smoothing(rate, release)?,
            target: f64::from(target),
            max_gain: f64::from(max_gain),
            envelope: None,
        })
    }
}

impl Block for Agc {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            if !x.is_finite() {
                out.push(Complex32::default());
                continue;
            }
            let amplitude = energy(x).sqrt();
            let level = self.envelope.get_or_insert(amplitude);
            let alpha = if amplitude > *level {
                self.attack
            } else {
                self.release
            };
            *level += alpha * (amplitude - *level);
            let gain = (self.target / *level).min(self.max_gain);
            out.push(x * gain as f32);
        }
    }
    fn reset(&mut self) {
        self.envelope = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gain_limit_and_silence() -> Result<(), ConfigError> {
        let fs = SampleRate::new(1000)?;
        assert!(Agc::new(fs, 0.0, 0.1, 1.0, 10.0).is_err());
        let mut y = Vec::new();
        let mut agc = Agc::new(fs, 0.5, 0.1, 1.0, 2.0)?;
        agc.process(
            &[
                Complex32::default(),
                Complex32::new(f32::NAN, 0.0),
                Complex32::new(0.1, 0.0),
            ],
            &mut y,
        );
        assert_eq!(y[0], Complex32::default());
        assert_eq!(y[1], y[0]);
        assert_eq!(y[2].re, 0.2);
        Ok(())
    }
}
