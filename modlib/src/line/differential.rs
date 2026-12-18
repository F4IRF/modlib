use super::Nrzi;
use crate::{Bit, Block, ConfigError, Symbol};

/// Recover phase increments modulo M from successive **phase indices**.
/// Convert Gray labels to phase indices first. For π/4-DQPSK with eight
/// phase positions the allowed increments are 1, 3, 5 and 7.
/// Input indices are reduced modulo the alphabet size.
///
/// ```
/// use modlib::{Block, line::Differential};
/// let mut y = Vec::new();
/// Differential::new(8, 7)?.process(&[0, 7, 2], &mut y);
/// assert_eq!(y, [1, 7, 3]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Differential {
    pub(super) order: u32,
    pub(super) initial: Symbol,
    previous: Symbol,
}

impl Differential {
    /// Selects an alphabet of 2 to 65536 positions and the index before
    /// the first received symbol.
    pub fn new(order: u32, initial: Symbol) -> Result<Self, ConfigError> {
        if !(2..=65536).contains(&order) || u32::from(initial) >= order {
            return Err(ConfigError("differential alphabet or initial index"));
        }
        Ok(Self {
            order,
            initial,
            previous: initial,
        })
    }

    /// Binary specialization on byte-sized bits, equivalent to NRZ-M.
    pub fn binary(initial: Bit) -> Nrzi {
        Nrzi::mark(initial)
    }

    /// Returns the matching transmitter at its configured starting phase.
    pub fn encoder(mut self) -> DifferentialEncoder {
        self.reset();
        DifferentialEncoder(self)
    }
}

impl Block for Differential {
    type In = Symbol;
    type Out = Symbol;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Symbol>) {
        for &sample in input {
            let current = u32::from(sample) % self.order;
            out.push(((current + self.order - u32::from(self.previous)) % self.order) as Symbol);
            self.previous = current as Symbol;
        }
    }
    fn reset(&mut self) {
        self.previous = self.initial;
    }
}

/// Accumulate phase increments modulo the configured alphabet size.
///
/// ```
/// use modlib::{Block, line::Differential};
/// let mut y = Vec::new();
/// Differential::new(4, 3)?.encoder().process(&[1, 1, 3], &mut y);
/// assert_eq!(y, [0, 1, 0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct DifferentialEncoder(Differential);

impl Block for DifferentialEncoder {
    type In = Symbol;
    type Out = Symbol;
    fn process(&mut self, input: &[Symbol], out: &mut Vec<Symbol>) {
        for &delta in input {
            self.0.previous =
                ((u32::from(self.0.previous) + u32::from(delta)) % self.0.order) as Symbol;
            out.push(self.0.previous);
        }
    }
    fn reset(&mut self) {
        self.0.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alphabet_limits() -> Result<(), ConfigError> {
        assert!(Differential::new(1, 0).is_err());
        assert!(Differential::new(65537, 1).is_err());
        assert!(Differential::new(8, 8).is_err());
        let mut y = vec![];
        Differential::new(65536, 65535)?.process(&[0, 65535], &mut y);
        assert_eq!(y, [1, 65535]);
        Ok(())
    }
}
