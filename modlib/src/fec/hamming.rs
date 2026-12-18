use super::{BlockCode, Uncorrectable, block::binary};
use crate::ConfigError;

/// Systematic, optionally shortened Hamming code. Data columns are the
/// non-power-of-two syndrome indices in ascending order. Parity columns
/// follow in order 1, 2, 4, ... then optional overall even parity (SECDED).
///
/// ```
/// use modlib::fec::{BlockCode, Hamming};
/// let c = Hamming::new(16, 11, true)?;
/// assert_eq!(c.k(), 11);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Hamming {
    columns: Vec<usize>,
    k: usize,
    extended: bool,
}

impl Hamming {
    /// n includes the optional parity bit. Supports 2 to 16 local checks.
    pub fn new(n: usize, k: usize, extended: bool) -> Result<Self, ConfigError> {
        let r = n.saturating_sub(k).saturating_sub(usize::from(extended));
        if k == 0 || !(2..=16).contains(&r) || n - usize::from(extended) >= 1 << r {
            return Err(ConfigError("Hamming dimensions"));
        }
        let mut columns: Vec<_> = (3usize..)
            .filter(|x| !x.is_power_of_two())
            .take(k)
            .collect();
        columns.extend((0..r).map(|i| 1 << i));
        Ok(Self {
            columns,
            k,
            extended,
        })
    }

    fn syndrome(&self, word: &[u8]) -> usize {
        self.columns
            .iter()
            .zip(word)
            .filter(|&(_, b)| *b == 1)
            .fold(0, |s, (col, _)| s ^ col)
    }
}

impl BlockCode for Hamming {
    fn n(&self) -> usize {
        self.columns.len() + usize::from(self.extended)
    }
    fn k(&self) -> usize {
        self.k
    }
    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable> {
        binary(data, self.k)?;
        if out.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        out[..self.k].copy_from_slice(data);
        let s = self.syndrome(data);
        for (i, p) in out[self.k..self.columns.len()].iter_mut().enumerate() {
            *p = ((s >> i) & 1) as u8;
        }
        if self.extended {
            out[self.columns.len()] = out[..self.columns.len()].iter().fold(0, |a, b| a ^ b);
        }
        Ok(())
    }

    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        binary(word, self.n())?;
        let s = self.syndrome(word);
        let odd = word.iter().fold(0, |a, b| a ^ b) == 1;
        if s == 0 {
            if self.extended && odd {
                word[self.columns.len()] ^= 1;
                return Ok(1);
            }
            return Ok(0);
        }
        if self.extended && !odd {
            return Err(Uncorrectable::Capacity);
        }
        let pos = self
            .columns
            .iter()
            .position(|&x| x == s)
            .ok_or(Uncorrectable::Capacity)?;
        word[pos] ^= 1;
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortened_and_bad_words() -> Result<(), ConfigError> {
        assert!(Hamming::new(9, 6, false).is_err());
        assert!(Hamming::new(0, usize::MAX, true).is_err());
        let mut h = Hamming::new(13, 9, false)?;
        assert_eq!(h.encode(&[0; 8]), Err(Uncorrectable::Length));
        assert_eq!(h.encode(&[2; 9]), Err(Uncorrectable::Value));
        assert!(h.encode_into(&[0; 9], &mut []).is_err());
        assert_eq!(h.decode(&[]), Err(Uncorrectable::Length));
        let mut word = [0; 13];
        word[8] = 1;
        word[9] = 1;
        word[10] = 1;
        assert_eq!(h.decode(&word), Err(Uncorrectable::Capacity));
        Ok(())
    }
}
