use crate::{Bit, Block, ConfigError};

/// Right-shifting linear feedback register. Bit zero leaves first.
/// Masks name state positions, excluding the implicit leading coefficient.
/// Zero seeds are permitted and produce an all-zero stream.
///
/// ```
/// use modlib::fec::Lfsr;
/// let mut pn = Lfsr::fibonacci(3, 0b011, 1)?;
/// assert_eq!(pn.next_bit(), 1);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Lfsr {
    initial: u64,
    state: u64,
    mask: u64,
    top: u64,
    galois: bool,
}

impl Lfsr {
    fn new(width: u8, mask: u64, seed: u64, galois: bool) -> Result<Self, ConfigError> {
        if !(1..=64).contains(&width) || mask == 0 || (width < 64 && (seed | mask) >> width != 0) {
            return Err(ConfigError("register width, mask or seed"));
        }
        Ok(Self {
            initial: seed,
            state: seed,
            mask,
            top: 1 << (width - 1),
            galois,
        })
    }

    /// The new high bit is the parity of the masked state.
    pub fn fibonacci(width: u8, taps: u64, seed: u64) -> Result<Self, ConfigError> {
        Self::new(width, taps, seed, false)
    }

    /// XORs the mask into the shifted state when the outgoing bit is one.
    pub fn galois(width: u8, mask: u64, seed: u64) -> Result<Self, ConfigError> {
        Self::new(width, mask, seed, true)
    }

    /// Current register contents.
    pub fn state(&self) -> u64 {
        self.state
    }

    /// Advances one clock and returns the outgoing bit.
    pub fn next_bit(&mut self) -> Bit {
        let bit = self.state & 1;
        let feedback = if self.galois {
            bit * self.mask
        } else {
            u64::from((self.state & self.mask).count_ones() & 1) * self.top
        };
        self.state = (self.state >> 1) ^ feedback;
        bit as Bit
    }
}

impl Block for Lfsr {
    type In = ();
    type Out = Bit;
    fn process(&mut self, input: &[()], out: &mut Vec<Bit>) {
        out.extend(input.iter().map(|_| self.next_bit()));
    }
    fn reset(&mut self) {
        self.state = self.initial;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn periods_and_boundaries() -> Result<(), ConfigError> {
        for mut reg in [Lfsr::fibonacci(8, 0xa9, 255)?, Lfsr::galois(8, 0xb8, 255)?] {
            for _ in 1..255 {
                reg.next_bit();
                assert_ne!(reg.state(), 255);
            }
            reg.next_bit();
            assert_eq!(reg.state(), 255);
        }
        assert!(Lfsr::fibonacci(0, 1, 1).is_err());
        assert!(Lfsr::galois(65, 1, 1).is_err());
        assert!(Lfsr::galois(5, 32, 1).is_err());
        assert!(Lfsr::fibonacci(1, 0, 0).is_err());
        let mut reg = Lfsr::fibonacci(64, 1, 1)?;
        reg.next_bit();
        assert_eq!(reg.state(), 1 << 63);
        Ok(())
    }
}
