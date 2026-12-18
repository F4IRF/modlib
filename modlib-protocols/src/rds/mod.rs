//! Radio Data System groups from ordered, syndrome-checked 26-bit blocks.
mod charset;
mod receiver;
pub use charset::{decode_text, encode_text};
pub use receiver::{RdsEvent, RdsReceiver};
mod text;
use crate::{Message, ProtoError};
use modlib::{
    Bit,
    frame::{BlockSync, Frame},
    proto::checked,
};
pub use text::StationText;

/// Four RDS information words without their checkwords.
///
/// ```
/// use modlib_protocols::rds::Group;
/// let g = Group::new([0x1234, 0x0800, 0x1234, 0x4142])?;
/// assert!(g.version_b());
/// assert_eq!(g.number(), 0);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Group {
    words: [u16; 4],
}
impl Group {
    /// Checks the repeated PI code on version B groups.
    pub fn new(words: [u16; 4]) -> Result<Self, ProtoError> {
        if words[1] & 0x0800 != 0 && words[2] != words[0] {
            return Err(ProtoError::Field("RDS repeated PI"));
        }
        Ok(Self { words })
    }
    /// Four information words in transmission order.
    pub fn words(self) -> [u16; 4] {
        self.words
    }
    /// Programme identification code.
    pub fn pi(self) -> u16 {
        self.words[0]
    }
    /// Group type number from 0 to 15.
    pub fn number(self) -> u8 {
        (self.words[1] >> 12) as u8
    }
    /// Whether block C uses the C-prime offset.
    pub fn version_b(self) -> bool {
        self.words[1] & 0x800 != 0
    }
    /// Traffic programme flag.
    pub fn traffic(self) -> bool {
        self.words[1] & 0x400 != 0
    }
    /// Programme type, before regional interpretation.
    pub fn programme_type(self) -> u8 {
        ((self.words[1] >> 5) & 31) as u8
    }
    /// Appends 104 bits with the appropriate cyclic offsets.
    pub fn encode(self, out: &mut Vec<Bit>) -> Result<(), ProtoError> {
        let sync = BlockSync::rds();
        for (i, w) in [0, 1, if self.version_b() { 3 } else { 2 }, 4]
            .into_iter()
            .zip(self.words)
        {
            sync.encode(u64::from(w), i, out)
                .map_err(|_| ProtoError::Field("RDS offset"))?;
        }
        Ok(())
    }
}
impl Message for Group {
    /// Accepts one complete verified group of eight big-endian bytes.
    fn decode(f: &Frame) -> Result<Self, ProtoError> {
        let b = checked(f)?;
        if f.bit_len != 64 {
            return Err(ProtoError::Length);
        }
        Self::new(std::array::from_fn(|i| {
            u16::from_be_bytes([b[2 * i], b[2 * i + 1]])
        }))
    }
    fn summary(&self) -> String {
        format!(
            "PI {:04X}  {}{}  PTY {}",
            self.pi(),
            self.number(),
            if self.version_b() { 'B' } else { 'A' },
            self.programme_type()
        )
    }
}

/// Groups [BlockSync::rds] outputs. Ignores leading B, C or D while
/// searching. Loss, corruption or an unexpected offset cancels assembly.
///
/// ```
/// use modlib_protocols::rds::GroupDecoder;
/// let d = GroupDecoder::default();
/// d.finish()?;
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct GroupDecoder {
    words: [u16; 4],
    used: usize,
    last: u64,
}
impl GroupDecoder {
    /// Discards an incomplete group.
    pub fn reset(&mut self) {
        self.used = 0;
    }
    /// Returns an error if a group is incomplete.
    pub fn finish(&self) -> Result<(), ProtoError> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(ProtoError::Length)
        }
    }
    /// Accepts one 16-bit information word, with the original bit offset.
    pub fn push<B: AsRef<[u8]>>(&mut self, f: &Frame<B>) -> Result<Option<Group>, ProtoError> {
        let result = self.accept(f);
        if result.is_err() {
            self.reset();
        }
        result
    }
    fn accept<B: AsRef<[u8]>>(&mut self, f: &Frame<B>) -> Result<Option<Group>, ProtoError> {
        let b = checked(f)?;
        if f.bit_len != 16 {
            return Err(ProtoError::Length);
        }
        let index = f.meta.block_index.ok_or(ProtoError::Field("RDS offset"))?;
        if index > 4 {
            return Err(ProtoError::Field("RDS offset"));
        }
        if index == 0 {
            self.reset();
        } else if self.used == 0 {
            return Ok(None);
        }
        let expected = match self.used {
            0 => 0,
            1 => 1,
            2 if self.words[1] & 0x800 == 0 => 2,
            2 => 3,
            _ => 4,
        };
        if expected != index || (self.used > 0 && self.last.checked_add(26) != Some(f.meta.start)) {
            return Err(ProtoError::Field("RDS block sequence"));
        }
        self.words[self.used] = u16::from_be_bytes([b[0], b[1]]);
        self.used += 1;
        self.last = f.meta.start;
        if self.used < 4 {
            return Ok(None);
        }
        self.reset();
        Group::new(self.words).map(Some)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_b_must_repeat_pi() {
        assert!(Group::new([42, 0x0800, 24, 0]).is_err());
    }
}
