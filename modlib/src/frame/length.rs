use crate::{
    ConfigError,
    bits::{BitOrder, BitReader, BitWriter},
};

/// Byte-count field inside a packed header. The field order is independent
/// of the MSB-first order of the serialized octets.
///
/// ```
/// use modlib::{bits::BitOrder,frame::LengthField};
/// let field=LengthField::new(2,3,11,BitOrder::MsbFirst)?.bias(-2);
/// let mut header=[0;2];
/// field.write(&mut header,9)?;
/// assert_eq!(field.read(&header)?,9);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct LengthField {
    pub(super) header: usize,
    offset: usize,
    width: u8,
    order: BitOrder,
    bias: i32,
}

impl LengthField {
    /// Header length in bytes, bit offset, 1..=32 field bits and field order.
    pub fn new(
        header: usize,
        offset: usize,
        width: u8,
        order: BitOrder,
    ) -> Result<Self, ConfigError> {
        if !(1..=65535).contains(&header)
            || !(1..=32).contains(&width)
            || offset.saturating_add(usize::from(width)) > header * 8
        {
            return Err(ConfigError("length field"));
        }
        Ok(Self {
            header,
            offset,
            width,
            order,
            bias: 0,
        })
    }
    /// Payload bytes = transmitted count + bias. Use a negative value
    /// when the count also includes the header or a trailer.
    pub fn bias(mut self, bytes: i32) -> Self {
        self.bias = bytes;
        self
    }
    /// Reads the payload length, checking the header size and signed bias.
    pub fn read(self, header: &[u8]) -> Result<usize, ConfigError> {
        if header.len() != self.header {
            return Err(ConfigError("header length"));
        }
        let mut reader = BitReader::new(header, self.order);
        reader.seek(self.offset)?;
        let raw = reader.read(self.width)? as i64;
        usize::try_from(raw + i64::from(self.bias)).map_err(|_| ConfigError("payload length"))
    }
    /// Updates the field while preserving unrelated header bits.
    pub fn write(self, header: &mut [u8], payload: usize) -> Result<(), ConfigError> {
        if header.len() != self.header {
            return Err(ConfigError("header length"));
        }
        let raw = i64::try_from(payload)
            .ok()
            .and_then(|x| x.checked_sub(i64::from(self.bias)))
            .and_then(|x| u64::try_from(x).ok())
            .ok_or(ConfigError("payload length"))?;
        let mut writer = BitWriter::new(header, self.order);
        writer.seek(self.offset)?;
        writer.write(self.width, raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_lengths() -> Result<(), ConfigError> {
        for (h, o, w) in [
            (0, 0, 1),
            (1, usize::MAX, 1),
            (2, 0, 0),
            (2, 15, 2),
            (8, 0, 33),
        ] {
            assert!(LengthField::new(h, o, w, BitOrder::LsbFirst).is_err());
        }
        let field = LengthField::new(1, 1, 6, BitOrder::LsbFirst)?.bias(-2);
        assert!(field.read(&[]).is_err());
        assert!(field.read(&[0]).is_err());
        assert!(field.write(&mut [], 1).is_err());
        assert!(field.write(&mut [0], usize::MAX).is_err());
        assert!(field.write(&mut [0], 62).is_err());
        let mut bytes = [0x81];
        field.write(&mut bytes, 1)?;
        assert_eq!(bytes, [0x87]);
        assert_eq!(field.read(&bytes)?, 1);
        Ok(())
    }
}
