use super::Constellation;
use crate::{
    Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate, SoftBit, Symbol, dsp::Fft,
};

/// Generic unitary OFDM. +1 pilots occupy the supplied bins in natural
/// FFT order. All remaining bins carry symbols in increasing index order.
/// Empty pilot sets assume a calibrated channel.
///
/// ```
/// use modlib::digital::{Constellation, Ofdm};
/// let plan = Ofdm::new(64, 16, &[0, 16, 32, 48], Constellation::qam(16)?)?;
/// assert_eq!(plan.payload(), 60);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone)]
pub struct Ofdm {
    size: usize,
    prefix: usize,
    scale: f32,
    map: Constellation,
    data: Vec<usize>,
    pilots: Vec<usize>,
}
impl Ofdm {
    /// Finds the last strongest normalized cyclic-prefix repetition in a capture
    /// and returns (start of prefix, offset in radians/sample). Correct
    /// the offset with [crate::dsp::Mixer] before demodulating. Unambiguous
    /// within half a subcarrier spacing. Requires at least two prefix samples.
    pub fn synchronize(&self, iq: &[Complex32], threshold: f64) -> Option<(usize, f64)> {
        Self::repetition(iq, self.size, self.prefix, threshold)
    }

    /// Schmidl–Cox repeated-half timing metric for a training symbol with
    /// two identical halves, each `half` samples long. Selects the last strongest
    /// match. A cyclic prefix can give a plateau of equivalent positions.
    pub fn training_sync(iq: &[Complex32], half: usize, threshold: f64) -> Option<(usize, f64)> {
        Self::repetition(iq, half, half, threshold)
    }

    fn repetition(
        iq: &[Complex32],
        lag: usize,
        width: usize,
        threshold: f64,
    ) -> Option<(usize, f64)> {
        use num_complex::Complex64;
        if width < 2 || !(0.0 < threshold && threshold <= 1.0) || lag.checked_add(width)? > iq.len()
        {
            return None;
        }
        let pair = |k: usize| {
            let wide = |z: Complex32| Complex64::new(f64::from(z.re), f64::from(z.im));
            let (a, b) = (wide(iq[k]), wide(iq[k + lag]));
            (b * a.conj(), a.norm_sqr(), b.norm_sqr())
        };
        let (mut corr, mut left, mut right) = (Complex64::default(), 0.0, 0.0);
        let mut valid = 0;
        let mut best = 0.0;
        let mut result = None;
        for k in 0..iq.len() - lag {
            let (p, a, b) = pair(k);
            // A missing IQ sample invalidates only windows containing it.
            // Restart the rolling sums so NaNs cannot poison later bursts.
            if !a.is_finite() || !b.is_finite() {
                (corr, left, right) = (Complex64::default(), 0.0, 0.0);
                valid = 0;
                continue;
            }
            valid += 1;
            corr += p;
            left += a;
            right += b;
            if valid > width {
                let (p, a, b) = pair(k - width);
                corr -= p;
                left -= a;
                right -= b;
            }
            if valid >= width && left > 0.0 && right > 0.0 {
                let score = (corr.norm_sqr() / (left * right)).min(1.0);
                if score >= best && score >= threshold * threshold {
                    best = score;
                    result = Some((k + 1 - width, corr.arg() / lag as f64));
                }
            }
        }
        result
    }

    /// Validates FFT length, cyclic prefix and distinct pilot positions.
    pub fn new(
        size: usize,
        prefix: usize,
        pilots: &[usize],
        map: Constellation,
    ) -> Result<Self, ConfigError> {
        if !(2..=1 << 20).contains(&size) || prefix > size || pilots.len() >= size {
            return Err(ConfigError("OFDM dimensions"));
        }
        let mut used = vec![false; size];
        for &p in pilots {
            if p >= size || used[p] {
                return Err(ConfigError("OFDM pilot"));
            }
            used[p] = true;
        }
        let mut pilots = pilots.to_vec();
        pilots.sort_unstable();
        let data = (0..size).filter(|&i| !used[i]).collect();
        Ok(Self {
            size,
            prefix,
            scale: 1.0 / (size as f32).sqrt(),
            map,
            data,
            pilots,
        })
    }
    /// Number of modulation labels per complete OFDM symbol.
    pub fn payload(&self) -> usize {
        self.data.len()
    }
    /// Builds both ends. The LLR noise level is the complex variance
    /// before equalization.
    pub fn link(&self, rate: SampleRate, noise: f32) -> Result<(OfdmMod, OfdmDemod), ConfigError> {
        if !noise.is_finite() || noise <= 0.0 {
            return Err(ConfigError("OFDM noise variance"));
        }
        Ok((
            OfdmMod {
                plan: self.clone(),
                fft: Fft::new(self.size)?,
                bins: vec![Complex32::default(); self.size],
                pos: 0,
            },
            OfdmDemod {
                rate,
                plan: self.clone(),
                fft: Fft::new(self.size)?,
                frame: Vec::with_capacity(self.size),
                skip: self.prefix,
                noise,
            },
        ))
    }
    fn channel(&self, k: usize, bins: &[Complex32]) -> Complex32 {
        if self.pilots.is_empty() {
            return Complex32::new(1.0, 0.0);
        }
        let n = self.pilots.len();
        let next = self.pilots.partition_point(|&i| i < k);
        let left = self.pilots[(next + n - 1) % n];
        let right = self.pilots[next % n];
        if left == right {
            return bins[left];
        }
        let width = (right + self.size - left) % self.size;
        let t = ((k + self.size - left) % self.size) as f32 / width as f32;
        bins[left] * (1.0 - t) + bins[right] * t
    }
}

/// OFDM generator. Buffers partial frames until enough labels arrive.
/// Out-of-range labels leave the corresponding carrier empty.
///
/// ```
/// use modlib::{
///     Block, SampleRate,
///     digital::{Constellation, Ofdm},
/// };
/// let plan = Ofdm::new(8, 2, &[0], Constellation::psk(2, 0.0)?)?;
/// let (mut tx, _) = plan.link(SampleRate::new(8000)?, 1.0)?;
/// let mut y = Vec::new();
/// tx.process(&[0; 7], &mut y);
/// assert_eq!(y.len(), 10);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct OfdmMod {
    plan: Ofdm,
    fft: Fft,
    bins: Vec<Complex32>,
    pos: usize,
}
impl Modulator for OfdmMod {}
impl Block for OfdmMod {
    type In = Symbol;
    type Out = Complex32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Complex32>) {
        let p = &self.plan;
        for &label in input {
            self.bins[p.data[self.pos]] = p.map.point(label).unwrap_or_default().conj();
            self.pos += 1;
            if self.pos == p.payload() {
                for &i in &p.pilots {
                    self.bins[i] = Complex32::new(1.0, 0.0);
                }
                // IFFT(x) = conj(FFT(conj(x))) / N, with unitary scaling.
                self.fft.transform_frame(&mut self.bins);
                for z in &mut self.bins {
                    *z = z.conj() * p.scale;
                }
                out.extend_from_slice(&self.bins[p.size - p.prefix..]);
                out.extend_from_slice(&self.bins);
                self.pos = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.pos = 0;
    }
}

/// Strips aligned cyclic prefixes, estimates complex gain by circular
/// interpolation between pilots and outputs MSB-first soft bits. Deep
/// channel nulls emit erasures. The first input must start at the prefix.
///
/// ```
/// use modlib::{
///     SampleRate,
///     digital::{Constellation, Ofdm},
/// };
/// let plan = Ofdm::new(64, 16, &[], Constellation::qam(4)?)?;
/// let (_, rx) = plan.link(SampleRate::new(64000)?, 0.05)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct OfdmDemod {
    rate: SampleRate,
    plan: Ofdm,
    fft: Fft,
    frame: Vec<Complex32>,
    skip: usize,
    noise: f32,
}
impl Demodulator for OfdmDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for OfdmDemod {
    type In = Complex32;
    type Out = SoftBit;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<SoftBit>) {
        let p = &self.plan;
        for &z in input {
            if self.skip != 0 {
                self.skip -= 1;
                continue;
            }
            self.frame.push(z);
            if self.frame.len() == p.size {
                self.fft.transform_frame(&mut self.frame);
                for x in &mut self.frame {
                    *x *= p.scale;
                }
                for &k in &p.data {
                    let h = p.channel(k, &self.frame);
                    let gain = h.norm_sqr();
                    if gain > 1e-12 && gain.is_finite() {
                        p.map.demap(
                            self.frame[k] * h.conj() / gain,
                            (self.noise / gain).max(f32::MIN_POSITIVE),
                            out,
                        );
                    } else {
                        out.extend(std::iter::repeat_n(0.0, p.map.bits()));
                    }
                }
                self.frame.clear();
                self.skip = p.prefix;
            }
        }
    }
    fn reset(&mut self) {
        self.frame.clear();
        self.skip = self.plan.prefix;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_geometry_and_repeats_tail() -> Result<(), ConfigError> {
        assert!(Ofdm::training_sync(&[], usize::MAX, 0.8).is_none());
        assert!(Ofdm::training_sync(&[Complex32::default(); 8], 4, 0.8).is_none());
        let map = Constellation::psk(2, 0.0)?;
        for p in [&[0, 0][..], &[8], &[0, 1, 2, 3, 4, 5, 6, 7]] {
            assert!(Ofdm::new(8, 2, p, map.clone()).is_err());
        }
        let plan = Ofdm::new(8, 2, &[0], map)?;
        let rate = SampleRate::new(48000)?;
        assert!(plan.link(rate, 0.0).is_err());
        let (mut tx, mut rx) = plan.link(rate, 1.0)?;
        let mut x = Vec::new();
        tx.process(&[1; 7], &mut x);
        assert_eq!(&x[..2], &x[8..]);
        let mut y = Vec::new();
        rx.process(&[Complex32::default(); 10], &mut y);
        assert_eq!(y, [0.0; 7]);
        Ok(())
    }
}
