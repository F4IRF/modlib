use super::FmDiscriminator;
use crate::{
    Block, Complex32, ConfigError, Demodulator, Modulator, SampleRate,
    dsp::{Biquad, DcBlocker, Fir, Hilbert, Nco, firdes},
    sync::{CarrierRecovery, Detector},
};
use std::f64::consts::TAU;

/// Audio modem presets. Audio is normalized to ±1.
///
/// ```
/// use modlib::{SampleRate, analog::Analog};
/// let (tx, rx) = Analog::nbfm().link(SampleRate::new(48000)?)?;
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub enum Analog {
    /// Keyed carrier. The receiver filters the envelope at baseband and
    /// applies a beat oscillator with the requested pitch in Hz.
    Cw {
        /// Beat frequency in Hz.
        pitch: f64,
        /// One-sided filter cutoff in Hz.
        cutoff: f64,
    },

    /// Upper sideband with carrier offset in Hz. Combined delay is 126 samples.
    Usb(f64),
    /// Lower sideband with carrier offset in Hz. Combined delay is 126 samples.
    Lsb(f64),

    /// Conventional AM with depth in (0,1] and envelope or synchronous detection.
    Am {
        /// Fractional modulation depth.
        depth: f32,
        /// Track the residual carrier with a PLL.
        synchronous: bool,
    },
    /// Suppressed-carrier double sideband with a twofold Costas loop.
    Dsb,

    /// Phase modulation with positive radians per audio unit. Start in
    /// the principal interval and keep consecutive phase changes below π.
    Pm(f64),

    /// Mono FM. Peak deviation is in Hz. Optional paired pre-emphasis and
    /// de-emphasis use the same time constant in seconds. Leave headroom
    /// so the emphasized signal never crosses Nyquist.
    Fm {
        /// Frequency deviation per unit input.
        deviation: f64,
        /// Optional emphasis time in seconds.
        emphasis: Option<f64>,
    },
}

enum Tx {
    Keyed,

    Sideband {
        analytic: Hilbert,
        nco: Nco,
        sign: f32,
    },

    Amplitude {
        offset: f32,
        gain: f32,
    },

    Phase(f64),

    Frequency {
        scale: f64,
        phase: f64,
        alpha: f64,
        previous: f64,
    },
}
enum Rx {
    Beat {
        osc: Nco,
        filter: Fir<Complex32>,
    },

    Sideband {
        i: Hilbert,
        q: Hilbert,
        nco: Nco,
        sign: f32,
    },

    Amplitude {
        carrier: Option<CarrierRecovery>,
        gain: f32,
        dc: Option<DcBlocker<f32>>,
    },

    Phase {
        scale: f64,
        previous: Option<f64>,
        phase: f64,
    },

    Frequency {
        disc: FmDiscriminator,
        deviation: f32,
        filter: Option<Biquad<f32>>,
    },
}

impl Analog {
    /// Narrow FM with 2.5 kHz deviation and flat audio.
    pub fn nbfm() -> Self {
        Self::Fm {
            deviation: 2500.0,
            emphasis: None,
        }
    }
    /// Wide mono FM with 75 kHz deviation. Use 50e-6 or 75e-6 seconds.
    pub fn wbfm(seconds: f64) -> Self {
        Self::Fm {
            deviation: 75000.0,
            emphasis: Some(seconds),
        }
    }
    /// Validates all parameters and creates both ends of a streaming link.
    pub fn link(self, rate: SampleRate) -> Result<(AnalogMod, AnalogDemod), ConfigError> {
        let fs = f64::from(rate.hz());
        let (tx, rx) = match self {
            Self::Cw { pitch, cutoff } => {
                if !(pitch > 0.0 && pitch + cutoff < fs * 0.5) {
                    return Err(ConfigError("CW beat frequency"));
                }
                let h = firdes::kaiser_low_pass(cutoff / fs, cutoff / fs, 60.0)?;
                (
                    Tx::Keyed,
                    Rx::Beat {
                        osc: Nco::new(rate, pitch)?,
                        filter: Fir::new(&h)?,
                    },
                )
            }

            Self::Usb(offset) | Self::Lsb(offset) => {
                let sign = if matches!(self, Self::Usb(_)) {
                    1.0
                } else {
                    -1.0
                };
                let nco = Nco::new(rate, offset)?;
                (
                    Tx::Sideband {
                        analytic: Hilbert::new(127)?,
                        nco: nco.clone(),
                        sign,
                    },
                    Rx::Sideband {
                        i: Hilbert::new(127)?,
                        q: Hilbert::new(127)?,
                        nco,
                        sign,
                    },
                )
            }

            Self::Am { depth, synchronous } => {
                if !(depth > 0.0 && depth <= 1.0) {
                    return Err(ConfigError("AM depth"));
                }
                let carrier = if synchronous {
                    Some(CarrierRecovery::new(Detector::Tone, 0.015)?)
                } else {
                    None
                };
                (
                    Tx::Amplitude {
                        offset: 1.0,
                        gain: depth,
                    },
                    Rx::Amplitude {
                        carrier,
                        gain: depth,
                        dc: Some(DcBlocker::new(rate, 10.0)?),
                    },
                )
            }
            Self::Dsb => (
                Tx::Amplitude {
                    offset: 0.0,
                    gain: 1.0,
                },
                Rx::Amplitude {
                    carrier: Some(CarrierRecovery::new(Detector::Costas2, 0.015)?),
                    gain: 1.0,
                    dc: None,
                },
            ),

            Self::Pm(scale) => {
                if !scale.is_normal() || scale <= 0.0 || scale > f64::from(f32::MAX) {
                    return Err(ConfigError("PM sensitivity"));
                }
                (
                    Tx::Phase(scale),
                    Rx::Phase {
                        scale,
                        previous: None,
                        phase: 0.0,
                    },
                )
            }

            Self::Fm {
                deviation,
                emphasis,
            } => {
                if !(deviation > 0.0 && deviation < fs / 2.0 && (deviation as f32).is_normal()) {
                    return Err(ConfigError("FM deviation"));
                }
                let filter = emphasis
                    .map(|tau| Biquad::deemphasis(rate, tau))
                    .transpose()?;
                let alpha = emphasis.map_or(1.0, |tau| -(-1.0 / (fs * tau)).exp_m1());
                (
                    Tx::Frequency {
                        scale: TAU * deviation / fs,
                        phase: 0.0,
                        alpha,
                        previous: 0.0,
                    },
                    Rx::Frequency {
                        disc: FmDiscriminator::new(rate),
                        deviation: deviation as f32,
                        filter,
                    },
                )
            }
        };
        Ok((
            AnalogMod(tx),
            AnalogDemod {
                rate,
                kind: rx,
                scratch: Vec::with_capacity(256),
            },
        ))
    }
}

/// Audio-to-IQ transmitter. Non-finite input is treated as silence.
///
/// ```
/// use modlib::{Block, SampleRate, analog::Analog};
/// let (mut tx, _) = Analog::nbfm().link(SampleRate::new(48000)?)?;
/// let mut y = Vec::new();
/// tx.process(&[0.0, 0.5], &mut y);
/// assert_eq!(y[0].re, 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct AnalogMod(Tx);
impl Modulator for AnalogMod {}
impl Block for AnalogMod {
    type In = f32;
    type Out = Complex32;
    fn process(&mut self, input: &[f32], out: &mut Vec<Complex32>) {
        for &sample in input {
            let x = if sample.is_finite() { sample } else { 0.0 };
            let z = match &mut self.0 {
                Tx::Keyed => Complex32::new(x.clamp(0.0, 1.0), 0.0),

                Tx::Sideband {
                    analytic,
                    nco,
                    sign,
                } => {
                    let z = analytic.analytic(x);
                    Complex32::new(z.re, z.im * *sign) * nco.next_sample()
                }

                Tx::Amplitude { offset, gain } => Complex32::new(*offset + x * *gain, 0.0),

                Tx::Phase(k) => {
                    Complex32::from_polar(1.0, (f64::from(x) * *k).rem_euclid(TAU) as f32)
                }

                Tx::Frequency {
                    scale,
                    phase,
                    alpha,
                    previous,
                } => {
                    let value = (f64::from(x) - (1.0 - *alpha) * *previous) / *alpha;
                    *previous = f64::from(x);
                    *phase = (*phase + value * *scale).rem_euclid(TAU);
                    Complex32::from_polar(1.0, *phase as f32)
                }
            };
            out.push(z);
        }
    }
    fn reset(&mut self) {
        match &mut self.0 {
            Tx::Keyed => {}

            Tx::Sideband { analytic, nco, .. } => {
                analytic.reset();
                nco.reset();
            }

            Tx::Amplitude { .. } => {}

            Tx::Phase(_) => {}

            Tx::Frequency {
                phase, previous, ..
            } => {
                *phase = 0.0;
                *previous = 0.0;
            }
        }
    }
}

/// IQ-to-audio receiver. FM emits zero until it has a phase reference.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, analog::Analog};
/// let (_, mut rx) = Analog::nbfm().link(SampleRate::new(48000)?)?;
/// let mut y = Vec::new();
/// rx.process(&[Complex32::new(1.0, 0.0); 8], &mut y);
/// assert_eq!(y, [0.0; 8]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct AnalogDemod {
    rate: SampleRate,
    kind: Rx,
    scratch: Vec<f32>,
}
impl Demodulator for AnalogDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for AnalogDemod {
    type In = Complex32;
    type Out = f32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<f32>) {
        for chunk in input.chunks(256) {
            self.scratch.clear();
            match &mut self.kind {
                Rx::Beat { osc, filter } => out.extend(
                    chunk
                        .iter()
                        .map(|&x| (filter.filter(x) * osc.next_sample()).re),
                ),

                Rx::Sideband { i, q, nco, sign } => {
                    for &x in chunk {
                        let z = x * nco.next_sample().conj();
                        out.push(0.5 * (i.analytic(z.re).re - *sign * q.analytic(z.im).im));
                    }
                }

                Rx::Amplitude { carrier, gain, dc } => {
                    for &x in chunk {
                        let value = if let Some(c) = carrier {
                            c.correct(x).re
                        } else {
                            x.norm()
                        };
                        self.scratch.push(value / *gain);
                    }
                    if let Some(block) = dc {
                        block.process(&self.scratch, out);
                    } else {
                        out.extend_from_slice(&self.scratch);
                    }
                }

                Rx::Phase {
                    scale,
                    previous,
                    phase,
                } => {
                    for &z in chunk {
                        if !z.is_finite() || z == Complex32::default() {
                            *previous = None;
                            out.push(0.0);
                            continue;
                        }
                        let current = f64::from(z.arg());
                        if let Some(last) = previous.replace(current) {
                            *phase += (current - last + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
                        } else {
                            *phase = current;
                        }
                        out.push((*phase / *scale) as f32);
                    }
                }

                Rx::Frequency {
                    disc,
                    deviation,
                    filter,
                } => {
                    self.scratch
                        .extend(chunk.iter().map(|&z| disc.update(z) / *deviation));
                    if let Some(f) = filter {
                        f.process(&self.scratch, out);
                    } else {
                        out.extend_from_slice(&self.scratch);
                    }
                }
            }
        }
    }
    fn reset(&mut self) {
        match &mut self.kind {
            Rx::Beat { osc, filter } => {
                osc.reset();
                filter.reset();
            }

            Rx::Sideband { i, q, nco, .. } => {
                i.reset();
                q.reset();
                nco.reset();
            }

            Rx::Amplitude { carrier, dc, .. } => {
                if let Some(c) = carrier {
                    c.reset();
                }
                if let Some(block) = dc {
                    block.reset();
                }
            }

            Rx::Phase {
                previous, phase, ..
            } => {
                *previous = None;
                *phase = 0.0;
            }

            Rx::Frequency { disc, filter, .. } => {
                disc.reset();
                if let Some(f) = filter {
                    f.reset();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_parameters_and_aliasing() -> Result<(), ConfigError> {
        assert!(
            Analog::Cw {
                pitch: 23900.0,
                cutoff: 500.0
            }
            .link(SampleRate::new(48000)?)
            .is_err()
        );

        assert!(Analog::Lsb(25000.0).link(SampleRate::new(48000)?).is_err());

        assert!(
            Analog::Am {
                depth: 1.1,
                synchronous: false
            }
            .link(SampleRate::new(48000)?)
            .is_err()
        );

        assert!(Analog::Pm(f64::NAN).link(SampleRate::new(48000)?).is_err());

        assert!(Analog::wbfm(50e-6).link(SampleRate::new(48000)?).is_err());
        assert!(Analog::wbfm(-1.0).link(SampleRate::new(240000)?).is_err());
        Ok(())
    }
}
