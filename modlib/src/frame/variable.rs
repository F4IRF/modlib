use super::{
    Algorithm, Crc, Frame, FrameMeta, LengthField, Reception, SyncWord, Tracking, detect::Window,
    fixed::write_bits,
};
use crate::{Bit, Block, ConfigError};

/// Marker followed by a fixed header, a bounded number of payload bytes,
/// and an optional CRC. Output retains the header. Bytes are MSB-first.
///
/// ```
/// use modlib::{Block,bits::BitOrder,frame::{LengthFramer,LengthField,SyncWord}};
/// let field=LengthField::new(1,0,8,BitOrder::MsbFirst)?;
/// let mut rx=LengthFramer::new(SyncWord::new(0xae,8)?,field,32)?;
/// let mut bits=vec![];
/// rx.encode(&[2,0xaa,0xbb],&mut bits)?;
/// let mut frames=vec![];
/// rx.process(&bits,&mut frames);
/// assert_eq!(frames[0].bytes,[2,0xaa,0xbb]);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct LengthFramer {
    marker: SyncWord,
    field: LengthField,
    window: Window,
    limit: u8,
    both: bool,
    check: Option<Crc>,
    tracking: Tracking,
    reception: Reception,
    meta: Option<FrameMeta>,
    bytes: Vec<u8>,
    target: usize,
    used: usize,
    trailer: u64,
    earliest: u64,
}

impl LengthFramer {
    /// Preallocates at most 131072 bytes including the header. No allocation
    /// size is ever taken from an incoming frame.
    pub fn new(
        marker: SyncWord,
        field: LengthField,
        max_payload: usize,
    ) -> Result<Self, ConfigError> {
        if max_payload > 131072 - field.header {
            return Err(ConfigError("maximum payload"));
        }
        Ok(Self {
            marker,
            field,
            window: Window::default(),
            limit: 0,
            both: false,
            check: None,
            tracking: Tracking::default(),
            reception: Reception::default(),
            meta: None,
            bytes: vec![0; field.header + max_payload],
            target: field.header,
            used: 0,
            trailer: 0,
            earliest: 0,
        })
    }
    /// Allows Hamming errors and reversed polarity.
    pub fn sync(mut self, max_errors: u8, both: bool) -> Result<Self, ConfigError> {
        self.marker.check(max_errors, both)?;
        self.limit = max_errors;
        self.both = both;
        self.reset();
        Ok(self)
    }
    /// Check the header and payload. The trailer is MSB-first.
    pub fn with_crc(mut self, model: Algorithm) -> Self {
        self.check = Some(Crc::new(model));
        self.reset();
        self
    }
    /// Allows this many malformed or failed frames while locked.
    pub fn tolerate_misses(mut self, n: u32) -> Self {
        self.tracking = Tracking::new(n);
        self
    }
    /// Lock and failure counters. Idle time between packets is unbounded.
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }
    /// Measurements for the next detected marker.
    pub fn set_reception(&mut self, radio: Reception) {
        self.reception = radio;
    }
    /// Returns an error while a header, payload or CRC remains incomplete.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.meta.is_none() {
            Ok(())
        } else {
            Err(ConfigError("incomplete variable frame"))
        }
    }
    /// Sends a header and payload with an already populated length field.
    /// Use [LengthField::write] to populate it before calling this method.
    pub fn encode(&self, packet: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        let h = self.field.header;
        if packet.len() < h
            || packet.len() > self.bytes.len()
            || self.field.read(&packet[..h])? != packet.len() - h
        {
            return Err(ConfigError("variable frame length"));
        }
        self.marker.write(out);
        write_bits(packet, packet.len() * 8, out);
        if let Some(crc) = &self.check {
            let value = crc.packed(packet, packet.len() * 8);
            out.extend((0..crc.width()).rev().map(|j| (value >> j) as u8 & 1));
        }
        Ok(())
    }

    fn search(&mut self) {
        if let Some(hit) = self
            .window
            .detect(self.marker, self.limit, self.both, 0)
            .filter(|h| h.start >= self.earliest)
        {
            self.meta = Some(FrameMeta {
                start: hit.start,
                inverted: hit.inverted,
                sync_errors: hit.errors,
                block_index: None,
                reception: self.reception,
            });
            self.target = self.field.header;
            self.used = 0;
            self.trailer = 0;
        }
    }

    /// Emits borrowed views. Invalid lengths count as misses and restart
    /// search immediately, including a marker ending on the last header bit.
    pub fn process_with(&mut self, input: &[Bit], mut emit: impl FnMut(Frame<&[u8]>)) {
        let h = self.field.header;
        let trailer = self.check.as_ref().map_or(0, |c| usize::from(c.width()));
        for &sample in input {
            self.window.push(sample);
            let Some(meta) = self.meta else {
                self.search();
                continue;
            };
            let bit = (sample & 1) ^ u8::from(meta.inverted);
            if self.used < self.target * 8 {
                let b = &mut self.bytes[self.used / 8];
                *b = (*b << 1) | bit;
            } else {
                self.trailer = (self.trailer << 1) | u64::from(bit);
            }
            self.used += 1;
            if self.used == h * 8 {
                let size = self.field.read(&self.bytes[..h]);
                match size {
                    Ok(n) if n <= self.bytes.len() - h => self.target = h + n,
                    _ => {
                        self.tracking.record(false);
                        self.meta = None;
                        self.search();
                        continue;
                    }
                }
            }
            if self.used == self.target * 8 + trailer {
                let bytes = &self.bytes[..self.target];
                let check = self
                    .check
                    .as_ref()
                    .map(|c| c.packed(bytes, self.target * 8) == self.trailer);
                self.tracking.record(check.unwrap_or(true));
                self.meta = None;
                self.earliest = self.window.count;
                emit(Frame::view(bytes, self.target * 8, check, meta));
            }
        }
    }
}

impl Block for LengthFramer {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.process_with(input, |view| out.push(view.into_owned()));
    }
    fn reset(&mut self) {
        self.meta = None;
        self.window = Window::default();
        self.earliest = 0;
        self.tracking.reset();
        self.reception = Reception::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bits::BitOrder;
    #[test]
    fn bounded_lengths_and_recovery() -> Result<(), ConfigError> {
        let word = SyncWord::new(0xaa, 8)?;
        let field = LengthField::new(1, 0, 8, BitOrder::MsbFirst)?;
        assert!(LengthFramer::new(word, field, usize::MAX).is_err());
        let mut f = LengthFramer::new(word, field, 1)?;
        let mut wire = vec![];
        for packet in [&[][..], &[1], &[2, 3, 4]] {
            assert!(f.encode(packet, &mut wire).is_err());
        }
        assert!(wire.is_empty());
        word.write(&mut wire);
        f.encode(&[0], &mut wire)?;
        let mut out = vec![];
        f.process(&wire[..16], &mut out);
        assert!(f.finish().is_err());
        f.process(&wire[16..], &mut out);
        assert!(f.finish().is_ok());
        assert_eq!(f.tracking().failures(), 1);
        assert_eq!(out[0].bytes, [0]);
        Ok(())
    }
}
