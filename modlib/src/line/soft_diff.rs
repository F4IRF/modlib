use super::{
    Differential, SymbolToBits,
    soft::{Word, costs},
};
use crate::{Block, ConfigError, SoftBit, Symbol, bits::BitOrder};

impl Differential {
    /// Decodes independent phase-index LLRs for power-of-two alphabets.
    /// Input and output have the selected bit order. The initial phase is known.
    pub fn soft(self, order: BitOrder) -> Result<SoftDifferential, ConfigError> {
        let format = SymbolToBits::new(self.order, order)?;
        Ok(SoftDifferential::new(format, self.initial))
    }
}

/// Max-log subtraction of successive phase indices, modulo 2^k.
/// The two possible borrow states suffice to compute all bit reliabilities
/// in linear time in k. The final borrow is discarded.
///
/// ```
/// use modlib::{Block, bits::BitOrder, line::Differential};
/// let mut rx = Differential::new(4, 1)?.soft(BitOrder::MsbFirst)?;
/// let mut y = Vec::new();
/// rx.process(&[-4.0, 3.0], &mut y); // 2 - 1 = 1
/// assert_eq!(y, [3.0, -3.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SoftDifferential {
    current: Word,
    previous: [f64; 16],
    initial: Symbol,
}

impl SoftDifferential {
    fn new(format: SymbolToBits, initial: Symbol) -> Self {
        let previous = std::array::from_fn(|i| {
            if initial >> i & 1 == 0 {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            }
        });
        Self {
            current: Word::new(format),
            previous,
            initial,
        }
    }

    /// Rejects a partial phase index without discarding it.
    pub fn finish(&self) -> Result<(), ConfigError> {
        self.current.finish()
    }

    fn subtract(&self) -> [f64; 16] {
        let mut result = [0.0; 16];
        let mut borrow = [0.0, f64::INFINITY];
        for (i, llr) in result
            .iter_mut()
            .take(self.current.format.width as usize)
            .enumerate()
        {
            let mut next = [f64::INFINITY; 2];
            let mut best = [f64::INFINITY; 2];
            for (b, path) in borrow.into_iter().enumerate() {
                for (x, a) in costs(self.current.bits[i]).into_iter().enumerate() {
                    for (y, c) in costs(self.previous[i]).into_iter().enumerate() {
                        let penalty = path + a + c;
                        let bit = x ^ y ^ b;
                        let carry = usize::from(x < y + b);
                        best[bit] = best[bit].min(penalty);
                        next[carry] = next[carry].min(penalty);
                    }
                }
            }
            // Higher input bits can always take their most likely values.
            *llr = best[1] - best[0];
            borrow = next;
        }
        result
    }
}

impl Block for SoftDifferential {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &sample in input {
            if self.current.push(sample) {
                self.current.emit(&self.subtract(), out);
                self.previous = self.current.bits;
            }
        }
    }
    fn reset(&mut self) {
        *self = Self::new(self.current.format, self.initial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_against_all_phase_pairs() -> Result<(), ConfigError> {
        let order = BitOrder::LsbFirst;
        assert!(Differential::new(3, 0)?.soft(order).is_err());
        let mut rx = Differential::new(8, 3)?.soft(order)?;
        let mut y = vec![];
        let a = [3.0, -5.0, 1.5];
        let b = [-2.0, 0.75, 4.0];
        rx.process(&a[..2], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&a[2..], &mut y);
        rx.process(&b, &mut y);
        rx.finish()?;
        let score = |index: usize, bits: [f32; 3]| -> f32 {
            (0..3)
                .filter(|i| index >> i & 1 == 1)
                .map(|i| -bits[i])
                .sum()
        };
        for i in 0..3 {
            let mut best = [f32::NEG_INFINITY; 2];
            for x in 0..8 {
                for p in 0..8 {
                    let bit = ((x + 8 - p) >> i) & 1;
                    best[bit] = best[bit].max(score(x, b) + score(p, a));
                }
            }
            assert_eq!(y[3 + i], best[0] - best[1]);
        }
        Ok(())
    }
}
