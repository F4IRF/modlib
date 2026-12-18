use crate::{Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate};
use num_complex::Complex64;

fn validate(code: &[i8]) -> Result<Vec<f32>, ConfigError> {
    if code.len() < 2 || code.iter().any(|&v| v != 1 && v != -1) {
        return Err(ConfigError("bipolar spreading code"));
    }
    Ok(code.iter().map(|&v| f32::from(v)).collect())
}

/// Direct-sequence spreading of complex constellation points. Supply one
/// bipolar code period, repeated for each symbol at one sample per chip.
///
/// ```
/// use modlib::{Block, Complex32, digital::DsssSpreader};
/// let mut y = Vec::new();
/// DsssSpreader::new(&[1, 1, -1])?.process(&[Complex32::new(1.0, 0.0)], &mut y);
/// assert_eq!(y[2].re, -1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct DsssSpreader(Vec<f32>);
impl DsssSpreader {
    /// Copies a code of two or more chips, each −1 or +1.
    pub fn new(code: &[i8]) -> Result<Self, ConfigError> {
        validate(code).map(Self)
    }
}
impl Modulator for DsssSpreader {}
impl Block for DsssSpreader {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            out.extend(self.0.iter().map(|&chip| x * chip));
        }
    }
    fn reset(&mut self) {}
}

/// Despreads aligned chips by normalized correlation. The output is one
/// IQ point per code period, suitable for a symbol-rate [super::LinearDemod].
///
/// ```
/// use modlib::{SampleRate, digital::DsssDespreader};
/// let rx = DsssDespreader::new(SampleRate::new(11000000)?, &[1, -1, 1])?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct DsssDespreader {
    rate: SampleRate,
    code: Vec<f32>,
    position: usize,
    sum: Complex64,
}
impl DsssDespreader {
    /// Uses the incoming chip rate and the transmitter's bipolar code.
    pub fn new(rate: SampleRate, code: &[i8]) -> Result<Self, ConfigError> {
        Ok(Self {
            rate,
            code: validate(code)?,
            position: 0,
            sum: Complex64::default(),
        })
    }
}
impl Demodulator for DsssDespreader {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for DsssDespreader {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            self.sum += Complex64::new(f64::from(x.re), f64::from(x.im))
                * f64::from(self.code[self.position]);
            self.position += 1;
            if self.position == self.code.len() {
                let z = self.sum / self.position as f64;
                out.push(Complex32::new(z.re as f32, z.im as f32));
                self.reset();
            }
        }
    }
    fn reset(&mut self) {
        self.position = 0;
        self.sum = Complex64::default();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_bipolar_codes() {
        for code in [&[][..], &[1], &[1, 0, -1]] {
            assert!(DsssSpreader::new(code).is_err());
        }
    }
}
