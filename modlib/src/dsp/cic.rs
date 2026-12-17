use super::Fir;
use crate::{Block, Complex32, ConfigError};
use num_complex::Complex64;

/// Compensated cascaded integrator-comb decimator for IQ (Hogenauer, 1981).
/// Each section applies the length-R comb before its integrator. This
/// equivalent moving-sum realization uses O(R × stages) memory to keep
/// floating-point integrators bounded. A three-tap output FIR cancels
/// quadratic passband droop near DC. The first output follows R inputs.
///
/// ```
/// use modlib::{Block, Complex32, dsp::Cic};
/// let mut y = Vec::new();
/// Cic::new(32, 3)?.process(&[Complex32::new(1.0, 0.0); 320], &mut y);
/// assert_eq!(y.len(), 10);
/// assert!((y[9].re - 1.0).abs() < 1e-6);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Cic {
    sections: Vec<Section>,
    factor: usize,
    phase: usize,
    scale: f64,
    compensation: Fir<Complex32>,
}

struct Section {
    delay: Vec<Complex64>,
    sum: Complex64,
}

impl Cic {
    /// Configures a decimation factor of 2 to 65536 and one to eight
    /// sections. Use more sections for stronger image suppression.
    pub fn new(factor: usize, stages: usize) -> Result<Self, ConfigError> {
        if !(2..=65536).contains(&factor) || !(1..=8).contains(&stages) {
            return Err(ConfigError("CIC factor or stages"));
        }
        let scale = 1.0 / factor as f64;
        let a = (stages as f64 * (1.0 - scale * scale) / 24.0) as f32;
        let compensation = Fir::new(&[-a, 1.0 + 2.0 * a, -a])?;
        let sections = (0..stages)
            .map(|_| Section {
                delay: vec![Complex64::default(); factor],
                sum: Complex64::default(),
            })
            .collect();
        Ok(Self {
            sections,
            factor,
            phase: 0,
            scale,
            compensation,
        })
    }
}

impl Block for Cic {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &sample in input {
            let mut x = if sample.is_finite() {
                Complex64::new(f64::from(sample.re), f64::from(sample.im))
            } else {
                Complex64::default()
            };
            for section in &mut self.sections {
                let old = std::mem::replace(&mut section.delay[self.phase], x);
                section.sum += x - old;
                x = section.sum * self.scale;
            }
            self.phase += 1;
            if self.phase == self.factor {
                self.phase = 0;
                out.push(
                    self.compensation
                        .filter(Complex32::new(x.re as f32, x.im as f32)),
                );
            }
        }
    }

    fn reset(&mut self) {
        for section in &mut self.sections {
            section.delay.fill(Complex64::default());
            section.sum = Complex64::default();
        }
        self.phase = 0;
        self.compensation.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_geometry_and_preserves_dc() -> Result<(), ConfigError> {
        for (r, n) in [(0, 1), (usize::MAX, 1), (16, 0), (2, 9)] {
            assert!(Cic::new(r, n).is_err());
        }
        let mut y = Vec::new();
        let x = Complex32::new(0.25, -0.5);
        Cic::new(32, 4)?.process(&[x; 1024], &mut y);
        assert!(y[6..].iter().all(|&z| (z - x).norm() < 1e-6));
        Ok(())
    }
}
