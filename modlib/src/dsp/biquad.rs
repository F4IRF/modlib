use super::{Sample, power::smoothing};
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Second-order IIR in transposed direct form II. Real coefficients work
/// on both audio and complex samples. Non-finite state is cleared to zero.
///
/// ```
/// use modlib::{Block, SampleRate, dsp::Biquad};
/// let mut y = Vec::new();
/// Biquad::deemphasis(SampleRate::new(48000)?, 50e-6)?.process(&[1.0; 100], &mut y);
/// assert!(y[99] > 0.99);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Biquad<T> {
    b: [f32; 3],
    a: [f32; 2],
    z1: T,
    z2: T,
}

impl<T: Sample> Biquad<T> {
    /// Numerator b0 + b1 z⁻¹ + b2 z⁻² over 1 + a1 z⁻¹ + a2 z⁻².
    /// Requires finite coefficients and both poles inside the unit circle.
    pub fn new(b: [f32; 3], a: [f32; 2]) -> Result<Self, ConfigError> {
        let [a1, a2] = a.map(f64::from);
        // Second-order Jury stability conditions for a real denominator.
        if !(b.iter().all(|v| v.is_finite()) && a2.abs() < 1.0 && a1.abs() < 1.0 + a2) {
            return Err(ConfigError("biquad coefficients"));
        }
        Ok(Self {
            b,
            a,
            z1: T::default(),
            z2: T::default(),
        })
    }

    /// FM de-emphasis with a matched exponential pole. Specify the
    /// time constant in seconds, e.g. 50e-6 or 75e-6.
    pub fn deemphasis(rate: SampleRate, seconds: f64) -> Result<Self, ConfigError> {
        let alpha = smoothing(rate, seconds)? as f32;
        Self::new([alpha, 0.0, 0.0], [alpha - 1.0, 0.0])
    }
}

impl<T: Sample + Into<Complex32>> Block for Biquad<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        for &x in input {
            let y = x * self.b[0] + self.z1;
            self.z1 = x * self.b[1] - y * self.a[0] + self.z2;
            self.z2 = x * self.b[2] - y * self.a[1];
            if y.into().is_finite() && self.z1.into().is_finite() && self.z2.into().is_finite() {
                out.push(y);
            } else {
                self.reset();
                out.push(T::default());
            }
        }
    }
    fn reset(&mut self) {
        self.z1 = T::default();
        self.z2 = T::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stability_and_recovery() -> Result<(), ConfigError> {
        for a in [[1.1, 0.0], [0.0, 1.0], [0.7, -0.5], [f32::NAN, 0.0]] {
            assert!(Biquad::<f32>::new([1.0, 0.0, 0.0], a).is_err());
        }
        let mut y = Vec::new();
        Biquad::new([1.0, 0.0, 0.0], [0.0, 0.5])?.process(&[1.0, 0.0, 0.0, f32::NAN, 0.0], &mut y);
        assert_eq!(y, [1.0, 0.0, -0.5, 0.0, 0.0]);
        Ok(())
    }
}
