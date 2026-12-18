use super::{DcBlocker, Mixer, Resampler};
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Channel selection with the hardware LO outside the desired channel.
/// The signed offset is signal frequency minus RX LO, in Hz. Mixing moves
/// the channel to zero and the LO spur to the opposite offset. The rate
/// converter filters it out before decimation. Unlike [Resampler::new],
/// the Blackman filter transition is centered on the output Nyquist
/// frequency. Keep neighboring channels clear of the transition band.
/// Input rates up to 2048 times the output rate are supported. The
/// internal phase bank stays within the normal resampler memory bound.
///
/// ```
/// use modlib::{SampleRate,dsp::OffsetChannel};
/// let channel = OffsetChannel::pluto(SampleRate::new(4_607_999)?, SampleRate::new(48_000)?)?;
/// assert_eq!(channel.offset_hz(), 288_000);
/// assert_eq!(channel.lo_hz(100_000_000)?, 99_712_000);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
pub struct OffsetChannel {
    dc: DcBlocker<Complex32>,
    mixer: Mixer,
    filter: Resampler<Complex32>,
    offset: i32,
    warmup: usize,
    clean: Vec<Complex32>,
    mixed: Vec<Complex32>,
}

impl OffsetChannel {
    /// Select a low IF near Fs/16 for narrow channels or Fs/4 for wide
    /// channels. This only plans the tuning. Set the radio to [Self::lo_hz].
    pub fn pluto(input: SampleRate, output: SampleRate) -> Result<Self, ConfigError> {
        let fs = f64::from(input.hz());
        let narrow = (fs / 16.).round();
        let hz = if narrow >= 0.55 * f64::from(output.hz()) {
            narrow
        } else {
            (fs / 4.).round()
        };
        Self::new(input, output, hz as i32)
    }

    /// Require the entire output Nyquist band to fit inside the input,
    /// with a guard of at least 5% of the output rate around the input DC.
    pub fn new(input: SampleRate, output: SampleRate, offset_hz: i32) -> Result<Self, ConfigError> {
        let delta = u64::from(offset_hz.unsigned_abs());
        let bandwidth = u64::from(output.hz());
        if 20 * delta < 11 * bandwidth || 2 * delta + bandwidth >= u64::from(input.hz()) {
            return Err(ConfigError("channel overlaps LO guard or Nyquist"));
        }
        let filter = Resampler::channel(output.hz(), input.hz())?;
        Ok(Self {
            // Suppress a large constant before the finite-recording edges
            // can spread it back into the desired channel.
            dc: DcBlocker::new(input, (delta as f64 - bandwidth as f64 / 2.) * 0.05)?,
            mixer: Mixer::new(input, f64::from(offset_hz))?,
            offset: offset_hz,
            warmup: filter.delay(),
            filter,
            clean: Vec::new(),
            mixed: Vec::new(),
        })
    }

    /// Signed frequency of the desired signal in captured IQ.
    pub fn offset_hz(&self) -> i32 {
        self.offset
    }

    /// Required hardware RX LO frequency. Does not access the device.
    pub fn lo_hz(&self, signal_hz: u64) -> Result<u64, ConfigError> {
        signal_hz
            .checked_add_signed(-i64::from(self.offset))
            .filter(|&hz| hz > 0 && signal_hz > 0)
            .ok_or(ConfigError("RX LO frequency"))
    }

    /// Input pairs buffered before emitting the time-aligned first output.
    pub fn delay(&self) -> usize {
        self.filter.delay()
    }

    /// Zero-pad the FIR at end of input and reset for another recording.
    /// Total output length is ceil(input length × output rate / input rate).
    pub fn finish(&mut self, out: &mut Vec<Complex32>) {
        if self.warmup != self.delay() {
            self.mixed.clear();
            self.mixed.resize(self.delay(), Complex32::default());
            self.filter_samples(out);
        }
        self.reset();
    }

    fn filter_samples(&mut self, out: &mut Vec<Complex32>) {
        let samples = &self.mixed;
        let take = self.warmup.min(samples.len());
        self.filter.prime(&samples[..take]);
        self.warmup -= take;
        self.filter.process(&samples[take..], out);
    }
}

impl Block for OffsetChannel {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for part in input.chunks(4096) {
            self.clean.clear();
            self.dc.process(part, &mut self.clean);
            self.mixed.clear();
            self.mixer.process(&self.clean, &mut self.mixed);
            self.filter_samples(out);
        }
    }
    fn reset(&mut self) {
        self.warmup = self.delay();
        self.dc.reset();
        self.mixer.reset();
        self.filter.reset();
    }
}
