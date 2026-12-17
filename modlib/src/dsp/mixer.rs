use super::Nco;
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Translates an input at f to f − offset, multiplying by a conjugate phasor.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, dsp::Mixer};
/// let mut rx = Mixer::new(SampleRate::new(8_000)?, 2_000.0)?;
/// let mut out = Vec::new();
/// rx.process(
///     &[Complex32::new(1.0, 0.0), Complex32::new(0.0, 1.0)],
///     &mut out,
/// );
/// assert_eq!(out[1].re, 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Mixer(Nco);

impl Mixer {
    /// Selects the center frequency in Hz within ±Fs/2.
    pub fn new(rate: SampleRate, offset_hz: f64) -> Result<Self, ConfigError> {
        Nco::new(rate, offset_hz).map(Self)
    }

    /// Retunes without introducing a phase jump.
    pub fn tune(&mut self, offset_hz: f64) -> Result<(), ConfigError> {
        self.0.tune(offset_hz)
    }
}

impl Block for Mixer {
    type In = Complex32;
    type Out = Complex32;

    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        out.extend(input.iter().map(|&z| z * self.0.next_sample().conj()));
    }

    fn reset(&mut self) {
        self.0.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_offset_translates_up() -> Result<(), ConfigError> {
        let mut mixer = Mixer::new(SampleRate::new(4)?, 0.0)?;
        mixer.tune(-1.0)?;
        let mut out = Vec::new();
        mixer.process(&[Complex32::new(1.0, 0.0); 2], &mut out);
        assert_eq!(out[1].im, 1.0);
        Ok(())
    }
}
