use crate::{Block, Complex32, ConfigError};

/// Static I/Q calibration. Assumes the measured quadrature component is
/// g × (Q cos θ + I sin θ) and the in-phase component is the reference.
///
/// ```
/// use modlib::{Block, Complex32, dsp::IqCorrection};
/// let mut y = Vec::new();
/// IqCorrection::new(2.0, 0.0)?.process(&[Complex32::new(1.0, 2.0)], &mut y);
/// assert_eq!(y[0].im, 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct IqCorrection {
    scale: f32,
    leakage: f32,
}

impl IqCorrection {
    /// Uses positive Q/I gain and phase error in radians strictly within ±π/2.
    pub fn new(gain: f64, phase: f64) -> Result<Self, ConfigError> {
        if !gain.is_finite()
            || gain <= 0.0
            || !phase.is_finite()
            || phase.abs() >= std::f64::consts::FRAC_PI_2
        {
            return Err(ConfigError("IQ imbalance"));
        }
        let scale = (1.0 / (gain * phase.cos())) as f32;
        if !scale.is_normal() {
            return Err(ConfigError("IQ correction scale"));
        }
        Ok(Self {
            scale,
            leakage: phase.tan() as f32,
        })
    }
}

impl Block for IqCorrection {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        out.extend(
            input
                .iter()
                .map(|x| Complex32::new(x.re, x.im * self.scale - x.re * self.leakage)),
        );
    }
    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn singular_calibrations_are_rejected() {
        for (g, p) in [
            (0.0, 0.0),
            (1.0, f64::NAN),
            (1.0, std::f64::consts::FRAC_PI_2),
            (f64::MIN_POSITIVE, 0.0),
        ] {
            assert!(IqCorrection::new(g, p).is_err());
        }
    }
}
