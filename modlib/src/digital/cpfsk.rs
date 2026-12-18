use super::{Slicer, slicer::LevelClock};
use crate::{
    Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate, Symbol,
    analog::FmDiscriminator,
    dsp::{Fir, firdes},
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
enum Shape {
    Rectangular,
    Gaussian(f64),
    RootRaisedCosine(f64),
}

/// Continuous-phase frequency shift keying. Adjacent tones are spaced
/// h × symbol rate apart and labels increase with frequency. The
/// discriminator receiver expects centered IQ and known symbol boundaries.
///
/// ```
/// use modlib::{SampleRate, digital::Cpfsk};
/// let (tx, rx) = Cpfsk::msk()
///     .gaussian(0.3)
///     .link(SampleRate::new(48000)?, 8)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Cpfsk {
    order: u16,
    index: f64,
    shape: Shape,
}

impl Cpfsk {
    /// Builds a coherent MSK receiver using staggered half-sine arms.
    /// Assumes carrier phase is already corrected. Gaussian shaping uses
    /// the dominant pulse approximation, not sequence estimation.
    pub fn coherent_msk(
        self,
        rate: SampleRate,
        sps: usize,
    ) -> Result<(CpfskMod, MskDemod), ConfigError> {
        if self.order != 2 || self.index != 0.5 || matches!(self.shape, Shape::RootRaisedCosine(_))
        {
            return Err(ConfigError("coherent MSK pulse"));
        }
        let (tx, _) = self.link(rate, sps)?;
        let weights = (1..=sps)
            .map(|k| {
                Complex32::from_polar(1.0, std::f32::consts::FRAC_PI_2 * k as f32 / sps as f32)
            })
            .collect();
        let receiver = MskDemod {
            rate,
            weights,
            position: 0,
            delay: tx.delay,
            skip: tx.delay,
            axis: Complex32::new(1.0, 0.0),
            arms: Complex32::default(),
        };
        Ok((tx, receiver))
    }

    /// M tones with modulation index h, validated by [Self::link].
    pub fn new(order: u16, index: f64) -> Self {
        Self {
            order,
            index,
            shape: Shape::Rectangular,
        }
    }
    /// Binary minimum-shift keying with h = 1/2.
    pub fn msk() -> Self {
        Self::new(2, 0.5)
    }
    /// Gaussian frequency pulse over four symbols. Use BT = 0.3 for
    /// GMSK or 0.5 for a wider Gaussian response.
    pub fn gaussian(mut self, bt: f64) -> Self {
        self.shape = Shape::Gaussian(bt);
        self
    }
    /// Matched root-raised-cosine frequency pulses, e.g. for four-level FSK.
    pub fn rrc(mut self, rolloff: f64) -> Self {
        self.shape = Shape::RootRaisedCosine(rolloff);
        self
    }
    /// Creates an IQ pair for 2..=256 levels and 2..=1024 samples per
    /// symbol. The outer tone and worst-case RRC overshoot must fall
    /// strictly below Nyquist.
    pub fn link(self, rate: SampleRate, sps: usize) -> Result<(CpfskMod, CpfskDemod), ConfigError> {
        if !(2..=256).contains(&self.order)
            || !(2..=1024).contains(&sps)
            || !(self.index > 0.0 && self.index * f64::from(self.order - 1) < sps as f64)
        {
            return Err(ConfigError("CPFSK tone spacing"));
        }
        let unit = self.index * f64::from(rate.hz()) / (2.0 * sps as f64);
        if !(unit as f32).is_normal() {
            return Err(ConfigError("CPFSK deviation"));
        }
        let (pulse, matched, impulse) = match self.shape {
            Shape::Rectangular => (vec![1.0], vec![1.0], false),
            Shape::Gaussian(bt) => (firdes::gaussian(4, sps, bt)?, vec![1.0], false),
            Shape::RootRaisedCosine(alpha) => {
                let taps = firdes::rrc(16, sps, alpha)?;
                let sum = taps.iter().sum::<f32>();
                let gain = sps as f32 / sum;
                let tx: Vec<_> = taps.iter().map(|x| x * gain).collect();
                // Only every sps-th input is nonzero. The sum of absolute
                // taps for each phase bounds overshoot on any symbol sequence.
                let peak = (0..sps)
                    .map(|phase| {
                        tx[phase..]
                            .iter()
                            .step_by(sps)
                            .map(|&x| f64::from(x).abs())
                            .sum::<f64>()
                    })
                    .fold(0.0, f64::max);
                if !gain.is_normal()
                    || !peak.is_finite()
                    || peak * self.index * f64::from(self.order - 1) >= sps as f64
                {
                    return Err(ConfigError("RRC frequency overshoot"));
                }
                let rx = taps.iter().map(|x| x / gain).collect();
                (tx, rx, true)
            }
        };
        let delay = (pulse.len() + matched.len() - 2) / 2;
        let outer = f32::from(self.order - 1);
        let tx = CpfskMod {
            order: self.order,
            sps,
            phase: 0.0,
            scale: TAU * unit / f64::from(rate.hz()),
            filter: Fir::new(&pulse)?,
            impulse,
            delay,
        };
        let rx = CpfskDemod {
            disc: FmDiscriminator::new(rate),
            slicer: Slicer::new(self.order, -outer, outer)?,
            unit: unit as f32,
            matched: Fir::new(&matched)?,
            sps,
            impulse,
            delay,
            skip: delay,
            position: 0,
            sum: 0.0,
            first: true,
            clock: None,
        };
        Ok((tx, rx))
    }
}

/// Phase accumulator driven by shaped tone levels. Unknown labels
/// produce a zero frequency command, preserving phase continuity.
///
/// ```
/// use modlib::{Block, SampleRate, digital::Cpfsk};
/// let (mut tx, _) = Cpfsk::msk().link(SampleRate::new(48000)?, 8)?;
/// let mut y = Vec::new();
/// tx.process(&[0, 1], &mut y);
/// assert_eq!(y.len(), 16);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct CpfskMod {
    order: u16,
    sps: usize,
    phase: f64,
    scale: f64,
    filter: Fir<f32>,
    impulse: bool,
    delay: usize,
}
impl CpfskMod {
    fn emit(&mut self, level: f32) -> Complex32 {
        self.phase =
            (self.phase + self.scale * f64::from(self.filter.filter(level))).rem_euclid(TAU);
        Complex32::from_polar(1.0, self.phase as f32)
    }
    /// Completes the TX + RX group delay with zero frequency commands.
    pub fn drain(&mut self, out: &mut Vec<Complex32>) {
        for _ in 0..self.delay {
            out.push(self.emit(0.0));
        }
    }
}
impl Modulator for CpfskMod {}
impl Block for CpfskMod {
    type In = Symbol;
    type Out = Complex32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Complex32>) {
        for &label in input {
            let level = if label < self.order {
                2.0 * f32::from(label) - f32::from(self.order - 1)
            } else {
                0.0
            };
            for k in 0..self.sps {
                out.push(self.emit(if self.impulse && k != 0 { 0.0 } else { level }));
            }
        }
    }
    fn reset(&mut self) {
        self.phase = 0.0;
        self.filter.reset();
    }
}

/// Frequency discriminator with matched filtering and M-level decisions.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, digital::Cpfsk};
/// let (_, mut rx) = Cpfsk::msk().link(SampleRate::new(48000)?, 8)?;
/// let mut labels = Vec::new();
/// rx.process(&[Complex32::default(); 7], &mut labels);
/// assert!(labels.is_empty());
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct CpfskDemod {
    disc: FmDiscriminator,
    slicer: Slicer,
    unit: f32,
    matched: Fir<f32>,
    sps: usize,
    impulse: bool,
    delay: usize,
    skip: usize,
    position: usize,
    sum: f64,
    first: bool,
    clock: Option<LevelClock>,
}
impl CpfskDemod {
    /// Enables Gardner timing on matched frequency levels. This adds
    /// half a symbol plus two samples of lookahead after the matched
    /// filter. The default uses the configured fixed sampling phase.
    pub fn timing(mut self, bandwidth: f64) -> Result<Self, ConfigError> {
        let length = if self.impulse { 1 } else { self.sps };
        self.clock = Some(LevelClock::new(&self.slicer, self.sps, length, bandwidth)?);
        self.reset();
        Ok(self)
    }
}
impl Demodulator for CpfskDemod {
    fn sample_rate(&self) -> SampleRate {
        self.disc.sample_rate()
    }
}
impl Block for CpfskDemod {
    type In = Complex32;
    type Out = Symbol;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Symbol>) {
        for &x in input {
            let level = self.matched.filter(self.disc.update(x) / self.unit);
            if self.skip > 0 {
                self.skip -= 1;
                continue;
            }
            if let Some(clock) = &mut self.clock {
                if let Some(value) = clock.update(f64::from(level)) {
                    out.push(self.slicer.slice(value));
                }
                continue;
            }
            if self.impulse {
                if self.position == 0 {
                    out.push(self.slicer.slice(level));
                }
            } else {
                self.sum += f64::from(level);
                if self.position == self.sps - 1 {
                    let n = self.sps - usize::from(self.first && self.delay == 0);
                    out.push(self.slicer.slice((self.sum / n as f64) as f32));
                    self.sum = 0.0;
                    self.first = false;
                }
            }
            self.position = (self.position + 1) % self.sps;
        }
    }
    fn reset(&mut self) {
        self.disc.reset();
        self.slicer.reset();
        self.matched.reset();
        if let Some(clock) = &mut self.clock {
            clock.reset();
        }
        self.skip = self.delay;
        self.position = 0;
        self.sum = 0.0;
        self.first = true;
    }
}

/// Coherent half-sine MSK detector. Rotate the axes by π/2 per symbol.
/// At each boundary the sign change between the two weighted arms
/// identifies a negative phase increment. Operates on aligned IQ.
///
/// ```
/// use modlib::{SampleRate, digital::Cpfsk};
/// let (_, rx) = Cpfsk::msk().coherent_msk(SampleRate::new(48000)?, 8)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct MskDemod {
    rate: SampleRate,
    weights: Vec<Complex32>,
    position: usize,
    delay: usize,
    skip: usize,
    axis: Complex32,
    arms: Complex32,
}
impl Demodulator for MskDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for MskDemod {
    type In = Complex32;
    type Out = Symbol;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Symbol>) {
        for &x in input {
            if self.skip > 0 {
                self.skip -= 1;
                continue;
            }
            let y = x * self.axis.conj();
            let w = self.weights[self.position];
            self.arms.re += y.re * w.re;
            self.arms.im += y.im * w.im;
            self.position += 1;
            if self.position == self.weights.len() {
                out.push(u16::from(self.arms.re * self.arms.im >= 0.0));
                self.position = 0;
                self.arms = Complex32::default();
                self.axis = Complex32::new(-self.axis.im, self.axis.re);
            }
        }
    }
    fn reset(&mut self) {
        self.skip = self.delay;
        self.position = 0;
        self.arms = Complex32::default();
        self.axis = Complex32::new(1.0, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spacing_and_msk_phase() -> Result<(), ConfigError> {
        assert!(
            Cpfsk::new(4, 0.5)
                .coherent_msk(SampleRate::new(8000)?, 8)
                .is_err()
        );
        let rate = SampleRate::new(8000)?;
        for mode in [
            Cpfsk::new(0, 0.5),
            Cpfsk::new(4, 3.0),
            Cpfsk::new(4, 2.5).rrc(0.5),
            Cpfsk::new(2, f64::NAN),
            Cpfsk::msk().gaussian(0.0),
        ] {
            assert!(mode.link(rate, 8).is_err());
        }
        let (mut tx, _) = Cpfsk::msk().link(rate, 8)?;
        let mut y = Vec::new();
        tx.process(&[1, 0, 9], &mut y);
        assert!((y[7].im - 1.0).abs() < 1e-6);
        assert!((y[23].re - 1.0).abs() < 1e-6);
        Ok(())
    }
}
