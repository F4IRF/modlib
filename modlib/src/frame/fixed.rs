use super::{Algorithm, Crc, Frame, FrameMeta, Reception, SyncWord, Tracking, detect::Window};
use crate::fec::Lfsr;
use crate::{Bit, Block, ConfigError};
use std::collections::VecDeque;

pub(super) fn write_bits(bytes: &[u8], bits: usize, out: &mut Vec<Bit>) {
    out.extend((0..bits).map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1));
}

/// Fixed-length MSB-first framing after a marker. Normally a marker inside
/// a payload is data. [Self::overlapping] enables all overlapping candidates.
///
/// ```
/// use modlib::{Block,frame::{FixedFramer,SyncWord}};
/// let mut rx=FixedFramer::new(SyncWord::new(0xb8,8)?,11)?;
/// let mut bits=vec![];
/// rx.encode(&[0x8c,0x20],&mut bits)?;
/// let mut frames=vec![];
/// rx.process(&bits,&mut frames);
/// assert_eq!(frames[0].bit_len,11);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct FixedFramer {
    check: Option<Crc>,
    whitening: Option<Lfsr>,
    marker: SyncWord,
    limit: u8,
    both: bool,
    overlap: bool,
    window: Window,
    pending: VecDeque<FrameMeta>,
    ring: Vec<Bit>,
    cursor: usize,
    bytes: Vec<u8>,
    bits: usize,
    tracking: Tracking,
    deadline: Option<u64>,
    earliest: u64,
    reception: Reception,
}

impl FixedFramer {
    /// Accepts 1 through 1,048,576 payload bits after the marker.
    pub fn new(marker: SyncWord, bits: usize) -> Result<Self, ConfigError> {
        if !(1..=1 << 20).contains(&bits) {
            return Err(ConfigError("fixed payload bits"));
        }
        Ok(Self {
            check: None,
            whitening: None,
            marker,
            limit: 0,
            both: false,
            overlap: false,
            window: Window::default(),
            pending: VecDeque::with_capacity(1),
            ring: vec![0; bits],
            cursor: 0,
            bytes: vec![0; bits.div_ceil(8)],
            bits,
            tracking: Tracking::default(),
            deadline: None,
            earliest: 0,
            reception: Reception::default(),
        })
    }
    /// Appends a CRC most significant bit first, outside the payload.
    /// Full bytes use the model's input order. A partial byte contributes
    /// only its meaningful high bits, in transmission order.
    pub fn with_crc(mut self, model: Algorithm) -> Self {
        self.ring.resize(self.bits + usize::from(model.width()), 0);
        self.check = Some(Crc::new(model));
        if self.overlap {
            self.pending = VecDeque::with_capacity(self.ring.len());
        }
        self.reset();
        self
    }
    /// Applies a fresh additive sequence to the entire body including
    /// any CRC. The marker is transmitted unchanged.
    pub fn with_whitening(mut self, mut pn: Lfsr) -> Self {
        pn.reset();
        self.whitening = Some(pn);
        self.reset();
        self
    }
    /// Allows Hamming errors and optionally reversed markers and data.
    pub fn sync(mut self, max_errors: u8, both: bool) -> Result<Self, ConfigError> {
        self.marker.check(max_errors, both)?;
        self.limit = max_errors;
        self.both = both;
        self.reset();
        Ok(self)
    }
    /// Keeps matches starting inside another marker or payload. Limits
    /// the preallocated candidate queue to 65536 payload bits.
    pub fn overlapping(mut self) -> Result<Self, ConfigError> {
        if self.bits > 65536 {
            return Err(ConfigError("overlap window"));
        }
        self.pending = VecDeque::with_capacity(self.ring.len());
        self.overlap = true;
        self.reset();
        Ok(self)
    }
    /// Allows this many consecutive missed frame periods while locked.
    pub fn tolerate_misses(mut self, n: u32) -> Self {
        self.tracking = Tracking::new(n);
        self
    }
    /// Current lock and miss counters.
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }
    /// Measurements for markers completed from now on.
    pub fn set_reception(&mut self, radio: Reception) {
        self.reception = radio;
    }
    /// Returns an error while any detected payload is incomplete.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.pending.is_empty() {
            Ok(())
        } else {
            Err(ConfigError("incomplete fixed frame"))
        }
    }
    /// Appends a marker and payload. Unused low bits are ignored.
    pub fn encode(&self, bytes: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        if bytes.len() != self.bytes.len() {
            return Err(ConfigError("fixed payload length"));
        }
        self.marker.write(out);
        let start = out.len();
        write_bits(bytes, self.bits, out);
        if let Some(crc) = &self.check {
            let value = crc.packed(bytes, self.bits);
            out.extend((0..crc.width()).rev().map(|j| (value >> j) as u8 & 1));
        }
        if let Some(mut pn) = self.whitening.clone() {
            for b in &mut out[start..] {
                *b ^= pn.next_bit();
            }
        }
        Ok(())
    }

    /// Streams borrowed frames without allocating payload buffers.
    pub fn process_with(&mut self, input: &[Bit], mut emit: impl FnMut(Frame<&[u8]>)) {
        let period = u64::from(self.marker.width) + self.ring.len() as u64;
        for &bit in input {
            self.ring[self.cursor] = bit & 1;
            self.cursor = (self.cursor + 1) % self.ring.len();
            self.window.push(bit);
            let now = self.window.count;
            let due = self
                .pending
                .front()
                .is_some_and(|meta| now - meta.start == period);
            if due {
                let meta = self.pending.pop_front().expect("due candidate");
                self.bytes.fill(0);
                let samples = self.ring[self.cursor..]
                    .iter()
                    .chain(&self.ring[..self.cursor]);
                let mut received = 0u64;
                let mut pn = self.whitening.clone();
                for (i, &sample) in samples.enumerate() {
                    let bit =
                        sample ^ u8::from(meta.inverted) ^ pn.as_mut().map_or(0, Lfsr::next_bit);
                    if i < self.bits {
                        self.bytes[i / 8] |= bit << (7 - i % 8);
                    } else {
                        received = (received << 1) | u64::from(bit);
                    }
                }
                let check = self
                    .check
                    .as_ref()
                    .map(|c| c.packed(&self.bytes, self.bits) == received);
                self.tracking.record(check.unwrap_or(true));
                self.deadline = Some(now.saturating_add(period));
                emit(Frame::view(&self.bytes, self.bits, check, meta));
                if !self.overlap {
                    // Require a fresh complete marker after a disjoint frame.
                    self.earliest = now;
                }
            } else if self.deadline == Some(now) {
                self.tracking.record(false);
                self.deadline = Some(now.saturating_add(period));
            }
            if self.overlap || (self.pending.is_empty() && !due) {
                if let Some(hit) = self
                    .window
                    .detect(self.marker, self.limit, self.both, 0)
                    .filter(|h| h.start >= self.earliest)
                {
                    self.pending.push_back(FrameMeta {
                        start: hit.start,
                        inverted: hit.inverted,
                        sync_errors: hit.errors,
                        block_index: None,
                        reception: self.reception,
                    });
                }
            }
        }
    }
}

impl Block for FixedFramer {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.process_with(input, |view| out.push(view.into_owned()));
    }
    fn reset(&mut self) {
        self.pending.clear();
        self.window = Window::default();
        self.cursor = 0;
        self.deadline = None;
        self.earliest = 0;
        self.tracking.reset();
        self.reception = Reception::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_candidates_and_incomplete_body() -> Result<(), ConfigError> {
        let word = SyncWord::new(0, 5)?;
        for n in [0, usize::MAX] {
            assert!(FixedFramer::new(word, n).is_err());
        }
        assert!(FixedFramer::new(word, 65537)?.overlapping().is_err());
        let mut f = FixedFramer::new(word, 4)?;
        let mut out = vec![];
        assert!(f.encode(&[], &mut out).is_err());
        assert!(out.is_empty());
        f.process(&[0; 8], &mut vec![]);
        assert!(f.finish().is_err());
        f.process(&[0; 2], &mut vec![]);
        assert!(f.finish().is_ok());
        Ok(())
    }
}
