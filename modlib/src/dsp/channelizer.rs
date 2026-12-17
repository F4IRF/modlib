use super::{
    Fft,
    fir::History,
    firdes::{self, Window},
};
use crate::{Block, Complex32, ConfigError};

/// Critically sampled polyphase analysis bank. Every M inputs emit one
/// frame of M channels, each at Fs/M. Channel k is centered on k × Fs/M
/// modulo Fs, in the same order as [Fft]. The first frame ends at sample M−1.
/// The low-pass prototype has a half-amplitude edge at ±Fs/(2M).
///
/// ```
/// use modlib::{Block, Complex32, dsp::Channelizer};
/// let mut y = Vec::new();
/// Channelizer::new(8, 16)?.process(&[Complex32::default(); 80], &mut y);
/// assert_eq!(y.chunks_exact(8).len(), 10);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Channelizer {
    history: History<Complex32>,
    taps: Vec<f32>,
    phases: Vec<Complex32>,
    fft: Fft,
    count: usize,
}

impl Channelizer {
    /// Designs an odd-length Blackman prototype using at least four taps
    /// per channel. Total length must be below 2²⁰. More taps sharpen the
    /// channel edges at the cost of increased group delay.
    pub fn new(channels: usize, taps_per_channel: usize) -> Result<Self, ConfigError> {
        if channels < 2 || taps_per_channel < 4 {
            return Err(ConfigError("channelizer dimensions"));
        }
        let len = channels.saturating_mul(taps_per_channel) | 1;
        let taps = firdes::low_pass(len, 0.5 / channels as f64, Window::Blackman)?;
        Ok(Self {
            history: History::new(len),
            taps,
            phases: vec![Complex32::default(); channels],
            fft: Fft::new(channels)?,
            count: 0,
        })
    }

    fn emit(&mut self, out: &mut Vec<Complex32>) {
        self.phases.fill(Complex32::default());
        let m = self.phases.len();
        for (h, x) in self.taps.chunks(m).zip(self.history.samples().chunks(m)) {
            for ((sum, &coeff), &sample) in self.phases.iter_mut().zip(h).zip(x) {
                *sum += sample * coeff;
            }
        }
        // History runs backward in time. Reverse non-DC indices so a
        // positive-frequency sinusoid appears in the positive FFT bin.
        self.phases[1..].reverse();
        self.fft.transform_frame(&mut self.phases);
        out.extend_from_slice(&self.phases);
    }
}

impl Block for Channelizer {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            self.history.push(x);
            self.count += 1;
            if self.count == self.phases.len() {
                self.emit(out);
                self.count = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.history.reset();
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dimensions_and_partial_frame() -> Result<(), ConfigError> {
        for (m, taps) in [(0, 8), (3, 1), (usize::MAX, 8)] {
            assert!(Channelizer::new(m, taps).is_err());
        }
        let mut bank = Channelizer::new(5, 9)?;
        let mut y = Vec::new();
        bank.process(&[Complex32::default(); 4], &mut y);
        assert!(y.is_empty());
        bank.process(&[Complex32::default()], &mut y);
        assert_eq!(y.len(), 5);
        Ok(())
    }
}
