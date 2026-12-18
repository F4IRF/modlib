//! Conversions between octets and serial hard decisions.
//! Bit order is local to each octet. Slice boundaries have no significance.

use crate::{Bit, Block, ConfigError};

mod fields;
pub use fields::{BitReader, BitWriter};

/// Transmission order within a word.
///
/// ```
/// use modlib::bits::{BitOrder, Pack};
/// let tx = Pack::new(BitOrder::LsbFirst);
/// assert_eq!(tx.pending(), 0);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitOrder {
    /// Send the highest bit first.
    MsbFirst,
    /// Send the lowest bit first.
    LsbFirst,
}

impl BitOrder {
    pub(crate) fn shift(self, width: u8, position: u8) -> u8 {
        match self {
            Self::MsbFirst => width - 1 - position,
            Self::LsbFirst => position,
        }
    }
}

/// Accumulate eight serial bits per byte. A partial byte remains buffered.
///
/// ```
/// use modlib::{Block, bits::{BitOrder, Pack}};
/// let mut p = Pack::new(BitOrder::MsbFirst);
/// let mut bytes = vec![];
/// p.process(&[1, 0, 0], &mut bytes);
/// assert!(p.finish().is_err());
/// p.process(&[0, 1, 0, 1, 0], &mut bytes);
/// assert_eq!(bytes, [0x8a]);
/// ```
#[derive(Clone, Debug)]
pub struct Pack {
    order: BitOrder,
    invert: bool,
    word: u8,
    used: u8,
}

impl Pack {
    /// Starts at an octet boundary with normal polarity.
    pub fn new(order: BitOrder) -> Self {
        Self {
            order,
            invert: false,
            word: 0,
            used: 0,
        }
    }

    /// Complements incoming bits before packing.
    pub fn inverted(mut self) -> Self {
        self.invert = true;
        self
    }

    /// Number of buffered decisions.
    pub fn pending(&self) -> u8 {
        self.used
    }

    /// Reports an incomplete last byte without consuming the pending bits.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(ConfigError("incomplete octet"))
        }
    }
}

impl Block for Pack {
    type In = Bit;
    type Out = u8;

    fn process(&mut self, input: &[Bit], out: &mut Vec<u8>) {
        for &b in input {
            let bit = (b & 1) ^ u8::from(self.invert);
            self.word |= bit << self.order.shift(8, self.used);
            self.used += 1;
            if self.used == 8 {
                out.push(self.word);
                self.reset();
            }
        }
    }

    fn reset(&mut self) {
        self.used = 0;
        self.word = 0;
    }
}

/// Serialize octets into individual hard decisions.
///
/// ```
/// use modlib::{Block, bits::{BitOrder, Unpack}};
/// let mut bits = vec![];
/// Unpack::new(BitOrder::LsbFirst).process(&[3], &mut bits);
/// assert_eq!(bits, [1, 1, 0, 0, 0, 0, 0, 0]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Unpack {
    order: BitOrder,
    invert: bool,
}

impl Unpack {
    /// Selects the bit order within each byte.
    pub fn new(order: BitOrder) -> Self {
        Self {
            order,
            invert: false,
        }
    }

    /// Complements each emitted decision.
    pub fn inverted(mut self) -> Self {
        self.invert = true;
        self
    }
}

impl Block for Unpack {
    type In = u8;
    type Out = Bit;

    fn process(&mut self, input: &[u8], out: &mut Vec<Bit>) {
        for &word in input {
            let byte = if self.invert { !word } else { word };
            for i in 0..8 {
                out.push((byte >> self.order.shift(8, i)) & 1);
            }
        }
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_octet_survives_finish_and_empty_calls() {
        let mut p = Pack::new(BitOrder::LsbFirst).inverted();
        let mut bytes = vec![0x42];
        p.process(&[0, 1, 2], &mut bytes);
        assert!(p.finish().is_err());
        p.process(&[], &mut bytes);
        assert_eq!(p.pending(), 3);
        p.process(&[1; 5], &mut bytes);
        assert_eq!(bytes, [0x42, 5]);
        assert!(p.finish().is_ok());
    }
}
