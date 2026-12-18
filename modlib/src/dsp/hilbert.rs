use super::{Fir, firdes::Window};
use crate::{Block, Complex32, ConfigError};
use std::f64::consts::PI;

/// Analytic signal from real samples. A Blackman-windowed Hilbert FIR
/// supplies Q while I is delayed to match. The ideal impulse is 2/(πn)
/// at odd n and zero at even n. Rejection deteriorates near DC and Nyquist.
///
/// ```
/// use modlib::{Block, dsp::Hilbert};
/// let mut y = Vec::new();
/// Hilbert::new(63)?.process(&[1.0; 64], &mut y);
/// assert_eq!(y[31].re, 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Hilbert {
    quadrature: Fir<f32>,
    delay: Vec<f32>,
    position: usize,
}

impl Hilbert {
    pub(crate) fn analytic(&mut self, x: f32) -> Complex32 {
        let i = std::mem::replace(&mut self.delay[self.position], x);
        self.position = (self.position + 1) % self.delay.len();
        Complex32::new(i, self.quadrature.filter(x))
    }
    /// Selects an odd length of 5 to 2²⁰−1. Latency is (length − 1)/2.
    pub fn new(len: usize) -> Result<Self, ConfigError> {
        if len < 5 || len % 2 == 0 {
            return Err(ConfigError("Hilbert length"));
        }
        let mut taps = Window::Blackman.weights(len)?;
        let delay = len / 2;
        for (k, h) in taps.iter_mut().enumerate() {
            let n = k as isize - delay as isize;
            *h *= if n % 2 == 0 {
                0.0
            } else {
                (2.0 / (PI * n as f64)) as f32
            };
        }
        Ok(Self {
            quadrature: Fir::new(&taps)?,
            delay: vec![0.0; delay],
            position: 0,
        })
    }
}

impl Block for Hilbert {
    type In = f32;
    type Out = Complex32;
    fn process(&mut self, input: &[f32], out: &mut Vec<Complex32>) {
        for &x in input {
            out.push(self.analytic(x));
        }
    }
    fn reset(&mut self) {
        self.quadrature.reset();
        self.delay.fill(0.0);
        self.position = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_phase_delay_and_odd_symmetry() -> Result<(), ConfigError> {
        assert!(Hilbert::new(8).is_err());
        let mut x = [0.0; 31];
        x[0] = 1.0;
        let mut y = Vec::new();
        Hilbert::new(31)?.process(&x, &mut y);
        assert_eq!(y[15], Complex32::new(1.0, 0.0));
        for n in 0..15 {
            assert_eq!(y[n].im, -y[30 - n].im);
        }
        Ok(())
    }
}
