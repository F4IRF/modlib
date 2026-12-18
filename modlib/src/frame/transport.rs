use super::{BlockSync, Frame, FrameMeta, Reception, SyncState, Tracking, detect::Window};
use crate::{Bit, Block, ConfigError};
use std::collections::VecDeque;

const BYTES: usize = 188;
const PERIOD: usize = 8 * BYTES;
const HISTORY: usize = 4 * PERIOD + 8;

impl BlockSync {
    /// Periodic MPEG-TS synchronization, using marker repetition instead
    /// of a polynomial syndrome. See [MpegTs].
    pub fn mpeg_ts() -> MpegTs {
        MpegTs::default()
    }
}

/// Acquires five consecutive 0x47 markers exactly 188 bytes apart, on any
/// bit phase. Releases all four buffered packets on acquisition. The default
/// loss threshold is two consecutive bad markers (ETSI TR 101 290).
/// Output retains the complete packet, including the synchronization byte.
/// Packet integrity is unchecked. See [FrameMeta::sync_errors] for marker damage.
///
/// ```
/// use modlib::{Block,frame::BlockSync};
/// let mut rx=BlockSync::mpeg_ts();
/// let mut wire=vec![];
/// for _ in 0..5 { rx.encode(&[0;187], &mut wire)?; }
/// let mut frames=vec![];
/// rx.process(&wire,&mut frames);
/// assert_eq!(frames.len(),5);
/// assert_eq!(frames[0].bytes[0],0x47);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct MpegTs {
    window: Window,
    // At most one occurrence of 0x47 per eight bits. No nonempty proper
    // suffix is a prefix of this byte.
    markers: VecDeque<(u64, Reception)>,
    history: VecDeque<u8>,
    packet: [u8; BYTES],
    used: usize,
    reception: Reception,
    snapshot: Reception,
    tracking: Tracking,
}

impl Default for MpegTs {
    fn default() -> Self {
        Self {
            window: Window::default(),
            markers: VecDeque::with_capacity(HISTORY / 8),
            history: VecDeque::with_capacity(HISTORY),
            packet: [0; BYTES],
            used: 0,
            reception: Reception::default(),
            snapshot: Reception::default(),
            tracking: Tracking::new(1),
        }
    }
}

impl MpegTs {
    /// Configures the number of consecutive bad markers tolerated.
    pub fn tolerate_misses(mut self, n: u32) -> Self {
        self.tracking = Tracking::new(n);
        self.reset();
        self
    }
    /// Current lock and miss counters.
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }
    /// Measurements captured when the marker byte completes.
    pub fn set_reception(&mut self, radio: Reception) {
        self.reception = radio;
    }
    /// Returns an error if an aligned packet remains incomplete.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(ConfigError("incomplete transport packet"))
        }
    }
    /// Appends a 0x47 marker followed by 187 caller-provided bytes.
    pub fn encode(&self, body: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        if body.len() != BYTES - 1 {
            return Err(ConfigError("transport packet length"));
        }
        super::fixed::write_bits(&[0x47], 8, out);
        super::fixed::write_bits(body, body.len() * 8, out);
        Ok(())
    }

    fn search(&mut self, byte: u8, emit: &mut impl FnMut(Frame<&[u8]>)) {
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(byte);
        let now = self.window.count;
        if byte != 0x47 || self.history.len() < 8 {
            return;
        }
        while self
            .markers
            .front()
            .is_some_and(|(at, _)| now - at > 4 * PERIOD as u64)
        {
            self.markers.pop_front();
        }
        self.markers.push_back((now, self.reception));
        if self.history.len() < HISTORY || !(0..4).all(|k| self.history[k * PERIOD + 7] == 0x47) {
            return;
        }
        let first = now - HISTORY as u64;
        for k in 0..4 {
            let start = first + (k * PERIOD) as u64;
            while self.markers.front().is_some_and(|(at, _)| *at < start + 8) {
                self.markers.pop_front();
            }
            let reception = self.markers.front().map(|m| m.1).unwrap_or_default();
            for (j, b) in self.packet.iter_mut().enumerate() {
                *b = self.history[k * PERIOD + j * 8 + 7];
            }
            let meta = FrameMeta {
                start,
                reception,
                ..Default::default()
            };
            emit(Frame::view(&self.packet, PERIOD, None, meta));
        }
        self.tracking.record(true);
        self.markers.clear();
        self.history.clear();
        self.snapshot = self.reception;
        self.packet[0] = 0x47;
        self.used = 8;
    }

    /// Calls `emit` for each packet, preserving failed markers while locked.
    pub fn process_with(&mut self, input: &[Bit], mut emit: impl FnMut(Frame<&[u8]>)) {
        for &bit in input {
            self.window.push(bit);
            let byte = self.window.bits as u8;
            if self.tracking.state() != SyncState::Locked {
                self.search(byte, &mut emit);
                continue;
            }
            self.used += 1;
            if self.used % 8 != 0 {
                continue;
            }
            if self.used == 8 {
                self.snapshot = self.reception;
            }
            self.packet[self.used / 8 - 1] = byte;
            if self.used == PERIOD {
                let errors = (self.packet[0] ^ 0x47).count_ones() as u8;
                let meta = FrameMeta {
                    start: self.window.count - PERIOD as u64,
                    reception: self.snapshot,
                    sync_errors: errors,
                    ..Default::default()
                };
                self.tracking.record(errors == 0);
                self.used = 0;
                emit(Frame::view(&self.packet, PERIOD, None, meta));
            }
        }
    }
}

impl Block for MpegTs {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.process_with(input, |view| out.push(view.into_owned()));
    }
    fn reset(&mut self) {
        self.history.clear();
        self.markers.clear();
        self.used = 0;
        self.window = Window::default();
        self.tracking.reset();
        self.reception = Reception::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acquisition_needs_five_markers() -> Result<(), ConfigError> {
        let mut rx = MpegTs::default().tolerate_misses(0);
        let mut bits = vec![];
        assert!(rx.encode(&[0; 188], &mut bits).is_err());
        for _ in 0..5 {
            rx.encode(&[0; 187], &mut bits)?;
        }
        let mut frames = vec![];
        rx.set_reception(Reception {
            snr_db: Some(9.0),
            ..Default::default()
        });
        rx.process(&bits[..4 * PERIOD], &mut frames);
        assert!(frames.is_empty());
        rx.set_reception(Reception::default());
        rx.process(&bits[4 * PERIOD..4 * PERIOD + 8], &mut frames);
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[0].meta.reception.snr_db, Some(9.0));
        assert!(rx.finish().is_err());
        rx.process(&bits[4 * PERIOD + 8..], &mut frames);
        rx.finish()?;
        assert_eq!(frames[4].meta.reception.snr_db, None);
        Ok(())
    }
}
