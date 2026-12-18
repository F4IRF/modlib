//! Named bit ranges on packed protocol data. Positions start at zero.

use super::ProtoError;
use crate::{
    bits::{BitOrder, BitReader, BitWriter},
    frame::Frame,
};

/// Named MSB-first range. Bounds and widths are checked on each access,
/// so a layout can be declared with constants.
///
/// ```
/// use modlib::proto::fields::Field;
/// const ADDRESS: Field = Field::new("address", 5, 11);
/// let mut bytes = [0; 2];
/// ADDRESS.write(&mut bytes, 0x645)?;
/// assert_eq!(ADDRESS.read(&bytes)?, 0x645);
/// # Ok::<(), modlib::proto::ProtoError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Field {
    name: &'static str,
    offset: usize,
    width: u8,
    order: BitOrder,
}
impl Field {
    /// Describes a field of 1..=64 bits.
    pub const fn new(name: &'static str, offset: usize, width: u8) -> Self {
        Self {
            name,
            offset,
            width,
            order: BitOrder::MsbFirst,
        }
    }
    /// Selects the bit and field order used by [BitReader].
    pub const fn order(mut self, order: BitOrder) -> Self {
        self.order = order;
        self
    }
    /// Extracts an unsigned integer.
    pub fn read(self, bytes: &[u8]) -> Result<u64, ProtoError> {
        let mut r = BitReader::new(bytes, self.order);
        r.seek(self.offset)
            .and_then(|_| r.read(self.width))
            .map_err(|_| ProtoError::Field(self.name))
    }
    /// Checks the meaningful bit count, including on partial final octets.
    /// Use [super::checked] separately for integrity.
    pub fn read_frame<B: AsRef<[u8]>>(self, frame: &Frame<B>) -> Result<u64, ProtoError> {
        if self
            .offset
            .checked_add(usize::from(self.width))
            .is_none_or(|end| end > frame.bit_len)
        {
            return Err(ProtoError::Field(self.name));
        }
        self.read(frame.bytes.as_ref())
    }
    /// Extracts a two's complement value with sign extension.
    pub fn signed(self, bytes: &[u8]) -> Result<i64, ProtoError> {
        let unsigned = self.read(bytes)?;
        let shift = 64 - self.width;
        Ok(((unsigned << shift) as i64) >> shift)
    }
    /// Writes a value without modifying the surrounding bits.
    pub fn write(self, bytes: &mut [u8], value: u64) -> Result<(), ProtoError> {
        let mut w = BitWriter::new(bytes, self.order);
        w.seek(self.offset)
            .and_then(|_| w.write(self.width, value))
            .map_err(|_| ProtoError::Field(self.name))
    }
    /// Writes a two's complement value, rejecting truncation.
    pub fn write_signed(self, bytes: &mut [u8], value: i64) -> Result<(), ProtoError> {
        if !(1..=64).contains(&self.width) {
            return Err(ProtoError::Field(self.name));
        }
        let shift = 64 - self.width;
        if value << shift >> shift != value {
            return Err(ProtoError::Field(self.name));
        }
        self.write(bytes, value as u64 & (u64::MAX >> shift))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_layouts_are_atomic() {
        let mut buf = [42; 8];
        for (off, width) in [(0, 0), (0, 65), (usize::MAX, 1), (32, 64)] {
            let f = Field::new("address", off, width);
            assert_eq!(f.signed(&buf), Err(ProtoError::Field("address")));
            assert!(f.write_signed(&mut buf, 0).is_err());
        }
        assert!(
            Field::new("address", 0, 3)
                .write_signed(&mut buf, -5)
                .is_err()
        );
        assert_eq!(buf, [42; 8]);
    }
}
