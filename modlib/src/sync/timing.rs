use crate::{Block, Complex32, ConfigError};
use std::collections::VecDeque;

/// Timing error detector for a matched-filter output.
///
/// ```
/// use modlib::sync::{TimingDetector, TimingRecovery};
/// let loop_filter = TimingRecovery::new(4.0, TimingDetector::Gardner, 0.015)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub enum TimingDetector {
    /// Non-data-aided midpoint detector.
    Gardner,
    /// Decision-directed sign detector for PSK with carrier removed.
    MuellerMuller,
    /// Compare energy a quarter symbol before and after the decision.
    EarlyLate,
}

/// Symbol clock with a cubic Farrow interpolator and a second-order loop.
/// Input should have roughly unit symbol energy. The first nominal symbol
/// is at input index zero. Half a symbol plus two samples of lookahead
/// are needed. The tracked period is bounded to ±2% of nominal.
///
/// ```
/// use modlib::sync::{TimingDetector, TimingRecovery};
/// let rx = TimingRecovery::new(4.0, TimingDetector::Gardner, 0.01)?;
/// assert_eq!(rx.period(), 4.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct TimingRecovery {
    history: VecDeque<Complex32>,
    detector: TimingDetector,
    nominal: f64,
    period: f64,
    until: f64,
    alpha: f64,
    beta: f64,
    previous: Option<Complex32>,
}

fn dot(x: Complex32, y: Complex32) -> f32 {
    x.re * y.re + x.im * y.im
}
fn sign(z: Complex32) -> Complex32 {
    Complex32::new(z.re.signum(), z.im.signum())
}

impl TimingRecovery {
    /// Accepts 2 to 4096 samples per symbol, including fractional periods.
    /// Bandwidth in [0, 0.1] is normalized to the symbol rate. Zero freezes
    /// the clock while retaining fractional interpolation.
    pub fn new(sps: f64, detector: TimingDetector, bandwidth: f64) -> Result<Self, ConfigError> {
        if !(2.0..=4096.0).contains(&sps) || !(0.0..=0.1).contains(&bandwidth) {
            return Err(ConfigError("symbol clock"));
        }
        Ok(Self {
            history: vec![Complex32::default(); sps.ceil() as usize * 2 + 8].into(),
            detector,
            nominal: sps,
            period: sps,
            until: 0.0,
            alpha: 2.0 * bandwidth * sps,
            beta: bandwidth * bandwidth * sps,
            previous: None,
        })
    }
    /// Current samples per recovered symbol.
    pub fn period(&self) -> f64 {
        self.period
    }

    // Interpolate in increasing sample age. The event is delayed enough
    // for the latest tap and the bounded period fits the circular history.
    fn sample(&self, age: f64) -> Complex32 {
        let k = age.floor() as usize;
        let t = (age - k as f64) as f32;
        let [a, b, c, d] = [k - 1, k, k + 1, k + 2].map(|i| self.history[i]);
        let linear = (c - a) * 0.5;
        let quadratic = a - b * 2.5 + c * 2.0 - d * 0.5;
        let cubic = ((b - c) * 3.0 + d - a) * 0.5;
        b + (linear + (quadratic + cubic * t) * t) * t
    }

    /// Advances one input sample. Returns a symbol when its interpolation
    /// neighborhood is complete.
    pub fn update(&mut self, x: Complex32) -> Option<Complex32> {
        self.history.pop_back();
        self.history.push_front(if x.is_finite() {
            x
        } else {
            Complex32::default()
        });
        let age = -self.until;
        self.until -= 1.0;
        let half = self.period * 0.5;
        if age < half + 2.0 {
            return None;
        }
        let y = self.sample(age);
        let e = self.previous.map_or(0.0, |prev| match self.detector {
            TimingDetector::Gardner => dot(prev - y, self.sample(age + half)),
            TimingDetector::MuellerMuller => dot(sign(prev), y) - dot(sign(y), prev),
            TimingDetector::EarlyLate => {
                self.sample(age - half * 0.5).norm_sqr() - self.sample(age + half * 0.5).norm_sqr()
            }
        });
        let error = if e.is_finite() {
            f64::from(e).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.period =
            (self.period + self.beta * error).clamp(0.98 * self.nominal, 1.02 * self.nominal);
        self.until += self.period + self.alpha * error;
        self.previous = Some(y);
        Some(y)
    }
}

impl Block for TimingRecovery {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        out.extend(input.iter().filter_map(|&x| self.update(x)));
    }
    fn reset(&mut self) {
        self.history.make_contiguous().fill(Complex32::default());
        self.previous = None;
        self.until = 0.0;
        self.period = self.nominal;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_linear_ramp() -> Result<(), ConfigError> {
        assert!(TimingRecovery::new(f64::NAN, TimingDetector::Gardner, 0.01).is_err());
        let mut clock = TimingRecovery::new(2.5, TimingDetector::Gardner, 0.0)?;
        let x: Vec<_> = (0..200).map(|k| Complex32::new(k as f32, 0.0)).collect();
        let mut y = Vec::new();
        clock.process(&x, &mut y);
        assert_eq!(y.len(), 79);
        for (k, z) in y.iter().enumerate() {
            assert_eq!(z.re, k as f32 * 2.5);
        }
        Ok(())
    }
}
