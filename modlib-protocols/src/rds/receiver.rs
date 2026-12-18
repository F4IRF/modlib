use super::{Group, GroupDecoder};
use modlib::{
    Block, Complex32 as C, ConfigError, SampleRate, analog::FmDiscriminator, dsp::Nco,
    frame::BlockSync,
};
use std::f64::consts::TAU;

/// One verified group or a block failure on the nominal sampling phase.
/// Indices are in decoded bits since reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RdsEvent {
    /// Index of the first bit of block A and the validated group.
    Group(u64, Group),
    /// Index of a rejected block, useful for diagnostics during acquisition.
    Rejected(u64),
}

struct Lane {
    previous: C,
    sync: BlockSync,
    group: GroupDecoder,
}
impl Default for Lane {
    fn default() -> Self {
        Self {
            previous: C::new(1., 0.),
            sync: BlockSync::rds(),
            group: GroupDecoder::default(),
        }
    }
}

/// RDS receiver for channelized FM IQ at 228 kHz, without de-emphasis.
/// A 19 kHz pilot supplies the sample clock drift. Differential detection
/// tolerates unknown 57 kHz carrier phase. Without a pilot the receiver
/// starts at the nominal rate and coasts on the last estimate. Call
/// [Self::finish] once at EOF to release the most recent group.
///
/// ```
/// use modlib::Block;
/// use modlib_protocols::rds::RdsReceiver;
/// let mut rx = RdsReceiver::new()?;
/// let mut groups = vec![];
/// rx.process(&[], &mut groups);
/// rx.finish(&mut groups);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
pub struct RdsReceiver {
    fm: FmDiscriminator,
    pilot: Nco,
    sum: C,
    n: usize,
    last: Option<C>,
    drift: f64,
    phase: f64,
    partial: C,
    window: [C; 8],
    tick: u64,
    lanes: [Lane; 8],
    pending: Option<(u64, usize, RdsEvent)>,
}

impl RdsReceiver {
    /// Start with a nominal pilot frequency of 19 kHz.
    pub fn new() -> Result<Self, ConfigError> {
        let rate = SampleRate::new(228000)?;
        Ok(Self {
            fm: FmDiscriminator::new(rate),
            pilot: Nco::new(rate, 19000.)?,
            sum: C::default(),
            n: 0,
            last: None,
            drift: 0.,
            phase: 0.,
            partial: C::default(),
            window: [C::default(); 8],
            tick: 0,
            lanes: std::array::from_fn(|_| Lane::default()),
            pending: None,
        })
    }

    /// Estimated fractional excess of pilot frequency in parts per million.
    pub fn clock_ppm(&self) -> f64 {
        self.drift * 1e6
    }

    fn track(&mut self, value: f32, reference: C) {
        self.sum += reference * value;
        self.n += 1;
        // A 10 ms window contains exactly 190 pilot periods.
        if self.n == 2280 {
            let present = self.sum.norm() > 0.01 * 2280.;
            if let Some(old) = self.last.filter(|_| present) {
                let error = f64::from((self.sum * old.conj()).arg()) / (TAU * 190.);
                if error.abs() < 0.0005 {
                    self.drift += 0.25 * (error - self.drift);
                }
            }
            self.last = present.then_some(self.sum);
            self.sum = C::default();
            self.n = 0;
        }
    }

    fn flush(&mut self, out: &mut Vec<RdsEvent>) {
        if let Some((_, _, group)) = self.pending.take() {
            out.push(group);
        }
    }
    fn step(&mut self, out: &mut Vec<RdsEvent>) {
        self.window.rotate_left(1);
        self.window[7] = self.partial;
        self.partial = C::default();
        self.tick += 1;
        if self.tick < 8 {
            return;
        }
        // Different phase decisions can straddle the nominal boundary.
        // Wait two bits to compare them without merging successive groups.
        if self.pending.is_some_and(|(t, _, _)| self.tick - t >= 16) {
            self.flush(out);
        }
        // One biphase bit spans eight quarter-chips. Project the two
        // halves onto opposite signs then compare with the preceding bit.
        let symbol = self.window[4..].iter().sum::<C>() - self.window[..4].iter().sum::<C>();
        let index = (self.tick % 8) as usize;
        let lane = &mut self.lanes[index];
        let bit = u8::from((symbol * lane.previous.conj()).re < 0.);
        // Align the earlier decisions to the new polarity before averaging.
        // This reduces phase noise while following gradual subcarrier drift.
        lane.previous = symbol + lane.previous * if bit == 0 { 0.75 } else { -0.75 };
        lane.sync
            .process_with(&[bit], |block| match lane.group.push(&block) {
                Ok(Some(g)) => {
                    let start = block.meta.start - 78 + u64::from(index >= 4);
                    let distance = index.min(8 - index);
                    if self.pending.is_none_or(|(_, d, _)| d > distance) {
                        self.pending = Some((self.tick, distance, RdsEvent::Group(start, g)));
                    }
                }
                Err(_) if index == 0 => out.push(RdsEvent::Rejected(block.meta.start)),
                _ => (),
            });
    }

    /// Drain up to three missing quarter-chips of a final partial bit.
    /// All four block checks still apply. The receiver resets for the next
    /// recording, including the clock estimate.
    pub fn finish(&mut self, out: &mut Vec<RdsEvent>) {
        if self.tick > 0 && self.phase > 0. {
            for _ in 0..3 {
                self.step(out);
            }
        }
        self.flush(out);
        self.reset();
    }
}

impl Block for RdsReceiver {
    type In = C;
    type Out = RdsEvent;
    fn process(&mut self, input: &[C], out: &mut Vec<RdsEvent>) {
        for &z in input {
            let value = self.fm.update(z) / 75000.;
            let reference = self.pilot.next_sample().conj();
            self.track(value, reference);
            self.partial += reference * reference * reference * value;
            self.phase += 1. + self.drift;
            if self.phase >= 23.5 {
                self.phase -= 24.;
                self.step(out);
            }
        }
    }
    fn reset(&mut self) {
        self.fm.reset();
        self.pilot.reset();
        self.n = 0;
        self.sum = C::default();
        self.last = None;
        self.drift = 0.;
        self.phase = 0.;
        self.partial = C::default();
        self.window.fill(C::default());
        self.tick = 0;
        self.pending = None;
        for lane in &mut self.lanes {
            lane.sync.reset();
            lane.group.reset();
            lane.previous = C::new(1., 0.);
        }
    }
}
