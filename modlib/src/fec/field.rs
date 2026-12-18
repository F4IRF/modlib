use crate::ConfigError;

/// Polynomial-basis arithmetic in GF(2^m), 3 ≤ m ≤ 16. Addition and
/// subtraction are XOR. Products use logarithms base α, the residue of x.
/// The polynomial includes its leading bit and must be primitive.
///
/// ```
/// use modlib::fec::Gf2m;
/// let f = Gf2m::new(8, 0x11d)?;
/// assert_eq!(f.mul(0x80, 2), Some(0x1d));
/// assert_eq!(f.div(0x1d, 2), Some(0x80));
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Gf2m {
    log: Vec<u16>,
    exp: Vec<u16>,
}

impl Gf2m {
    /// Enumerates the entire nonzero group, rejecting short cycles.
    pub fn new(m: u8, polynomial: u32) -> Result<Self, ConfigError> {
        if !(3..=16).contains(&m) || polynomial >> m != 1 || polynomial & 1 == 0 {
            return Err(ConfigError("field polynomial"));
        }
        let size = 1usize << m;
        let mut log = vec![u16::MAX; size];
        let mut exp = Vec::with_capacity(size - 1);
        let mut x = 1;
        for i in 0..size - 1 {
            if log[x] != u16::MAX {
                return Err(ConfigError("nonprimitive field polynomial"));
            }
            log[x] = i as u16;
            exp.push(x as u16);
            x <<= 1;
            if x >= size {
                x ^= polynomial as usize;
            }
        }
        Ok(Self { log, exp })
    }

    /// Number of elements including zero.
    pub fn size(&self) -> usize {
        self.log.len()
    }

    /// Power of the primitive element, including negative exponents.
    pub fn alpha(&self, power: i64) -> u16 {
        self.exp[power.rem_euclid(self.exp.len() as i64) as usize]
    }

    /// Discrete logarithm in this small field. Undefined for zero.
    pub fn log(&self, x: u16) -> Option<u16> {
        self.log.get(x as usize).copied().filter(|&v| v != u16::MAX)
    }

    /// Checked product. Rejects elements outside the field.
    pub fn mul(&self, x: u16, y: u16) -> Option<u16> {
        (((x | y) as usize) < self.size()).then(|| self.product(x, y))
    }

    /// Checked quotient. Also rejects a zero denominator.
    pub fn div(&self, x: u16, y: u16) -> Option<u16> {
        let d = self.log(y)?;
        if x == 0 {
            return Some(0);
        }
        Some(self.alpha(i64::from(self.log(x)?) - i64::from(d)))
    }

    pub(super) fn product(&self, x: u16, y: u16) -> u16 {
        if x == 0 || y == 0 {
            return 0;
        }
        let sum = usize::from(self.log[x as usize]) + usize::from(self.log[y as usize]);
        self.exp[if sum >= self.exp.len() {
            sum - self.exp.len()
        } else {
            sum
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_limits() -> Result<(), ConfigError> {
        for (m, p) in [(0, 1), (17, 0x20001), (5, 11), (8, 0x11b), (3, 10)] {
            assert!(Gf2m::new(m, p).is_err());
        }
        let f = Gf2m::new(3, 11)?;
        assert_eq!(f.mul(8, 0), None);
        assert_eq!(f.div(3, 0), None);
        assert_eq!(f.div(8, 1), None);
        assert_eq!(f.div(0, 1), Some(0));
        assert_eq!(f.alpha(-1), f.alpha(6));
        let big = Gf2m::new(16, 0x1100b)?;
        assert_eq!(big.size(), 65536);
        assert_eq!(big.log(big.alpha(65534)), Some(65534));
        Ok(())
    }
}
