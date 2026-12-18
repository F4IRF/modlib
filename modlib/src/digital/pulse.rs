use super::{Slicer, slicer::LevelClock};
use crate::{Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate, Symbol};

/// Envelope and time-domain pulse alphabets. Symbol zero occupies the
/// first slot for PPM. Symbol boundaries are assumed known.
///
/// ```
/// use modlib::{SampleRate, digital::Pulse};
/// let (tx, rx) = Pulse::Ppm(2).link(SampleRate::new(2000000)?, 2)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub enum Pulse {
    /// On-off keying at amplitudes 0 and 1.
    Ook,
    /// Uniform amplitudes from zero to one.
    Ask(u16),
    /// One active slot among M positions.
    Ppm(u16),
    /// Binary pulse widths in samples, starting at each symbol boundary.
    Pwm {
        /// Active samples for zero.
        short: usize,
        /// Active samples for one.
        long: usize,
    },
}

impl Pulse {
    /// Configures both ends with 1 to 65536 samples per symbol.
    pub fn link(self, rate: SampleRate, sps: usize) -> Result<(PulseMod, PulseDemod), ConfigError> {
        if !(1..=65536).contains(&sps) {
            return Err(ConfigError("pulse duration"));
        }
        let (levels, slot) = match self {
            Self::Ask(n) => (n, sps),
            Self::Ook => (2, sps),
            Self::Ppm(n) if n >= 2 && sps % usize::from(n) == 0 => (n, sps / usize::from(n)),
            Self::Pwm { short, long } if short > 0 && short < long && long <= sps => (2, sps),
            _ => return Err(ConfigError("pulse geometry")),
        };
        let slicer = Slicer::new(levels, 0.0, 1.0)?;
        Ok((
            PulseMod {
                mode: self,
                sps,
                slot,
                levels,
            },
            PulseDemod {
                mode: self,
                rate,
                sps,
                slot,
                slicer,
                clock: None,
                position: 0,
                sum: 0.0,
                peak: 0.0,
                best: 0,
            },
        ))
    }
}

/// Generates rectangular pulses. Invalid labels produce silence.
///
/// ```
/// use modlib::{Block, SampleRate, digital::Pulse};
/// let (mut tx, _) = Pulse::Ook.link(SampleRate::new(8000)?, 4)?;
/// let mut iq = Vec::new();
/// tx.process(&[0, 1], &mut iq);
/// assert_eq!(iq.len(), 8);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct PulseMod {
    mode: Pulse,
    sps: usize,
    slot: usize,
    levels: u16,
}
impl Modulator for PulseMod {}
impl Block for PulseMod {
    type In = Symbol;
    type Out = Complex32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Complex32>) {
        for &label in input {
            for i in 0..self.sps {
                let level = if label >= self.levels {
                    0.0
                } else {
                    match self.mode {
                        Pulse::Ask(_) | Pulse::Ook => f32::from(label) / f32::from(self.levels - 1),
                        Pulse::Ppm(_) => u8::from(i / self.slot == usize::from(label)) as f32,
                        Pulse::Pwm { short, long } => {
                            u8::from(i < if label == 0 { short } else { long }) as f32
                        }
                    }
                };
                out.push(Complex32::new(level, 0.0));
            }
        }
    }
    fn reset(&mut self) {}
}

/// Noncoherent envelope receiver. Compares slot integrals for PPM and
/// estimates pulse width as area divided by peak for PWM.
///
/// ```
/// use modlib::{SampleRate, digital::Pulse};
/// let (_, rx) = Pulse::Ask(4).link(SampleRate::new(8000)?, 8)?;
/// let rx = rx.adaptive(128.0)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct PulseDemod {
    mode: Pulse,
    rate: SampleRate,
    sps: usize,
    slot: usize,
    slicer: Slicer,
    clock: Option<LevelClock>,
    position: usize,
    sum: f64,
    peak: f64,
    best: Symbol,
}
impl PulseDemod {
    /// Enables Gardner timing after a sliding one-symbol envelope average
    /// for OOK and ASK. Use 2 to 4096 samples per symbol. Allow half
    /// a symbol plus two samples of lookahead after the first full window.
    pub fn timing(mut self, bandwidth: f64) -> Result<Self, ConfigError> {
        if !matches!(self.mode, Pulse::Ook | Pulse::Ask(_)) {
            return Err(ConfigError("amplitude mode"));
        }
        self.clock = Some(LevelClock::new(
            &self.slicer,
            self.sps,
            self.sps,
            bandwidth,
        )?);
        self.reset();
        Ok(self)
    }

    /// Tracks peak amplitude for OOK and ASK. The release time is in symbols.
    pub fn adaptive(mut self, symbols: f64) -> Result<Self, ConfigError> {
        if !matches!(self.mode, Pulse::Ook | Pulse::Ask(_)) {
            return Err(ConfigError("amplitude mode"));
        }
        self.slicer = self.slicer.adaptive(symbols)?;
        Ok(self)
    }
}
impl Demodulator for PulseDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for PulseDemod {
    type In = Complex32;
    type Out = Symbol;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Symbol>) {
        for &x in input {
            let level = if x.is_finite() {
                f64::from(x.re).hypot(f64::from(x.im))
            } else {
                0.0
            };
            if let Some(clock) = &mut self.clock {
                if let Some(value) = clock.update(level) {
                    out.push(self.slicer.slice(value));
                }
                continue;
            }
            self.position += 1;
            self.sum += level;
            if matches!(self.mode, Pulse::Ppm(_)) {
                if self.position % self.slot == 0 {
                    if self.sum > self.peak {
                        self.peak = self.sum;
                        self.best = (self.position / self.slot - 1) as Symbol;
                    }
                    self.sum = 0.0;
                }
            } else {
                self.peak = self.peak.max(level);
            }
            if self.position == self.sps {
                out.push(match self.mode {
                    Pulse::Ppm(_) => self.best,
                    Pulse::Pwm { short, long } => {
                        u16::from(self.sum * 2.0 > self.peak * (short + long) as f64)
                    }
                    _ => self.slicer.slice((self.sum / self.sps as f64) as f32),
                });
                self.position = 0;
                self.peak = 0.0;
                self.sum = 0.0;
                self.best = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.position = 0;
        self.peak = 0.0;
        self.sum = 0.0;
        self.best = 0;
        self.slicer.reset();
        if let Some(clock) = &mut self.clock {
            clock.reset();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_and_slot_order() -> Result<(), ConfigError> {
        let r = SampleRate::new(2_000_000)?;
        for p in [
            Pulse::Ppm(0),
            Pulse::Ppm(3),
            Pulse::Ask(1),
            Pulse::Pwm { short: 2, long: 1 },
        ] {
            assert!(p.link(r, 2).is_err());
        }
        assert!(Pulse::Ook.link(r, 0).is_err());
        let (mut tx, rx) = Pulse::Ppm(2).link(r, 2)?;
        assert!(rx.adaptive(10.0).is_err());
        assert!(Pulse::Ppm(2).link(r, 2)?.1.timing(0.01).is_err());
        let mut x = Vec::new();
        tx.process(&[1, 0, 9], &mut x);
        assert_eq!(
            x.iter().map(|z| z.re).collect::<Vec<_>>(),
            [0.0, 1.0, 1.0, 0.0, 0.0, 0.0]
        );
        Ok(())
    }
}
