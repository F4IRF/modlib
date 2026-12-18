use super::{Constellation, Equalizer};
use crate::{
    Block, Complex32, ConfigError, Demodulator, Hz, Modulator, SampleRate, SoftBit, Symbol,
    dsp::{Fir, firdes},
    sync::{CarrierRecovery, Detector, TimingDetector, TimingRecovery},
};
use std::f64::consts::FRAC_PI_4;

/// Linear signal sets. Symbols are integer labels in the selected constellation.
///
/// ```
/// use modlib::digital::Linear;
/// assert_eq!(Linear::Qpsk.constellation()?.bits(), 2);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub enum Linear {
    /// Real-axis binary PSK.
    Bpsk,
    /// Quadrant-centered Gray QPSK.
    Qpsk,
    /// Offset QPSK with Q delayed by half a symbol. Requires even oversampling.
    Oqpsk,
    /// Gray M-PSK starting at phase zero.
    Psk(usize),
    /// Differential M-PSK. The reference before the first symbol is +1.
    Dpsk(usize),
    /// Differential QPSK with phase increments ±π/4 and ±3π/4.
    Pi4Dqpsk,
    /// Square Gray QAM.
    Qam(usize),
    /// Custom labeling, including APSK rings.
    Custom(Constellation),
}

impl Linear {
    /// Returns the normalized map shared by the two ends of the link.
    pub fn constellation(&self) -> Result<Constellation, ConfigError> {
        match self {
            Self::Bpsk => Constellation::psk(2, 0.0),
            Self::Qpsk | Self::Oqpsk => Constellation::psk(4, FRAC_PI_4),
            Self::Pi4Dqpsk => Constellation::psk(4, FRAC_PI_4),
            Self::Psk(m) | Self::Dpsk(m) => Constellation::psk(*m, 0.0),
            Self::Qam(m) => Constellation::qam(*m),
            Self::Custom(map) => Ok(map.clone()),
        }
    }
}

/// Shared link parameters. One sample per symbol selects unshaped symbols.
/// For integral oversampling from 2 to 256, TX and RX use matched unit-energy
/// root-raised-cosine filters spanning twelve symbols by default.
///
/// ```
/// use modlib::{
///     Hz, SampleRate,
///     digital::{Linear, LinearDemod},
/// };
/// let link = LinearDemod::builder()
///     .preset(Linear::Qpsk)
///     .sample_rate(SampleRate::new(72000)?)
///     .symbol_rate(Hz(18000.0))
///     .rolloff(0.35);
/// let (tx, rx) = (link.modulator()?, link.build()?);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct LinearBuilder {
    preset: Linear,
    rate: Option<SampleRate>,
    baud: Option<Hz>,
    rolloff: f64,
    span: usize,
    noise: f32,
    equalizer: Option<Equalizer>,
    timing: Option<(TimingDetector, f64)>,
    carrier: Option<(f64, f64, f64)>,
}

impl LinearBuilder {
    /// Selects the alphabet. Default is BPSK.
    pub fn preset(mut self, preset: Linear) -> Self {
        self.preset = preset;
        self
    }
    /// Sets the IQ sample rate.
    pub fn sample_rate(mut self, rate: SampleRate) -> Self {
        self.rate = Some(rate);
        self
    }
    /// Sets symbols per second. Defaults to the IQ sample rate.
    pub fn symbol_rate(mut self, baud: Hz) -> Self {
        self.baud = Some(baud);
        self
    }
    /// Sets RRC excess bandwidth in `[0, 1]`.
    pub fn rolloff(mut self, rolloff: f64) -> Self {
        self.rolloff = rolloff;
        self
    }
    /// Sets the RRC span, an even number of symbols in 2..=128.
    pub fn span(mut self, span: usize) -> Self {
        self.span = span;
        self
    }
    /// Complex noise variance at the slicer, used to scale LLRs. Default 1.
    pub fn noise_variance(mut self, noise: f32) -> Self {
        self.noise = noise;
        self
    }
    /// Inserts an adaptive equalizer after derotation and before demapping.
    /// Its initial taps are unity, as after a receiver reset.
    pub fn equalizer(mut self, mut equalizer: Equalizer) -> Self {
        equalizer.reset();
        self.equalizer = Some(equalizer);
        self
    }
    /// Enables symbol clock tracking on oversampled IQ. By default the first
    /// sample is aligned to the TX clock and no timing correction is applied.
    pub fn timing(mut self, detector: TimingDetector, bandwidth: f64) -> Self {
        self.timing = Some((detector, bandwidth));
        self
    }
    /// Enables symbol-rate carrier tracking. Seed phase is in radians at
    /// the first decision and frequency is in radians per symbol.
    pub fn carrier(mut self, bandwidth: f64, phase: f64, frequency: f64) -> Self {
        self.carrier = Some((bandwidth, phase, frequency));
        self
    }
    fn design(&self) -> Result<(SampleRate, usize, Constellation, Vec<f32>), ConfigError> {
        let rate = self.rate.ok_or(ConfigError("missing sample rate"))?;
        let fs = f64::from(rate.hz());
        let ratio = fs / self.baud.unwrap_or(Hz(fs)).0;
        if !(1.0..=256.0).contains(&ratio) || (ratio - ratio.round()).abs() > 1e-9 {
            return Err(ConfigError("integral oversampling"));
        }
        if !(0.0..=1.0).contains(&self.rolloff)
            || !(2..=128).contains(&self.span)
            || self.span % 2 != 0
        {
            return Err(ConfigError("pulse shaping"));
        }
        let sps = ratio.round() as usize;
        if matches!(self.preset, Linear::Oqpsk) && sps % 2 != 0 {
            return Err(ConfigError("OQPSK oversampling"));
        }
        let taps = if sps == 1 {
            vec![1.0]
        } else {
            firdes::rrc(self.span, sps, self.rolloff)?
        };
        Ok((rate, sps, self.preset.constellation()?, taps))
    }
    fn reference(&self) -> Option<Complex32> {
        matches!(self.preset, Linear::Dpsk(_) | Linear::Pi4Dqpsk)
            .then_some(Complex32::new(1.0, 0.0))
    }

    fn offset(&self, sps: usize) -> usize {
        if matches!(self.preset, Linear::Oqpsk) {
            sps / 2
        } else {
            0
        }
    }

    /// Builds the matching transmitter.
    pub fn modulator(&self) -> Result<LinearMod, ConfigError> {
        let (_, sps, map, taps) = self.design()?;
        let lookahead = if self.timing.is_some() {
            sps.div_ceil(2) + 2
        } else {
            0
        };
        Ok(LinearMod {
            map,
            sps,
            filter: Fir::new(&taps)?,
            reference: self.reference(),
            offset: Stagger::new(self.offset(sps)),
            tail: taps.len() - 1 + self.offset(sps) + lookahead,
        })
    }
    /// Builds a receiver emitting MSB-first max-log LLRs.
    pub fn build(&self) -> Result<LinearDemod, ConfigError> {
        let (rate, sps, map, taps) = self.design()?;
        if self.noise <= 0.0 || !self.noise.is_finite() {
            return Err(ConfigError("noise variance"));
        }
        let timing = self
            .timing
            .map(|(method, bw)| TimingRecovery::new(sps as f64, method, bw))
            .transpose()?;
        let carrier = if let Some((bw, phase, omega)) = self.carrier {
            let detector = match self.preset {
                Linear::Bpsk => Detector::Costas2,
                Linear::Qpsk | Linear::Oqpsk => Detector::Costas4,
                _ => Detector::Decision(map.clone()),
            };
            let mut loop_filter = CarrierRecovery::new(detector, bw)?;
            loop_filter.seed(phase, omega)?;
            Some(loop_filter)
        } else {
            None
        };
        let delay = taps.len() - 1 + self.offset(sps);
        Ok(LinearDemod {
            rate,
            sps,
            map,
            noise: self.noise,
            equalizer: self.equalizer.clone(),
            delay,
            skip: delay,
            filter: Fir::new(&taps)?,
            reference: self.reference(),
            offset: Stagger::new(self.offset(sps)),
            timing,
            carrier,
            measurements: 0,
            error: 0.0,
            power: 0.0,
        })
    }
}

// Delay Q at TX and I at RX. Combined delay is the same on both arms.
struct Stagger(std::collections::VecDeque<f32>);
impl Stagger {
    fn new(n: usize) -> Self {
        Self(vec![0.0; n].into())
    }
    fn update(&mut self, x: f32) -> f32 {
        if let Some(y) = self.0.pop_front() {
            self.0.push_back(x);
            y
        } else {
            x
        }
    }
    fn reset(&mut self) {
        self.0.make_contiguous().fill(0.0);
    }
}

/// Pulse-shaped transmitter. Invalid labels produce a zero impulse.
///
/// ```
/// use modlib::{Block, SampleRate, digital::LinearDemod};
/// let mut tx = LinearDemod::builder()
///     .sample_rate(SampleRate::new(8000)?)
///     .modulator()?;
/// let mut iq = Vec::new();
/// tx.process(&[0, 1], &mut iq);
/// assert_eq!(iq[1].re, -1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct LinearMod {
    map: Constellation,
    sps: usize,
    filter: Fir<Complex32>,
    offset: Stagger,
    reference: Option<Complex32>,
    tail: usize,
}

impl LinearMod {
    fn shape(&mut self, x: Complex32) -> Complex32 {
        let y = self.filter.filter(x);
        Complex32::new(y.re, self.offset.update(y.im))
    }
    /// Appends the zero-padded tail required for a matched receiver on
    /// the nominal clock, including interpolation lookahead if enabled.
    /// With clock drift, use the expected payload length to delimit a burst.
    pub fn drain(&mut self, out: &mut Vec<Complex32>) {
        for _ in 0..self.tail {
            out.push(self.shape(Complex32::default()));
        }
    }
}
impl Modulator for LinearMod {}
impl Block for LinearMod {
    type In = Symbol;
    type Out = Complex32;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Complex32>) {
        for &label in input {
            let mut p = self.map.point(label).unwrap_or_default();
            if let Some(prev) = &mut self.reference {
                if p != Complex32::default() {
                    p *= *prev;
                    p /= p.norm();
                    *prev = p;
                }
            }
            out.push(self.shape(p));
            for _ in 1..self.sps {
                out.push(self.shape(Complex32::default()));
            }
        }
    }
    fn reset(&mut self) {
        self.filter.reset();
        self.offset.reset();
        if let Some(prev) = &mut self.reference {
            *prev = Complex32::new(1.0, 0.0);
        }
    }
}

/// Matched-filter receiver. Suppresses the combined TX/RX filter transient.
/// Positive soft bits favor zero. Use a known preamble to resolve rotational
/// ambiguity before relying on decision-directed metrics.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, digital::LinearDemod};
/// let mut rx = LinearDemod::builder()
///     .sample_rate(SampleRate::new(8000)?)
///     .build()?;
/// let mut out = Vec::new();
/// rx.process(&[Complex32::new(1.0, 0.0)], &mut out);
/// assert_eq!(out, [4.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct LinearDemod {
    rate: SampleRate,
    sps: usize,
    map: Constellation,
    noise: f32,
    equalizer: Option<Equalizer>,
    delay: usize,
    skip: usize,
    filter: Fir<Complex32>,
    offset: Stagger,
    reference: Option<Complex32>,
    timing: Option<TimingRecovery>,
    carrier: Option<CarrierRecovery>,
    measurements: usize,
    error: f64,
    power: f64,
}

impl LinearDemod {
    /// Starts a synchronous, symbol-rate BPSK link without a specified IQ rate.
    pub fn builder() -> LinearBuilder {
        LinearBuilder {
            preset: Linear::Bpsk,
            rate: None,
            baud: None,
            rolloff: 0.35,
            span: 12,
            noise: 1.0,
            equalizer: None,
            timing: None,
            carrier: None,
        }
    }
    /// Decision-directed RMS error vector magnitude in dB. Uses exponential
    /// averaging over about 256 symbols. Undefined before the first decision.
    pub fn evm_db(&self) -> Option<f64> {
        (self.power > 0.0).then(|| 10.0 * (self.error / self.power).log10())
    }
    /// Decision-directed signal-to-error ratio in dB. Equivalent to
    /// SNR when correctly sliced AWGN is the dominant impairment.
    pub fn snr_db(&self) -> Option<f64> {
        self.evm_db().map(|evm| -evm)
    }
    /// Heuristic lock indicator after 128 decisions with EVM below −10 dB.
    pub fn locked(&self) -> bool {
        self.measurements >= 128 && self.evm_db().is_some_and(|db| db < -10.0)
    }
    fn decide(&mut self, mut y: Complex32, out: &mut Vec<SoftBit>) {
        if let Some(prev) = &mut self.reference {
            let current = y;
            y = current * prev.conj();
            *prev = if current.is_finite() {
                current
            } else {
                Complex32::default()
            };
        }
        if let Some(carrier) = &mut self.carrier {
            y = carrier.correct(y);
        }
        if let Some(eq) = &mut self.equalizer {
            y = eq.filter(y);
        }
        if let Some(p) = self.map.decide(y).and_then(|i| self.map.point(i)) {
            let w = 1.0 / (self.measurements.min(255) + 1) as f64;
            self.error += w
                * ((f64::from(y.re) - f64::from(p.re)).powi(2)
                    + (f64::from(y.im) - f64::from(p.im)).powi(2)
                    - self.error);
            self.power += w * (f64::from(p.norm_sqr()) - self.power);
            self.measurements = self.measurements.saturating_add(1);
        }
        self.map.demap(y, self.noise, out);
    }
}
impl Demodulator for LinearDemod {
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
}
impl Block for LinearDemod {
    type In = Complex32;
    type Out = SoftBit;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<SoftBit>) {
        for &x in input {
            let y = self.filter.filter(x);
            let y = Complex32::new(self.offset.update(y.re), y.im);
            if self.skip > 0 {
                self.skip -= 1;
                continue;
            }
            if let Some(clock) = &mut self.timing {
                if let Some(z) = clock.update(y) {
                    self.decide(z, out);
                }
            } else {
                self.decide(y, out);
                self.skip = self.sps - 1;
            }
        }
    }
    fn reset(&mut self) {
        self.filter.reset();
        self.offset.reset();
        if let Some(prev) = &mut self.reference {
            *prev = Complex32::new(1.0, 0.0);
        }
        if let Some(loop_filter) = &mut self.carrier {
            loop_filter.reset();
        }
        if let Some(clock) = &mut self.timing {
            clock.reset();
        }
        if let Some(eq) = &mut self.equalizer {
            eq.reset();
        }
        self.skip = self.delay;
        self.measurements = 0;
        self.power = 0.0;
        self.error = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_inconsistent_rates_and_variance() -> Result<(), ConfigError> {
        let builder = LinearDemod::builder();
        assert!(builder.build().is_err());
        assert!(Linear::Dpsk(1).constellation().is_err());
        let b = builder.sample_rate(SampleRate::new(48000)?);
        assert!(b.clone().noise_variance(f32::NAN).build().is_err());
        assert!(b.clone().symbol_rate(Hz(12345.0)).build().is_err());
        assert!(b.clone().preset(Linear::Oqpsk).build().is_err());
        assert!(b.clone().span(3).build().is_err());
        assert!(b.timing(TimingDetector::Gardner, 0.02).build().is_err());
        Ok(())
    }
}
