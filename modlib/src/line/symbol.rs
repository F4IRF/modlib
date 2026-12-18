use crate::{Bit, Block, ConfigError, Symbol, bits::BitOrder};

/// Split labels from a power-of-two alphabet into fixed-size bit groups.
/// Only the low `log2(alphabet)` bits of each symbol are used.
///
/// ```
/// use modlib::{Block, bits::BitOrder, line::SymbolToBits};
/// let mut y = Vec::new();
/// SymbolToBits::new(8, BitOrder::MsbFirst)?.process(&[3, 4], &mut y);
/// assert_eq!(y, [0, 1, 1, 1, 0, 0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SymbolToBits {
    pub(super) width: u8,
    pub(super) order: BitOrder,
}

impl SymbolToBits {
    /// Selects an alphabet of 2 to 65536 labels.
    pub const fn new(alphabet: u32, order: BitOrder) -> Result<Self, ConfigError> {
        if alphabet < 2 || alphabet > 65536 || !alphabet.is_power_of_two() {
            return Err(ConfigError("binary symbol alphabet"));
        }
        Ok(Self {
            width: alphabet.ilog2() as u8,
            order,
        })
    }

    /// Returns the number of bits in one label.
    pub fn width(&self) -> u8 {
        self.width
    }

    /// Assembles a serial bit stream using the same width and order.
    pub fn joiner(self) -> BitsToSymbol {
        BitsToSymbol {
            format: self,
            used: 0,
            word: 0,
        }
    }

    pub(super) fn shift(&self, position: u8) -> u8 {
        self.order.shift(self.width, position)
    }
}

impl Block for SymbolToBits {
    type In = Symbol;
    type Out = Bit;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Bit>) {
        for &label in input {
            for i in 0..self.width {
                out.push(((label >> self.shift(i)) & 1) as Bit);
            }
        }
    }
    fn reset(&mut self) {}
}

/// Inverse of [SymbolToBits]. Retains partial symbols across calls.
///
/// ```
/// use modlib::{Block, bits::BitOrder, line::SymbolToBits};
/// let mut rx = SymbolToBits::new(4, BitOrder::LsbFirst)?.joiner();
/// let mut y = Vec::new();
/// rx.process(&[0, 1], &mut y);
/// rx.finish()?;
/// assert_eq!(y, [2]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct BitsToSymbol {
    format: SymbolToBits,
    used: u8,
    word: Symbol,
}

impl BitsToSymbol {
    /// Consumes one bit and returns a label when the group is complete.
    pub fn push(&mut self, bit: Bit) -> Option<Symbol> {
        self.word |= Symbol::from(bit & 1) << self.format.shift(self.used);
        self.used += 1;
        if self.used != self.format.width {
            return None;
        }
        let label = self.word;
        self.reset();
        Some(label)
    }

    /// Fails if a label is incomplete. More data may still be appended.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(ConfigError("incomplete symbol"))
        }
    }
}

impl Block for BitsToSymbol {
    type In = Bit;
    type Out = Symbol;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Symbol>) {
        for &b in input {
            out.extend(self.push(b));
        }
    }
    fn reset(&mut self) {
        self.used = 0;
        self.word = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_sizes_and_truncated_streams() -> Result<(), ConfigError> {
        for m in [0, 1, 3, 65537] {
            assert!(SymbolToBits::new(m, BitOrder::MsbFirst).is_err());
        }
        let format = SymbolToBits::new(65536, BitOrder::MsbFirst)?;
        assert_eq!(format.width(), 16);
        let mut rx = format.joiner();
        let mut y = vec![];
        rx.process(&[1; 15], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&[1], &mut y);
        rx.finish()?;
        assert_eq!(y, [65535]);
        Ok(())
    }
}
