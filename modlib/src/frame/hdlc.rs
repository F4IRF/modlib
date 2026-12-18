use super::{
    BitStuffer, BitUnstuffer, Crc, Frame, FrameMeta, Reception, Tracking, crc::catalog::CRC16_X25,
};
use crate::{Bit, Block, ConfigError};

const FLAG: [Bit; 8] = [0, 1, 1, 1, 1, 1, 1, 0];

/// Bit-synchronous HDLC, using LSB-first octets, bit stuffing and FCS-16
/// (RFC 1662 sections 3 and 5). Line coding is a separate step. A closing
/// flag doubles as the next opening flag. Invalid FCS frames are delivered.
///
/// ```
/// use modlib::{Block,frame::Hdlc};
/// let mut h=Hdlc::new(1,256)?;
/// let mut bits=vec![];
/// h.encode(&[0x7e,0xff],&mut bits)?;
/// let mut frames=vec![];
/// h.process(&bits,&mut frames);
/// assert!(frames[0].crc_ok);
/// assert_eq!(frames[0].bytes,[0x7e,0xff]);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Hdlc {
    min: usize,
    bytes: Vec<u8>,
    crc: Crc,
    used: usize,
    raw: u8,
    pending: u8,
    count: u64,
    meta: Option<FrameMeta>,
    reception: Reception,
    unstuffer: BitUnstuffer,
    tracking: Tracking,
    aborts: u64,
}

impl Hdlc {
    /// Inclusive payload range excluding the FCS. Maximum 65535 octets.
    pub fn new(min: usize, max: usize) -> Result<Self, ConfigError> {
        if min > max || max > 65535 {
            return Err(ConfigError("HDLC lengths"));
        }
        Ok(Self {
            min,
            bytes: vec![0; max + 2],
            crc: Crc::new(CRC16_X25),
            used: 0,
            raw: 0,
            pending: 0,
            count: 0,
            meta: None,
            reception: Reception::default(),
            unstuffer: BitStuffer::hdlc().inverse(),
            tracking: Tracking::default(),
            aborts: 0,
        })
    }
    /// Allows this many malformed, aborted or failed frames while locked.
    pub fn tolerate_misses(mut self, n: u32) -> Self {
        self.tracking = Tracking::new(n);
        self
    }
    /// Current lock and miss counters.
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }
    /// Number of seven-one aborts since reset.
    pub fn aborts(&self) -> u64 {
        self.aborts
    }
    /// Measurements captured at the next opening flag.
    pub fn set_reception(&mut self, radio: Reception) {
        self.reception = radio;
    }
    /// Returns an error for an unterminated body. Idle flags are complete.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.meta.is_some() && (self.used > 0 || self.pending > 0) {
            Err(ConfigError("incomplete HDLC frame"))
        } else {
            Ok(())
        }
    }

    fn send(&self, payload: &[u8], out: &mut Vec<Bit>, opening: bool) -> Result<(), ConfigError> {
        if !(self.min..=self.bytes.len() - 2).contains(&payload.len()) {
            return Err(ConfigError("HDLC payload"));
        }
        let fcs = self.crc.packed(payload, payload.len() * 8) as u16;
        if opening {
            out.extend(FLAG);
        }
        let mut stuff = BitStuffer::hdlc();
        for byte in payload.iter().copied().chain(fcs.to_le_bytes()) {
            for i in 0..8 {
                stuff.write(byte >> i, out);
            }
        }
        out.extend(FLAG);
        Ok(())
    }
    /// Appends both flags, the payload and its FCS, stuffing the entire body.
    pub fn encode(&self, payload: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        self.send(payload, out, true)
    }
    /// Shares the preceding closing flag. Requires an output ending in a flag.
    pub fn append(&self, payload: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        if !out.ends_with(&FLAG) {
            return Err(ConfigError("missing HDLC flag"));
        }
        self.send(payload, out, false)
    }

    fn reject(&mut self) {
        self.meta = None;
        self.tracking.record(false);
    }
    fn body(&mut self, raw: Bit) {
        match self.unstuffer.read(raw) {
            Ok(None) => (),
            Ok(Some(bit)) if self.used < self.bytes.len() * 8 => {
                let byte = &mut self.bytes[self.used / 8];
                *byte = (*byte >> 1) | (bit << 7);
                self.used += 1;
            }
            _ => self.reject(),
        }
    }
    fn close(&mut self, meta: FrameMeta, emit: &mut impl FnMut(Frame<&[u8]>)) {
        if self.used == 0 {
            return;
        }
        if self.used % 8 != 0 || self.used / 8 < self.min + 2 || self.unstuffer.finish().is_err() {
            self.reject();
            return;
        }
        let len = self.used / 8 - 2;
        let fcs = u16::from_le_bytes([self.bytes[len], self.bytes[len + 1]]);
        let payload = &self.bytes[..len];
        let ok = self.crc.packed(payload, len * 8) == u64::from(fcs);
        self.tracking.record(ok);
        emit(Frame::view(payload, len * 8, Some(ok), meta));
    }
    /// Delays body decisions until the next eight bits rule out a flag.
    /// Payload slices are borrowed only during the callback.
    pub fn process_with(&mut self, input: &[Bit], mut emit: impl FnMut(Frame<&[u8]>)) {
        for &sample in input {
            self.count = self.count.saturating_add(1);
            self.raw = (self.raw << 1) | (sample & 1);
            self.pending += 1;
            if self.pending >= 7 && self.raw & 0x7f == 0x7f && self.meta.is_some() {
                self.aborts = self.aborts.saturating_add(1);
                self.reject();
            }
            if self.pending < 8 {
                continue;
            }
            if self.raw == 0x7e {
                if let Some(meta) = self.meta {
                    self.close(meta, &mut emit);
                }
                self.meta = Some(FrameMeta {
                    start: self.count - 8,
                    reception: self.reception,
                    ..Default::default()
                });
                self.unstuffer.reset();
                self.used = 0;
                self.pending = 0;
            } else {
                self.pending = 7;
                if self.meta.is_some() {
                    self.body(self.raw >> 7);
                }
            }
        }
    }
}

impl Block for Hdlc {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.process_with(input, |view| out.push(view.into_owned()));
    }
    fn reset(&mut self) {
        self.raw = 0;
        self.pending = 0;
        self.count = 0;
        self.meta = None;
        self.tracking.reset();
        self.aborts = 0;
        self.reception = Reception::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_aborts_and_partials_then_recovers() -> Result<(), ConfigError> {
        assert!(Hdlc::new(2, 1).is_err());
        assert!(Hdlc::new(1, usize::MAX).is_err());
        let mut h = Hdlc::new(1, 2)?;
        let mut wire = vec![];
        assert!(h.append(&[1], &mut wire).is_err());
        assert!(h.encode(&[], &mut wire).is_err());
        assert!(h.encode(&[0; 3], &mut wire).is_err());
        wire.extend(FLAG);
        wire.extend([1; 7]);
        wire.extend(FLAG);
        wire.extend([0; 33]);
        wire.extend(FLAG);
        wire.push(0);
        h.encode(&[0xff], &mut wire)?;
        let mut out = vec![];
        h.process(&wire[..12], &mut out);
        assert!(h.finish().is_err());
        h.process(&wire[12..], &mut out);
        h.finish()?;
        assert_eq!(h.aborts(), 1);
        assert_eq!(h.tracking().failures(), 3);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].bytes, [255]);
        Ok(())
    }
}
