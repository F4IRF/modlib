//! HDLC over discriminator audio, with four independent symbol clocks.
use super::{Frame, Hdlc};
use crate::{
    Block, Complex32, ConfigError, SampleRate,
    analog::FmDiscriminator,
    digital::{Afsk, AfskDemod},
    dsp::{
        Fir,
        firdes::{self, Window},
    },
    line::Nrzi,
};

struct Clock {
    line: Nrzi,
    hdlc: Hdlc,
}

struct Candidate {
    end: u64,
    phase: usize,
    frame: Frame,
}

/// Streaming Bell 202 or AIS receiver. Feed IQ after channel selection.
/// Four sampling phases run independent NRZI and HDLC states. A verified
/// frame wins over a failed FCS at the same closing flag. Only the nominal
/// phase reports failures. Start indices are rounded to the nearest bit.
///
/// ```
/// use modlib::{Block,frame::PacketReceiver};
/// let mut rx = PacketReceiver::bell202()?;
/// let mut frames = vec![];
/// rx.process(&[], &mut frames);
/// rx.finish(&mut frames);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
pub struct PacketReceiver {
    disc: FmDiscriminator,
    filter: Fir<Complex32>,
    tones: Option<AfskDemod>,
    clocks: Vec<Clock>,
    sps: usize,
    history: [f32; 80],
    seen: u64,
    offset: f32,
    offset_samples: usize,
    pending: Option<Candidate>,
    symbols: Vec<u16>,
    bits: Vec<u8>,
    frames: Vec<Frame>,
}

impl PacketReceiver {
    /// AX.25/APRS, 48 kHz IQ, narrow FM and Bell 202 at 1200 baud.
    pub fn bell202() -> Result<Self, ConfigError> {
        let rate = SampleRate::new(48000)?;
        Self::new(
            rate,
            40,
            Some(Afsk::BELL_202.link(rate, 40)?.1),
            Hdlc::new(16, 328)?,
        )
    }

    /// AIS, 76.8 kHz IQ and 9600 baud GMSK. The first two symbol intervals
    /// cover the Gaussian filter delay. Feed the training sequence as well.
    pub fn ais() -> Result<Self, ConfigError> {
        Self::new(SampleRate::new(76800)?, 8, None, Hdlc::new(21, 53)?)
    }

    fn new(
        rate: SampleRate,
        sps: usize,
        tones: Option<AfskDemod>,
        h: Hdlc,
    ) -> Result<Self, ConfigError> {
        let taps = firdes::low_pass(
            9,
            if tones.is_some() { 0.18 } else { 0.14 },
            Window::Hamming,
        )?;
        Ok(Self {
            filter: Fir::new(&taps)?,
            disc: FmDiscriminator::new(rate),
            tones,
            sps,
            clocks: (0..4)
                .map(|_| Clock {
                    line: Nrzi::space(0),
                    hdlc: h.clone(),
                })
                .collect(),
            history: [0.; 80],
            seen: 0,
            offset: 0.,
            offset_samples: 0,
            pending: None,
            symbols: Vec::with_capacity(1),
            bits: Vec::with_capacity(1),
            frames: Vec::with_capacity(1),
        })
    }

    /// Current estimate of residual carrier offset in Hz.
    pub fn offset_hz(&self) -> f32 {
        self.offset
    }

    /// Drain the four samples of filter delay and the one-symbol phase
    /// comparison, then reset for another recording.
    pub fn finish(&mut self, out: &mut Vec<Frame>) {
        if self.seen > 0 {
            for _ in 0..4 {
                self.update(Complex32::default(), out);
            }
        }
        self.flush(out);
        self.reset();
    }

    fn flush(&mut self, out: &mut Vec<Frame>) {
        if let Some(hit) = self.pending.take() {
            out.push(hit.frame);
        }
    }

    fn update(&mut self, z: Complex32, out: &mut Vec<Frame>) {
        let freq = self.disc.update(self.filter.filter(z));
        // Estimate DC in the discriminator, independently of the LO offset
        // already removed before channel filtering. A short training sequence
        // starts the estimate, then a 32-symbol time constant follows drift.
        // A silent interval can leave a rotating residual from the LO
        // blocker. Its phase is unrelated to the next AIS carrier. Exclude
        // excursions beyond a full symbol rate and age out old observations
        // so the next training sequence can reacquire the carrier.
        if self.tones.is_some() || freq.abs() < 9600. {
            self.offset_samples = (self.offset_samples + 1).min(32 * self.sps);
            self.offset += (freq - self.offset) / self.offset_samples as f32;
        } else {
            self.offset_samples = self.offset_samples.saturating_sub(1);
            if self.offset_samples == 0 {
                self.offset = 0.;
            }
        }
        let pos = (self.seen % self.sps as u64) as usize;
        self.history[pos] = freq;
        self.history[pos + self.sps] = freq;
        self.seen += 1;
        let quarter = self.sps as u64 / 4;
        let delay = 4 + if self.tones.is_some() { 0 } else { 16 };
        if self.seen < delay + self.sps as u64 || (self.seen - delay) % quarter != 0 {
            return;
        }
        let tick = (self.seen - delay) / quarter;
        if self.pending.as_ref().is_some_and(|c| tick - c.end >= 4) {
            self.flush(out);
        }
        let phase = (tick % 4) as usize;
        let window = &self.history[pos + 1..pos + 1 + self.sps];
        let level = if let Some(rx) = &mut self.tones {
            let mut audio = [0.; 40];
            for (dst, &v) in audio.iter_mut().zip(window) {
                *dst = v - self.offset;
            }
            self.symbols.clear();
            rx.process(&audio, &mut self.symbols);
            self.symbols[0] as u8
        } else {
            // Emphasize the center of the GMSK symbol, away from transitions.
            let weighted = window
                .iter()
                .zip([1., 2., 3., 4., 4., 3., 2., 1.])
                .map(|(f, w)| f * w)
                .sum::<f32>();
            u8::from(weighted > 20. * self.offset)
        };
        let clock = &mut self.clocks[phase];
        self.bits.clear();
        clock.line.process(&[level], &mut self.bits);
        self.frames.clear();
        clock.hdlc.process(&self.bits, &mut self.frames);
        if let Some(mut f) = self.frames.pop() {
            if !f.crc_ok && phase != 0 {
                return;
            }
            // Phase 3 is just before the next nominal bit. Prefer the
            // nominal timestamp when more than one phase validates the FCS.
            f.meta.start += u64::from(phase >= 2);
            f.meta.reception.frequency_hz = Some(f64::from(self.offset));
            if let Some(old) = &self.pending {
                if old.frame.crc_ok && (!f.crc_ok || old.phase == 0 || phase != 0) {
                    return;
                }
            }
            self.pending = Some(Candidate {
                end: tick,
                phase,
                frame: f,
            });
        }
    }
}

impl Block for PacketReceiver {
    type In = Complex32;
    type Out = Frame;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Frame>) {
        for &z in input {
            self.update(z, out);
        }
    }
    fn reset(&mut self) {
        self.disc.reset();
        self.filter.reset();
        if let Some(rx) = &mut self.tones {
            rx.reset();
        }
        self.seen = 0;
        self.offset_samples = 0;
        self.offset = 0.;
        self.pending = None;
        self.history.fill(0.);
        for c in &mut self.clocks {
            c.line.reset();
            c.hdlc.reset();
        }
    }
}
