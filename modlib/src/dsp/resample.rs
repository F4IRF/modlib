use super::{
    Sample,
    fir::{History, fir_dot},
    firdes::{Window, sinc},
};
use crate::{Block, ConfigError};

/// Causal polyphase rate converter. The output clock runs at L/M times
/// the input rate and starts at time zero with zero-padded input history.
/// The Blackman-windowed sinc passes the inner 80% of the smaller Nyquist
/// band. A bounded bank interpolates adjacent phases for large L.
///
/// ```
/// use modlib::{Block, dsp::Resampler};
/// let mut r = Resampler::new(160, 147)?;
/// let mut out = Vec::new();
/// r.process(&[0.0_f32; 441], &mut out);
/// assert_eq!(out.len(), 480);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Resampler<T> {
    history: History<T>,
    phases: Vec<Vec<f32>>,
    up: u64,
    down: u64,
    next: u64,
}

impl<T: Sample> Resampler<T> {
    /// Exact integer L/M clock. Both terms must be positive. The ratio
    /// must be between 1/256 and 256 to bound filter size and expansion.
    pub fn new(up: u32, down: u32) -> Result<Self, ConfigError> {
        Self::build(u64::from(up), u64::from(down), 0.9, 256)
    }

    /// Approximates an arbitrary output/input ratio in [1/256, 256]
    /// to the nearest multiple of 2⁻⁴⁴. The clock uses integer arithmetic
    /// after construction, including across chunk boundaries.
    pub fn fractional(ratio: f64) -> Result<Self, ConfigError> {
        if !(1.0 / 256.0..=256.0).contains(&ratio) {
            return Err(ConfigError("resampling ratio"));
        }
        const SCALE: u64 = 1 << 44;
        Self::build((ratio * SCALE as f64).round() as u64, SCALE, 0.9, 256)
    }

    // A channel with a guard band can center the transition at Nyquist.
    // In particular, repeated 2 MS/s PPM pulses need energy at 1 MHz.
    pub(super) fn channel(up: u32, down: u32) -> Result<Self, ConfigError> {
        // The channel selector also accepts wideband captures. A 30.72
        // MS/s Pluto recording needs factors of 640 (Bell 202) and 400 (AIS).
        Self::build(u64::from(up), u64::from(down), 1.0, 2048)
    }

    fn build(up: u64, down: u64, cutoff: f64, max_decimation: u32) -> Result<Self, ConfigError> {
        let ratio = up as f64 / down as f64;
        if !(1.0 / f64::from(max_decimation)..=256.0).contains(&ratio) {
            return Err(ConfigError("resampling ratio"));
        }
        let (mut a, mut b) = (up, down);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let (up, down) = (up / a, down / a);
        let bandwidth = ratio.min(1.0);
        let delay = (40.0 / bandwidth).ceil() as usize;
        let len = 2 * delay + 1;
        // Match the existing worst-case bank size at 256:1. Longer filters
        // need fewer fractional phases because the passband is narrower.
        const MAX_TAPS: usize = (2 * 40 * 256 + 1) * (256 + 1);
        let count = up.min(256).min((MAX_TAPS / len - 1) as u64);
        let window = Window::Blackman.weights(len)?;
        let mut phases = Vec::new();
        for p in 0..=count {
            let frac = p as f64 / count as f64;
            let taps: Vec<_> = window
                .iter()
                .enumerate()
                .map(|(k, &w)| {
                    let t = k as f64 - delay as f64 + frac;
                    f64::from(w) * sinc(cutoff * bandwidth * t)
                })
                .collect();
            let gain: f64 = taps.iter().sum();
            phases.push(taps.into_iter().map(|h| (h / gain) as f32).collect());
        }
        Ok(Self {
            history: History::new(len),
            phases,
            up,
            down,
            next: 0,
        })
    }

    /// Group delay in input samples.
    pub fn delay(&self) -> usize {
        self.phases[0].len() / 2
    }

    // Load the FIR delay line before starting the output clock. This keeps
    // the first timestamp exact even for a non-integral rate conversion.
    pub(super) fn prime(&mut self, input: &[T]) {
        for &sample in input {
            self.history.push(sample);
        }
    }

    fn interpolate(&self) -> T {
        let pos = self.next * (self.phases.len() - 1) as u64;
        let index = (pos / self.up) as usize;
        let remainder = pos % self.up;
        let x = self.history.samples();
        let a = fir_dot(&self.phases[index], x);
        if remainder == 0 {
            return a;
        }
        let b = fir_dot(&self.phases[index + 1], x);
        a + (b - a) * (remainder as f32 / self.up as f32)
    }
}

impl<T: Sample> Block for Resampler<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        for &x in input {
            self.history.push(x);
            // Time of the next output in units of 1/L input samples.
            while self.next < self.up {
                out.push(self.interpolate());
                self.next += self.down;
            }
            self.next -= self.up;
        }
    }
    fn reset(&mut self) {
        self.history.reset();
        self.next = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratio_limits_and_lengths() -> Result<(), ConfigError> {
        for bad in [f64::NAN, f64::INFINITY, 0.0, -0.5] {
            assert!(Resampler::<f32>::fractional(bad).is_err());
        }
        for (l, m) in [(0, 1), (1, 0), (0, 0), (257, 1), (1, 257)] {
            assert!(Resampler::<f32>::new(l, m).is_err());
        }
        for (l, m) in [(4, 6), (3, 2), (1, 1), (257, 253)] {
            let mut out = Vec::new();
            Resampler::new(l, m)?.process(&[0.0; 100], &mut out);
            assert_eq!(out.len(), (100 * l).div_ceil(m) as usize);
        }
        Ok(())
    }
}
