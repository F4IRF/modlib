use super::Pll;
use crate::{Block, Complex32, ConfigError, digital::Constellation};

/// Phase-error detector. Costas detectors retain a half-turn (BPSK) or
/// quarter-turn (QPSK) ambiguity that a reference symbol can resolve.
///
/// ```
/// use modlib::sync::{CarrierRecovery, Detector};
/// let loop_filter = CarrierRecovery::new(Detector::Costas2, 0.02)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub enum Detector {
    /// Unmodulated carrier or residual AM carrier.
    Tone,
    /// Real-axis BPSK or DSB-SC.
    Costas2,
    /// QPSK centered in the quadrants.
    Costas4,
    /// Track residual error relative to the nearest signal point.
    Decision(Constellation),
}

/// Derotates IQ and closes the phase loop on each sample or symbol.
/// See Costas, *Synchronous communications* (1956).
///
/// ```
/// use modlib::sync::{CarrierRecovery, Detector};
/// let mut rx = CarrierRecovery::new(Detector::Tone, 0.03)?;
/// rx.seed(0.0, 0.01)?;
/// assert_eq!(rx.frequency(), 0.01);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct CarrierRecovery {
    pll: Pll,
    detector: Detector,
}

impl CarrierRecovery {
    /// Uses damping 1/√2. Bandwidth is in radians per input sample.
    pub fn new(detector: Detector, bandwidth: f64) -> Result<Self, ConfigError> {
        Ok(Self {
            pll: Pll::new(bandwidth, std::f64::consts::FRAC_1_SQRT_2)?,
            detector,
        })
    }
    /// Initial phase and angular frequency, both in radians.
    pub fn seed(&mut self, phase: f64, omega: f64) -> Result<(), ConfigError> {
        self.pll.seed(phase, omega)
    }
    /// Estimated offset in radians per input sample.
    pub fn frequency(&self) -> f64 {
        self.pll.frequency()
    }
    /// Corrects a sample. Erasures advance the oscillator without feedback.
    pub fn correct(&mut self, x: Complex32) -> Complex32 {
        if !x.is_finite() || x == Complex32::default() {
            self.pll.update(0.0);
            return Complex32::default();
        }
        let z = x * Complex32::from_polar(1.0, -(self.pll.phase() as f32));
        let target = match &self.detector {
            Detector::Tone => Complex32::new(1.0, 0.0),
            Detector::Costas2 => Complex32::new(z.re.signum(), 0.0),
            Detector::Costas4 => Complex32::new(z.re.signum(), z.im.signum()),
            Detector::Decision(map) => map.decide(z).and_then(|i| map.point(i)).unwrap_or_default(),
        };
        let product = z * target.conj();
        self.pll.update(if product == Complex32::default() {
            0.0
        } else {
            f64::from(product.arg())
        });
        z
    }

    /// Blind PSK frequency estimate from the lag-one correlation of
    /// normalized Mth powers. Unambiguous for |ω| < π/M at symbol rate.
    pub fn estimate_psk(input: &[Complex32], order: u32) -> Option<f64> {
        if !(2..=1024).contains(&order) {
            return None;
        }
        let mut sum = num_complex::Complex64::default();
        for pair in input.windows(2) {
            let delta = f64::from(pair[1].arg()) - f64::from(pair[0].arg());
            if pair
                .iter()
                .all(|z| z.is_finite() && *z != Complex32::default())
            {
                sum += num_complex::Complex64::from_polar(1.0, delta * f64::from(order));
            }
        }
        (sum.norm() > 1e-12).then(|| sum.arg() / f64::from(order))
    }
}
impl Block for CarrierRecovery {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        out.extend(input.iter().map(|&x| self.correct(x)));
    }
    fn reset(&mut self) {
        self.pll.reset();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_signal_and_phase_reference() -> Result<(), ConfigError> {
        assert_eq!(CarrierRecovery::estimate_psk(&[], 2), None);
        assert_eq!(CarrierRecovery::estimate_psk(&[], 0), None);
        let mut c = CarrierRecovery::new(Detector::Tone, 0.02)?;
        c.seed(std::f64::consts::FRAC_PI_2, 0.0)?;
        assert_eq!(
            c.correct(Complex32::new(f32::NAN, 0.0)),
            Complex32::default()
        );
        assert!((c.correct(Complex32::new(0.0, 1.0)) - 1.0).norm() < 1e-6);
        Ok(())
    }
}
