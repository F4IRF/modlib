use super::{BitOrder, ConfigError};

fn check_position(len: usize, pos: usize) -> Result<(), ConfigError> {
    if pos > len.saturating_mul(8) {
        return Err(ConfigError("bit offset"));
    }
    Ok(())
}

fn end(len: usize, pos: usize, width: u8) -> Result<usize, ConfigError> {
    if !(1..=64).contains(&width) {
        return Err(ConfigError("field width"));
    }
    let next = pos
        .checked_add(usize::from(width))
        .ok_or(ConfigError("bit offset"))?;
    check_position(len, next)?;
    Ok(next)
}

/// Reads unsigned fields from packed bytes. MSB-first starts at bit 7
/// and consumes the highest field bit first. LSB-first reverses both orders.
///
/// ```
/// use modlib::bits::{BitOrder, BitReader};
/// let mut r = BitReader::new(&[0x01, 0x80], BitOrder::MsbFirst);
/// r.seek(7)?;
/// assert_eq!(r.read(2)?, 3);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct BitReader<'a> {
    bytes: &'a [u8],
    order: BitOrder,
    pos: usize,
}

impl<'a> BitReader<'a> {
    /// Starts at offset zero.
    pub fn new(bytes: &'a [u8], order: BitOrder) -> Self {
        Self {
            bytes,
            order,
            pos: 0,
        }
    }
    /// Bit offset of the next field.
    pub fn position(&self) -> usize {
        self.pos
    }
    /// Moves to any bit boundary including the end.
    pub fn seek(&mut self, pos: usize) -> Result<(), ConfigError> {
        check_position(self.bytes.len(), pos)?;
        self.pos = pos;
        Ok(())
    }
    /// Reads 1 to 64 bits. Errors leave the cursor unchanged.
    pub fn read(&mut self, width: u8) -> Result<u64, ConfigError> {
        let next = end(self.bytes.len(), self.pos, width)?;
        let mut value = 0;
        for i in 0..width {
            let at = self.pos + usize::from(i);
            let bit = self.bytes[at / 8] >> self.order.shift(8, (at % 8) as u8);
            value |= u64::from(bit & 1) << self.order.shift(width, i);
        }
        self.pos = next;
        Ok(value)
    }
}

/// Writes unsigned fields into a caller-owned buffer. Uses [BitReader]'s
/// conventions and preserves all bits outside the field.
///
/// ```
/// use modlib::bits::{BitOrder, BitWriter};
/// let mut bytes = [0; 2];
/// let mut w = BitWriter::new(&mut bytes, BitOrder::MsbFirst);
/// w.seek(7)?;
/// w.write(2, 3)?;
/// assert_eq!(bytes, [1, 0x80]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Debug)]
pub struct BitWriter<'a> {
    bytes: &'a mut [u8],
    order: BitOrder,
    pos: usize,
}

impl<'a> BitWriter<'a> {
    /// Starts at offset zero.
    pub fn new(bytes: &'a mut [u8], order: BitOrder) -> Self {
        Self {
            bytes,
            order,
            pos: 0,
        }
    }
    /// Bit offset of the next field.
    pub fn position(&self) -> usize {
        self.pos
    }
    /// Moves to any bit boundary including the end.
    pub fn seek(&mut self, pos: usize) -> Result<(), ConfigError> {
        check_position(self.bytes.len(), pos)?;
        self.pos = pos;
        Ok(())
    }
    /// Writes 1 to 64 bits. Rejects overflow without touching the buffer or cursor.
    pub fn write(&mut self, width: u8, value: u64) -> Result<(), ConfigError> {
        let next = end(self.bytes.len(), self.pos, width)?;
        if width < 64 && value >> width != 0 {
            return Err(ConfigError("field value"));
        }
        for i in 0..width {
            let at = self.pos + usize::from(i);
            let shift = self.order.shift(8, (at % 8) as u8);
            let bit = (value >> self.order.shift(width, i)) as u8 & 1;
            let byte = &mut self.bytes[at / 8];
            *byte = (*byte & !(1 << shift)) | (bit << shift);
        }
        self.pos = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_write_is_atomic() -> Result<(), ConfigError> {
        let mut bytes = [0xa5; 2];
        let mut w = BitWriter::new(&mut bytes, BitOrder::LsbFirst);
        w.seek(9)?;
        assert!(w.seek(17).is_err());
        assert!(w.write(1, 2).is_err());
        assert!(w.write(8, 0).is_err());
        assert_eq!(w.position(), 9);
        assert_eq!(bytes, [0xa5; 2]);
        Ok(())
    }
    #[test]
    fn read_boundaries() -> Result<(), ConfigError> {
        let mut r = BitReader::new(&[0xa0, 0x03], BitOrder::LsbFirst);
        r.seek(4)?;
        assert_eq!(r.read(8)?, 0x3a);
        for n in [0, 65, 5] {
            assert!(r.read(n).is_err());
        }
        assert!(r.seek(usize::MAX).is_err());
        assert_eq!(r.position(), 12);
        r.seek(16)?;
        assert!(r.read(1).is_err());
        Ok(())
    }
}
