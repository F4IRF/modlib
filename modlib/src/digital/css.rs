use super::mfsk::peak;
use crate::{Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate, Symbol, dsp::Fft};
use std::f64::consts::PI;

fn chirp(sf: u8) -> Result<Vec<Complex32>, ConfigError> {
    if !(7..=12).contains(&sf) {
        return Err(ConfigError("spreading factor"));
    }
    let n = 1usize << sf;
    Ok((0..n)
        .map(|i| {
            let k = i as f64;
            let (s, c) = (PI * k * (k / n as f64 - 1.0)).sin_cos();
            Complex32::new(c as f32, s as f32)
        })
        .collect())
}

/// Cyclic chirp spread spectrum at one complex sample per chip. The
/// waveform sample rate equals the desired bandwidth. Each label selects
/// the cyclic shift modulo 2^SF. No packet coding is applied.
///
/// ```
/// use modlib::{Block, digital::CssMod};
/// let mut y = Vec::new();
/// CssMod::new(7)?.process(&[37], &mut y);
/// assert_eq!(y.len(), 128);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct CssMod(Vec<Complex32>);
impl CssMod {
    /// Precomputes one upchirp for spreading factor 7..=12.
    pub fn new(sf: u8) -> Result<Self, ConfigError> {
        chirp(sf).map(Self)
    }
}
impl Modulator for CssMod {}
impl Block for CssMod {
    type In = Symbol;
    type Out = Complex32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Complex32>) {
        for &label in input {
            let shift = usize::from(label) % self.0.len();
            let phase = self.0[shift].conj();
            out.extend(
                self.0[shift..]
                    .iter()
                    .chain(&self.0[..shift])
                    .map(|&z| z * phase),
            );
        }
    }
    fn reset(&mut self) {}
}

/// Dechirps aligned symbols and selects the strongest FFT bin. Feed IQ
/// at the occupied bandwidth with carrier and symbol boundaries corrected.
///
/// ```
/// use modlib::{SampleRate, digital::CssDemod};
/// let rx = CssDemod::new(SampleRate::new(125000)?, 9)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct CssDemod {
    bandwidth: SampleRate,
    reference: Vec<Complex32>,
    fft: Fft,
    frame: Vec<Complex32>,
}
impl CssDemod {
    /// Configures the sample rate and spreading factor 7..=12.
    pub fn new(bandwidth: SampleRate, sf: u8) -> Result<Self, ConfigError> {
        let reference = chirp(sf)?;
        let n = reference.len();
        Ok(Self {
            bandwidth,
            reference,
            fft: Fft::new(n)?,
            frame: Vec::with_capacity(n),
        })
    }
}
impl Demodulator for CssDemod {
    fn sample_rate(&self) -> SampleRate {
        self.bandwidth
    }
}
impl Block for CssDemod {
    type In = Complex32;
    type Out = Symbol;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Symbol>) {
        for &z in input {
            self.frame.push(z * self.reference[self.frame.len()].conj());
            if self.frame.len() == self.reference.len() {
                self.fft.transform_frame(&mut self.frame);
                out.push(peak(&self.frame));
                self.frame.clear();
            }
        }
    }
    fn reset(&mut self) {
        self.frame.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sf_and_phase_origin() -> Result<(), ConfigError> {
        assert!(CssMod::new(6).is_err());
        assert!(CssMod::new(13).is_err());
        let mut y = Vec::new();
        CssMod::new(7)?.process(&[1, 129], &mut y);
        assert_eq!(&y[..128], &y[128..]);
        assert!((y[0] - 1.0).norm() < 1e-6);
        Ok(())
    }
}
