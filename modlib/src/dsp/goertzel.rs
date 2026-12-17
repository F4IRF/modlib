use crate::{Block, ConfigError, SampleRate};
use std::f64::consts::TAU;

/// Single-frequency power detector for real samples. Emits |DFT(f)/N|²
/// per disjoint N-sample window. A coherent unit cosine away from DC and
/// Nyquist contributes 0.25 at its positive frequency.
///
/// ```
/// use modlib::{Block, SampleRate, dsp::Goertzel};
/// let mut power = Vec::new();
/// Goertzel::new(SampleRate::new(8000)?, 2000.0, 4)?
///     .process(&[1.0, 0.0, -1.0, 0.0], &mut power);
/// assert!((power[0] - 0.25).abs() < 1e-10);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Goertzel {
    coefficient: f64,
    length: usize,
    count: usize,
    s1: f64,
    s2: f64,
}

impl Goertzel {
    /// Frequency may be anywhere from DC to Nyquist, including between
    /// integer DFT bins. Set a window of at least two samples.
    pub fn new(rate: SampleRate, hz: f64, length: usize) -> Result<Self, ConfigError> {
        let f = hz / f64::from(rate.hz());
        if !(0.0..=0.5).contains(&f) || length < 2 {
            return Err(ConfigError("Goertzel frequency or length"));
        }
        Ok(Self {
            coefficient: 2.0 * (TAU * f).cos(),
            length,
            count: 0,
            s1: 0.0,
            s2: 0.0,
        })
    }
}

impl Block for Goertzel {
    type In = f32;
    type Out = f64;
    fn process(&mut self, input: &[f32], out: &mut Vec<f64>) {
        for &x in input {
            let s = f64::from(x) + self.coefficient * self.s1 - self.s2;
            self.s2 = self.s1;
            self.s1 = s;
            self.count += 1;
            if self.count == self.length {
                let p =
                    self.s1 * self.s1 + self.s2 * self.s2 - self.coefficient * self.s1 * self.s2;
                out.push(p.max(0.0) / (self.length as f64).powi(2));
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_and_dc() -> Result<(), ConfigError> {
        let fs = SampleRate::new(8000)?;
        assert!(Goertzel::new(fs, -1.0, 4).is_err());
        assert!(Goertzel::new(fs, 4001.0, 4).is_err());
        assert!(Goertzel::new(fs, 0.0, 0).is_err());
        let mut out = Vec::new();
        Goertzel::new(fs, 0.0, 8)?.process(&[1.0; 16], &mut out);
        assert_eq!(out, [1.0, 1.0]);
        Ok(())
    }
}
