use super::{Fft, fir::History, firdes::Window};
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Two-sided Welch power spectral density in linear power per Hz (Welch,
/// 1967). Each group of K overlapping periodograms emits N bins in [Fft]
/// order. Multiply their sum by Fs/N to recover window-weighted mean power.
///
/// ```
/// use modlib::{
///     Block, Complex32, SampleRate,
///     dsp::{Spectrum, firdes::Window},
/// };
/// let mut welch =
///     Spectrum::new(SampleRate::new(48000)?, 256, 128, 4, Window::Hamming)?;
/// let mut psd = Vec::new();
/// welch.process(&[Complex32::default(); 640], &mut psd);
/// assert_eq!(psd.len(), 256);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Spectrum {
    fft: Fft,
    window: Vec<f32>,
    history: History<Complex32>,
    bins: Vec<Complex32>,
    power: Vec<f64>,
    scale: f64,
    averages: usize,
    frames: usize,
    hop: usize,
    needed: usize,
}

impl Spectrum {
    /// Uses an N-sample window, a hop of 1..=N samples and a positive
    /// number of periodograms per output. Rejects zero-energy windows.
    pub fn new(
        rate: SampleRate,
        size: usize,
        hop: usize,
        averages: usize,
        window: Window,
    ) -> Result<Self, ConfigError> {
        if hop == 0 || hop > size || averages == 0 {
            return Err(ConfigError("Welch hop or averages"));
        }
        let window = window.weights(size)?;
        let energy: f64 = window.iter().map(|&w| f64::from(w).powi(2)).sum();
        if energy < f64::EPSILON {
            return Err(ConfigError("window energy"));
        }
        let scale = 1.0 / (energy * f64::from(rate.hz()) * averages as f64);
        Ok(Self {
            fft: Fft::new(size)?,
            window,
            history: History::new(size),
            bins: Vec::with_capacity(size),
            power: vec![0.0; size],
            scale,
            averages,
            frames: 0,
            hop,
            needed: size,
        })
    }

    fn accumulate(&mut self, out: &mut Vec<f64>) {
        self.bins.clear();
        // Windowing never changes the history reused by the next frame.
        let frame = self.history.samples().iter().rev().zip(&self.window);
        self.bins.extend(frame.map(|(&x, &w)| x * w));
        self.fft.transform_frame(&mut self.bins);
        for (sum, z) in self.power.iter_mut().zip(&self.bins) {
            *sum += f64::from(z.re).powi(2) + f64::from(z.im).powi(2);
        }
        self.frames += 1;
        if self.frames == self.averages {
            out.extend(self.power.iter().map(|p| p * self.scale));
            self.power.fill(0.0);
            self.frames = 0;
        }
    }
}

impl Block for Spectrum {
    type In = Complex32;
    type Out = f64;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<f64>) {
        for &x in input {
            self.history.push(x);
            self.needed -= 1;
            if self.needed == 0 {
                self.accumulate(out);
                self.needed = self.hop;
            }
        }
    }

    fn reset(&mut self) {
        self.needed = self.window.len();
        self.history.reset();
        self.frames = 0;
        self.power.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_averages_and_windows() -> Result<(), ConfigError> {
        let fs = SampleRate::new(1000)?;
        for (n, hop, k) in [(2, 1, 1), (8, 9, 1), (8, 0, 1), (8, 8, 0)] {
            assert!(Spectrum::new(fs, n, hop, k, Window::Blackman).is_err());
        }
        Ok(())
    }
}
