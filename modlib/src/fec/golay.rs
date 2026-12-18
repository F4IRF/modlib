use super::{BlockCode, Uncorrectable, block::binary};

fn syndrome(mut x: u32) -> usize {
    for shift in (0..12).rev() {
        if x & (1 << (11 + shift)) != 0 {
            x ^= 0xae3 << shift;
        }
    }
    x as usize
}

/// Systematic cyclic Golay (23,12) with generator 0xAE3, MSB first.
/// The optional final even parity bit detects four errors. Without
/// extension every possible syndrome has a leader of weight at most three.
///
/// ```
/// use modlib::fec::{BlockCode, Golay};
/// let mut code = Golay::new(true);
/// let mut word = code.encode(&[1; 12])?;
/// word[..3].fill(0);
/// assert_eq!(code.decode(&word)?.errors_fixed, 3);
/// # Ok::<(), modlib::fec::Uncorrectable>(())
/// ```
#[derive(Clone, Debug)]
pub struct Golay {
    leaders: Vec<u32>,
    extended: bool,
}

impl Golay {
    /// Precomputes the 2048 syndrome leaders.
    pub fn new(extended: bool) -> Self {
        let mut leaders = vec![0; 2048];
        for i in 0..23 {
            let one = 1 << i;
            leaders[syndrome(one)] = one;
            for j in 0..i {
                let two = one | (1 << j);
                leaders[syndrome(two)] = two;
                for k in 0..j {
                    let three = two | (1 << k);
                    leaders[syndrome(three)] = three;
                }
            }
        }
        Self { leaders, extended }
    }
}

impl BlockCode for Golay {
    fn k(&self) -> usize {
        12
    }
    fn n(&self) -> usize {
        23 + usize::from(self.extended)
    }
    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable> {
        binary(data, 12)?;
        if out.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        let msg = data.iter().fold(0u32, |a, &b| (a << 1) | u32::from(b));
        let code = (msg << 11) | syndrome(msg << 11) as u32;
        for (i, b) in out[..23].iter_mut().enumerate() {
            *b = ((code >> (22 - i)) & 1) as u8;
        }
        if self.extended {
            out[23] = (code.count_ones() & 1) as u8;
        }
        Ok(())
    }
    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        binary(word, self.n())?;
        let bits = word[..23]
            .iter()
            .fold(0u32, |a, &b| (a << 1) | u32::from(b));
        let leader = self.leaders[syndrome(bits)];
        let parity = (bits ^ leader).count_ones() as u8 & 1;
        let count = leader.count_ones() as usize + usize::from(self.extended && word[23] != parity);
        if count > 3 {
            return Err(Uncorrectable::Capacity);
        }
        for (i, b) in word[..23].iter_mut().enumerate() {
            *b ^= ((leader >> (22 - i)) & 1) as u8;
        }
        if self.extended {
            word[23] = parity;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn perfect_syndrome_partition() {
        let code = Golay::new(false);
        for (index, &mask) in code.leaders.iter().enumerate() {
            assert_eq!(syndrome(mask), index);
            assert!(mask.count_ones() <= 3);
        }
        assert!(code.encode_into(&[0; 12], &mut []).is_err());
    }
}
