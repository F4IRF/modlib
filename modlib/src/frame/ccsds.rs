use super::{
    FixedFramer, Frame, Reception, SyncWord, TmHeader, Tracking, crc::catalog::CRC16_CCITT_FALSE,
};
use crate::{Bit, Block, ConfigError, fec::Lfsr};

/// CCSDS 131.0-B-5 section 10 sequence selection.
///
/// ```
/// use modlib::frame::{Ccsds,Randomization};
/// let receiver=Ccsds::new(223,Randomization::Long,true)?;
/// receiver.finish()?;
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Randomization {
    /// No link randomization.
    Off,
    /// Legacy sequence with period 255.
    Short,
    /// Sequence with period 131071.
    Long,
}

/// TM transfer frames with a 32-bit attached synchronization marker,
/// optional randomization and optional frame error control field (FECF).
/// Incoming headers remain available for [TmHeader::parse] on failed checks.
///
/// ```
/// use modlib::{Block,frame::{Ccsds,Randomization,TmHeader}};
/// let mut rx=Ccsds::new(9,Randomization::Long,true)?;
/// let mut bits=vec![];
/// rx.encode(&[0x01,0x24,0,0,0x18,0,0xaa],&mut bits)?;
/// let mut frames=vec![];
/// rx.process(&bits,&mut frames);
/// assert!(frames[0].crc_ok);
/// assert_eq!(TmHeader::parse(&frames[0].bytes)?.spacecraft,18);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Ccsds(FixedFramer);
impl Ccsds {
    /// TM frame length includes the optional two-byte FECF, excluding
    /// the attached marker. At least one data octet must follow the header.
    pub fn new(frame_bytes: usize, pn: Randomization, fecf: bool) -> Result<Self, ConfigError> {
        let trailer = if fecf { 2 } else { 0 };
        if frame_bytes < 7 + trailer {
            return Err(ConfigError("TM length"));
        }
        let rx = Self::codeblock(frame_bytes - trailer, pn)?;
        Ok(Self(if fecf {
            rx.with_crc(CRC16_CCITT_FALSE)
        } else {
            rx
        }))
    }
    /// Separates a coded block after ASM acquisition and derandomization.
    /// Use before channel decoding when FEC covers the transfer frame.
    /// No TM header or FECF is assumed at this boundary.
    pub fn codeblock(bytes: usize, pn: Randomization) -> Result<FixedFramer, ConfigError> {
        let bits = bytes
            .checked_mul(8)
            .ok_or(ConfigError("codeblock length"))?;
        let rx = FixedFramer::new(SyncWord::new(0x1acffc1d, 32)?, bits)?;
        Ok(match pn {
            Randomization::Off => rx,
            Randomization::Short => rx.with_whitening(Lfsr::fibonacci(8, 0xa9, 255)?),
            Randomization::Long => {
                rx.with_whitening(Lfsr::fibonacci(17, 0x4001, 0b11000111000111000)?)
            }
        })
    }
    /// Configures the ASM Hamming threshold and polarity search.
    pub fn sync(self, max_errors: u8, both: bool) -> Result<Self, ConfigError> {
        Ok(Self(self.0.sync(max_errors, both)?))
    }
    /// Allows this many failed or missed frames while locked.
    pub fn tolerate_misses(self, n: u32) -> Self {
        Self(self.0.tolerate_misses(n))
    }
    /// Current lock and miss counters.
    pub fn tracking(&self) -> Tracking {
        self.0.tracking()
    }
    /// Measurements for the next ASM.
    pub fn set_reception(&mut self, radio: Reception) {
        self.0.set_reception(radio);
    }
    /// Validates the version and length, then appends the ASM and frame.
    /// Supply the complete frame including the primary header, without FECF.
    pub fn encode(&self, frame: &[u8], out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        TmHeader::parse(frame)?;
        self.0.encode(frame, out)
    }
    /// Receives borrowed TM frames, excluding the ASM and any FECF.
    pub fn process_with(&mut self, input: &[Bit], emit: impl FnMut(Frame<&[u8]>)) {
        self.0.process_with(input, emit);
    }
    /// Reports an incomplete frame after an ASM.
    pub fn finish(&self) -> Result<(), ConfigError> {
        self.0.finish()
    }
}
impl Block for Ccsds {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.0.process(input, out);
    }
    fn reset(&mut self) {
        self.0.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_and_lengths() -> Result<(), ConfigError> {
        for n in [0, 8, usize::MAX] {
            assert!(Ccsds::new(n, Randomization::Long, true).is_err());
        }
        let mut rx = Ccsds::new(7, Randomization::Off, false)?.tolerate_misses(1);
        let mut out = vec![];
        assert!(rx.encode(&[255; 7], &mut out).is_err());
        rx.encode(&[0; 7], &mut out)?;
        rx.set_reception(Reception {
            level_db: Some(-2.0),
            ..Default::default()
        });
        rx.process_with(&out, |f| {
            assert_eq!(f.meta.reception.level_db, Some(-2.0));
            assert_eq!(f.check(), None);
        });
        assert_eq!(rx.tracking().missed(), 0);
        rx.finish()
    }
}
