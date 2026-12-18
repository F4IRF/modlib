use crate::{
    Block, Complex32, ConfigError, Demodulator, SampleRate, Symbol,
    dsp::{Fft, Nco},
};

pub(super) fn peak(bins: &[Complex32]) -> Symbol {
    let mut power = 0.0;
    let mut index = 0;
    for (k, z) in bins.iter().enumerate() {
        let p = z.norm_sqr();
        if p > power {
            power = p;
            index = k as Symbol;
        }
    }
    index
}

/// Noncoherent matched tone bank using one FFT per aligned symbol.
/// Pairs with rectangular [super::Cpfsk] with index h = 1. The input is
/// shifted so that the lowest tone falls at DC, including half-bin offsets.
///
/// ```
/// use modlib::{SampleRate, digital::MfskDemod};
/// let detector = MfskDemod::new(SampleRate::new(48000)?, 32, 8)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct MfskDemod {
    rate: SampleRate,
    shift: Nco,
    order: usize,
    fft: Fft,
    sps: usize,
    frame: Vec<Complex32>,
}
impl MfskDemod {
    /// Tones must fit inside the FFT. Supported alphabet sizes are 2..=256.
    pub fn new(rate: SampleRate, sps: usize, order: u16) -> Result<Self, ConfigError> {
        if !(2..=256).contains(&order) || usize::from(order) > sps {
            return Err(ConfigError("MFSK tones"));
        }
        let shift = Nco::new(
            rate,
            f64::from(rate.hz()) * f64::from(order - 1) / (2.0 * sps as f64),
        )?;
        Ok(Self {
            rate,
            shift,
            order: order.into(),
            fft: Fft::new(sps)?,
            sps,
            frame: Vec::with_capacity(sps),
        })
    }
}
impl Demodulator for MfskDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for MfskDemod {
    type In = Complex32;
    type Out = Symbol;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Symbol>) {
        for &x in input {
            self.frame.push(x * self.shift.next_sample());
            if self.frame.len() == self.sps {
                self.fft.transform_frame(&mut self.frame);
                out.push(peak(&self.frame[..self.order]));
                self.frame.clear();
            }
        }
    }
    fn reset(&mut self) {
        self.shift.reset();
        self.frame.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_overlapping_bins() -> Result<(), ConfigError> {
        let r = SampleRate::new(8000)?;
        assert!(MfskDemod::new(r, 4, 8).is_err());
        assert_eq!(peak(&[Complex32::default(); 4]), 0);
        Ok(())
    }
}
