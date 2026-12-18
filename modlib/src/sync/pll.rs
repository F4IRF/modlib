use crate::ConfigError;
use std::f64::consts::{PI, TAU};

/// Second-order proportional-integral phase tracker with wrapped phase.
///
/// ```
/// use modlib::sync::Pll;
/// let mut pll = Pll::new(0.03, 0.707)?;
/// pll.update(0.2);
/// assert!(pll.phase() > 0.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Pll {
    alpha: f64,
    beta: f64,
    phase: f64,
    omega: f64,
    initial: (f64, f64),
}

fn wrap(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Pll {
    /// Designs the loop from normalized bandwidth in (0, 0.5] radians per
    /// update and damping in (0, 4]. A common damping is 1/√2.
    pub fn new(bandwidth: f64, damping: f64) -> Result<Self, ConfigError> {
        if !(bandwidth > 0.0 && bandwidth <= 0.5 && damping > 0.0 && damping <= 4.0) {
            return Err(ConfigError("loop parameters"));
        }
        let denominator = 1.0 + 2.0 * damping * bandwidth + bandwidth * bandwidth;
        Ok(Self {
            alpha: 4.0 * damping * bandwidth / denominator,
            beta: 4.0 * bandwidth * bandwidth / denominator,
            phase: 0.0,
            omega: 0.0,
            initial: (0.0, 0.0),
        })
    }
    /// Sets the initial phase and angular frequency, both in radians.
    /// This reference is restored by [Self::reset].
    pub fn seed(&mut self, phase: f64, omega: f64) -> Result<(), ConfigError> {
        if !phase.is_finite() || !(-PI..=PI).contains(&omega) {
            return Err(ConfigError("loop seed"));
        }
        self.initial = (wrap(phase), omega);
        self.reset();
        Ok(())
    }
    /// Phase predicted for the next input.
    pub fn phase(&self) -> f64 {
        self.phase
    }
    /// Estimated angular frequency in radians per update.
    pub fn frequency(&self) -> f64 {
        self.omega
    }
    /// Advances one step. Missing observations coast at the previous frequency.
    pub fn update(&mut self, error: f64) {
        let e = if error.is_finite() { wrap(error) } else { 0.0 };
        self.omega = (self.omega + self.beta * e).clamp(-PI, PI);
        self.phase = wrap(self.phase + self.omega + self.alpha * e);
    }
    /// Resets both integrators.
    pub fn reset(&mut self) {
        (self.phase, self.omega) = self.initial;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_holdover() -> Result<(), ConfigError> {
        assert!(Pll::new(0.0, 0.7).is_err());
        assert!(Pll::new(0.1, f64::NAN).is_err());
        let mut pll = Pll::new(0.05, 0.707)?;
        assert!(pll.seed(0.0, 4.0).is_err());
        pll.seed(0.25, 0.5)?;
        pll.update(f64::NAN);
        assert_eq!(pll.phase(), 0.75);
        pll.reset();
        assert_eq!(pll.phase(), 0.25);
        Ok(())
    }
}
