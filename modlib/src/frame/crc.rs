//! Parameterized direct CRCs. The register is left aligned, even for
//! polynomials narrower than a byte. Bits are supplied in transmission order.

use crate::{Bit, ConfigError};
pub mod catalog;

/// Direct CRC model with the highest polynomial coefficient implicit.
/// The register starts at `init`. Reflect the result before the final XOR
/// when `refout` is set. `refin` selects bit order within input bytes.
///
/// ```
/// use modlib::frame::Algorithm;
/// let parity = Algorithm::new(1,1,0,false,false,0)?;
/// assert_eq!(parity.width(), 1);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Algorithm {
    width: u8,
    poly: u64,
    init: u64,
    refin: bool,
    refout: bool,
    xorout: u64,
}

impl Algorithm {
    /// Validates a width of 1..=64 and parameters fitting that width.
    pub const fn new(
        width: u8,
        poly: u64,
        init: u64,
        refin: bool,
        refout: bool,
        xorout: u64,
    ) -> Result<Self, ConfigError> {
        if width == 0
            || width > 64
            || poly == 0
            || (width < 64 && (poly | init | xorout) >> width != 0)
        {
            return Err(ConfigError("CRC parameters"));
        }
        Ok(Self {
            width,
            poly,
            init,
            refin,
            refout,
            xorout,
        })
    }
    /// Number of check bits.
    pub const fn width(self) -> u8 {
        self.width
    }
    /// True if bytes are read least significant bit first.
    pub const fn reflected_input(self) -> bool {
        self.refin
    }
}

/// Incremental checksum. This detects errors. Use [crate::fec::Crc] for
/// single-bit repair of fixed-length words with plain parity.
///
/// ```
/// use modlib::frame::{Algorithm, Crc};
/// let mut crc = Crc::new(Algorithm::new(1,1,0,false,false,0)?);
/// crc.update_bits(&[1, 0, 1, 1]);
/// assert_eq!(crc.value(), 1);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Crc {
    model: Algorithm,
    reg: u64,
    polynomial: u64,
    table: Box<[u64; 256]>,
}

fn step(reg: u64, polynomial: u64, bit: Bit) -> u64 {
    let feedback = (reg >> 63) as u8 ^ (bit & 1);
    (reg << 1) ^ if feedback != 0 { polynomial } else { 0 }
}

impl Crc {
    /// Creates a fresh computation with a validated model.
    pub fn new(model: Algorithm) -> Self {
        let shift = 64 - model.width;
        let polynomial = model.poly << shift;
        let mut table = Box::new([0; 256]);
        for (byte, entry) in table.iter_mut().enumerate() {
            *entry = (0..8).fold((byte as u64) << 56, |r, _| step(r, polynomial, 0));
        }
        Self {
            table,
            model,
            reg: model.init << shift,
            polynomial,
        }
    }
    /// Appends whole bytes by table lookup. Byte and serial updates can
    /// be mixed, even when the previous update ended on a partial byte.
    pub fn update(&mut self, bytes: &[u8]) {
        self.reg = self.advance(self.reg, bytes);
    }
    fn advance(&self, mut reg: u64, bytes: &[u8]) -> u64 {
        for &b in bytes {
            let byte = if self.model.refin {
                b.reverse_bits()
            } else {
                b
            };
            let index = (reg >> 56) as u8 ^ byte;
            reg = (reg << 8) ^ self.table[usize::from(index)];
        }
        reg
    }
    pub(super) fn width(&self) -> u8 {
        self.model.width
    }
    // Internal callers supply a validated packed slice. Process any
    // partial final byte as serial bits, excluding the padding.
    pub(super) fn packed(&self, bytes: &[u8], bits: usize) -> u64 {
        let full = bits / 8;
        let mut reg = self.advance(self.model.init << (64 - self.model.width), &bytes[..full]);
        for i in 0..bits % 8 {
            reg = step(reg, self.polynomial, bytes[full] >> (7 - i));
        }
        self.finalize(reg)
    }
    /// Starts over, consumes the bytes and returns the final checksum.
    pub fn checksum(&mut self, bytes: &[u8]) -> u64 {
        self.reset();
        self.update(bytes);
        self.value()
    }
    /// Appends serial decisions, including partial octets. No additional
    /// reflection is applied to an already serialized bit stream.
    pub fn update_bits(&mut self, bits: &[Bit]) {
        for &bit in bits {
            self.reg = step(self.reg, self.polynomial, bit);
        }
    }
    /// Returns the finalized checksum without disturbing the current register.
    pub fn value(&self) -> u64 {
        self.finalize(self.reg)
    }
    fn finalize(&self, reg: u64) -> u64 {
        let raw = if self.model.refout {
            reg.reverse_bits()
        } else {
            reg >> (64 - self.model.width)
        };
        raw ^ self.model.xorout
    }
    /// Restores the initial register.
    pub fn reset(&mut self) {
        self.reg = self.model.init << (64 - self.model.width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_cover_all_widths_and_reflections() -> Result<(), ConfigError> {
        for width in 1..=64 {
            for refin in [false, true] {
                for refout in [false, true] {
                    let mask = u64::MAX >> (64 - width);
                    let model =
                        Algorithm::new(width, 0x1edc6f41 & mask, mask, refin, refout, mask / 2)?;
                    let mut a = Crc::new(model);
                    let mut b = a.clone();
                    a.update_bits(&[1, 0, 1]);
                    b.update_bits(&[1, 0, 1]);
                    for byte in 0..=255u8 {
                        a.update(&[byte]);
                        for i in 0..8 {
                            b.update_bits(&[byte >> if refin { i } else { 7 - i }]);
                        }
                        assert_eq!(a.value(), b.value());
                    }
                }
            }
        }
        Ok(())
    }
    #[test]
    fn rejects_invalid_models() {
        for (w, p, i, x) in [
            (0, 1, 0, 0),
            (65, 1, 0, 0),
            (5, 0, 0, 0),
            (3, 8, 0, 0),
            (3, 3, 8, 0),
            (3, 3, 0, 8),
        ] {
            assert!(Algorithm::new(w, p, i, false, false, x).is_err());
        }
    }
    #[test]
    fn serial_register_extremes() -> Result<(), ConfigError> {
        for width in [1, 64] {
            let model = Algorithm::new(width, 1, 1, false, true, 0)?;
            let mut crc = Crc::new(model);
            assert!(!model.reflected_input());
            assert_eq!(crc.value(), 1 << (width - 1));
            crc.update_bits(&[3, 0, 1]);
            crc.reset();
            assert_eq!(crc.value(), 1 << (width - 1));
        }
        Ok(())
    }
}
