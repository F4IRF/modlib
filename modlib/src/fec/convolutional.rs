use crate::{Bit, Block, ConfigError};

/// Standard puncturing schedules for a rate-1/2 mother code.
/// Bit zero retains X, bit one retains Y. ETSI EN 300 744, Table 2.
///
/// ```
/// use modlib::fec::Puncture;
/// assert_eq!(Puncture::R34.masks(), [3, 2, 1]);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Puncture {
    /// One input per two transmitted bits.
    R12,
    /// Two inputs per three transmitted bits.
    R23,
    /// Three inputs per four transmitted bits.
    R34,
    /// Five inputs per six transmitted bits.
    R56,
    /// Seven inputs per eight transmitted bits.
    R78,
}

impl Puncture {
    /// Sequence of transmitted generator masks, one per input bit.
    pub fn masks(self) -> &'static [u8] {
        match self {
            Self::R12 => &[3],
            Self::R23 => &[3, 2],
            Self::R34 => &[3, 2, 1],
            Self::R56 => &[3, 2, 1, 2, 1],
            Self::R78 => &[3, 2, 2, 2, 1, 2, 1],
        }
    }
}

/// A feed-forward binary trellis shared by encoder and receiver.
/// The most significant of K generator bits multiplies the newest input.
/// Generator zero is transmitted first.
///
/// ```
/// use modlib::fec::{ConvCode, Puncture};
/// let code = ConvCode::dvb(Puncture::R34);
/// assert_eq!(code.states(), 64);
/// ```
#[derive(Clone, Debug)]
pub struct ConvCode {
    pub(super) k: u8,
    pub(super) labels: Vec<u8>,
    pub(super) masks: Vec<u8>,
    pub(super) all: u8,
}

impl ConvCode {
    /// K from 2 to 12, with one to eight nonzero K-bit generator masks.
    pub fn new(k: u8, generators: &[u16]) -> Result<Self, ConfigError> {
        if !(2..=12).contains(&k)
            || !(1..=8).contains(&generators.len())
            || generators.iter().any(|&g| g == 0 || g >= 1 << k)
        {
            return Err(ConfigError("convolutional generators"));
        }
        let all = ((1u16 << generators.len()) - 1) as u8;
        let mut labels = vec![0; 1 << k];
        for (reg, label) in labels.iter_mut().enumerate() {
            let chronological = (reg as u16).reverse_bits() >> (16 - k);
            for (i, &g) in generators.iter().enumerate() {
                *label |= (((chronological & g).count_ones() & 1) as u8) << i;
            }
        }
        Ok(Self {
            k,
            labels,
            masks: vec![all],
            all,
        })
    }

    /// Alternating puncture masks, one per trellis step. Each step must
    /// retain at least one observation to identify the stream boundary.
    pub fn punctured(mut self, masks: &[u8]) -> Result<Self, ConfigError> {
        if masks.is_empty() || masks.iter().any(|&m| m == 0 || m & !self.all != 0) {
            return Err(ConfigError("puncturing pattern"));
        }
        self.masks = masks.to_vec();
        Ok(self)
    }

    /// DVB K=7, generators 171 and 133 octal.
    pub fn dvb(rate: Puncture) -> Self {
        Self::new(7, &[0o171, 0o133])
            .and_then(|code| code.punctured(rate.masks()))
            .expect("fixed code")
    }

    /// CCSDS unpunctured K=7, rate 1/2. Only output G2 is inverted.
    pub fn ccsds() -> Self {
        let mut code = Self::dvb(Puncture::R12);
        for label in &mut code.labels {
            *label ^= 2;
        }
        code
    }

    /// K=5, rate 1/2, generators 23 and 35 octal.
    pub fn k5() -> Self {
        Self::new(5, &[0o23, 0o35]).expect("fixed code")
    }
    /// K=9, rate 1/2, generators 753 and 561 octal.
    pub fn k9() -> Self {
        Self::new(9, &[0o753, 0o561]).expect("fixed code")
    }

    /// Number of trellis states.
    pub fn states(&self) -> usize {
        self.labels.len() / 2
    }
    /// Number of zero bits required to return to the all-zero state.
    pub fn tail_len(&self) -> usize {
        usize::from(self.k - 1)
    }
    /// Starts a transmitter in the all-zero state at puncture phase zero.
    pub fn encoder(&self) -> ConvEncoder {
        ConvEncoder {
            code: self.clone(),
            state: 0,
            phase: 0,
        }
    }

    /// Encodes one circular block, deriving its initial memory from the
    /// cyclic suffix. No tail bits are appended.
    pub fn tail_biting(&self, data: &[Bit]) -> Vec<Bit> {
        let mut out = Vec::new();
        if data.is_empty() {
            return out;
        }
        let mut tx = self.encoder();
        for delay in (1..=self.tail_len()).rev() {
            let i = data.len() - 1 - (delay - 1) % data.len();
            tx.state = ((tx.state << 1) | usize::from(data[i] & 1)) & (self.states() - 1);
        }
        tx.process(data, &mut out);
        out
    }
}

/// Stateful convolutional transmitter. Puncturing phase carries across calls.
///
/// ```
/// use modlib::{Block, fec::ConvCode};
/// let mut tx = ConvCode::ccsds().encoder();
/// let mut wire = vec![];
/// tx.process(&[1], &mut wire);
/// tx.terminate(&mut wire);
/// assert_eq!(wire.len(), 14);
/// ```
#[derive(Clone, Debug)]
pub struct ConvEncoder {
    code: ConvCode,
    state: usize,
    phase: usize,
}

impl ConvEncoder {
    /// Appends K−1 encoded zeros and resets the puncture phase for the next block.
    pub fn terminate(&mut self, out: &mut Vec<Bit>) {
        self.process(&[0; 11][..self.code.tail_len()], out);
        self.reset();
    }
}

impl Block for ConvEncoder {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &b in input {
            let reg = (self.state << 1) | usize::from(b & 1);
            let label = self.code.labels[reg];
            self.state = reg & (self.code.states() - 1);
            let mut mask = self.code.masks[self.phase];
            while mask != 0 {
                out.push((label >> mask.trailing_zeros()) & 1);
                mask &= mask - 1;
            }
            self.phase = (self.phase + 1) % self.code.masks.len();
        }
    }
    fn reset(&mut self) {
        self.state = 0;
        self.phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generator_validation() {
        assert!(ConvCode::new(1, &[]).is_err());
        assert!(ConvCode::new(7, &[0, 1]).is_err());
        assert!(ConvCode::new(7, &[128]).is_err());
        for pattern in [&[][..], &[0], &[4]] {
            assert!(ConvCode::k5().punctured(pattern).is_err());
        }
        assert!(ConvCode::k5().tail_biting(&[]).is_empty());
    }
}
