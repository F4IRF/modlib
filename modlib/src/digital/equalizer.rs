use super::Constellation;
use crate::{Block, Complex32, ConfigError};
use std::collections::VecDeque;

#[derive(Clone, Debug)]
enum Mode {
    Training,
    Modulus(f32),
    Decision(Constellation),
}

/// Symbol-spaced adaptive complex FIR. Starts with a unity main tap.
/// Coefficients multiply samples directly. Adaptation uses a normalized
/// step size and conjugated input. Reset restores the initial unity filter.
///
/// ```
/// use modlib::{Complex32, digital::Equalizer};
/// let mut eq = Equalizer::lms(5, 0.1)?;
/// let desired = Complex32::new(1.0, 0.0);
/// eq.train(desired * 0.9, desired);
/// assert!(eq.taps()[0].re > 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Equalizer {
    taps: Vec<Complex32>,
    history: VecDeque<Complex32>,
    step: f32,
    mode: Mode,
}

impl Equalizer {
    /// Supervised normalized LMS. Use [Self::train] on a preamble, then
    /// [Block::process] to apply the frozen coefficients.
    pub fn lms(length: usize, step: f32) -> Result<Self, ConfigError> {
        if !(1..=4096).contains(&length) || !(0.0 < step && step <= 1.0) {
            return Err(ConfigError("equalizer length or step"));
        }
        let mut taps = vec![Complex32::default(); length];
        taps[0].re = 1.0;
        Ok(Self {
            history: vec![Complex32::default(); length].into(),
            taps,
            step,
            mode: Mode::Training,
        })
    }
    /// Blind constant-modulus adaptation. Target is E|x|⁴ / E|x|², equal to
    /// one for PSK. Phase ambiguity requires separate carrier recovery.
    pub fn cma(length: usize, step: f32, target: f32) -> Result<Self, ConfigError> {
        if !target.is_finite() || target <= 0.0 {
            return Err(ConfigError("CMA target"));
        }
        Ok(Self {
            mode: Mode::Modulus(target),
            ..Self::lms(length, step)?
        })
    }
    /// Switches to nearest-neighbor LMS without losing trained coefficients.
    pub fn directed(mut self, map: Constellation) -> Self {
        self.mode = Mode::Decision(map);
        self
    }
    /// Current coefficients, newest input first.
    pub fn taps(&self) -> &[Complex32] {
        &self.taps
    }
    /// Filters one input and adapts toward a known reference symbol.
    pub fn train(&mut self, x: Complex32, desired: Complex32) -> Complex32 {
        self.step(x, Some(desired))
    }
    /// Filters one input using the active blind, directed or frozen mode.
    pub fn filter(&mut self, x: Complex32) -> Complex32 {
        self.step(x, None)
    }

    fn step(&mut self, x: Complex32, desired: Option<Complex32>) -> Complex32 {
        self.history.pop_back();
        self.history.push_front(if x.is_finite() {
            x
        } else {
            Complex32::default()
        });
        let mut y = Complex32::default();
        let mut power = 1e-8;
        for (&h, &v) in self.taps.iter().zip(&self.history) {
            y += v * h;
            power += v.norm_sqr();
        }
        if !y.is_finite() || !power.is_finite() {
            return Complex32::default();
        }
        let error = if let Some(d) = desired {
            d - y
        } else {
            match &self.mode {
                Mode::Training => return y,
                Mode::Decision(map) => {
                    map.decide(y).and_then(|i| map.point(i)).unwrap_or_default() - y
                }
                Mode::Modulus(target) => y * ((*target - y.norm_sqr()) / (1.0 + y.norm_sqr())),
            }
        };
        let correction = error * (self.step / power);
        if correction.is_finite() {
            for (tap, v) in self.taps.iter_mut().zip(&self.history) {
                let next = *tap + correction * v.conj();
                if next.is_finite() {
                    *tap = next;
                }
            }
        }
        y
    }
}
impl Block for Equalizer {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        out.extend(input.iter().map(|&x| self.filter(x)));
    }
    fn reset(&mut self) {
        self.history.make_contiguous().fill(Complex32::default());
        self.taps.fill(Complex32::default());
        self.taps[0].re = 1.0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn step_bounds_and_reset() -> Result<(), ConfigError> {
        assert!(Equalizer::lms(0, 0.1).is_err());
        assert!(Equalizer::cma(1, 0.1, -1.0).is_err());
        let mut eq = Equalizer::lms(1, 0.25)?;
        let x = Complex32::new(0.5, 0.0);
        eq.train(x, x * 2.0);
        assert!(eq.filter(x).re > 0.5);
        eq.reset();
        assert_eq!(eq.filter(x), x);
        Ok(())
    }
}
