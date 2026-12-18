//! Shared polynomial operations for error location in cyclic codes.

use super::{Gf2m, Uncorrectable};

/// Multiply a monic polynomial by (x + root), highest degree first.
/// The final slot is reserved for the new constant term.
pub(super) fn factor(field: &Gf2m, polynomial: &mut [u16], root: u16) {
    for i in (1..polynomial.len()).rev() {
        polynomial[i] ^= field.product(root, polynomial[i - 1]);
    }
}

pub(super) fn evaluate(field: &Gf2m, poly: &[u16], x: u16) -> u16 {
    poly.iter()
        .fold(0, |value, &coef| field.product(value, x) ^ coef)
}

/// Berlekamp–Massey scratch space. Locator coefficients are stored with
/// constant term first. The reciprocal polynomial vanishes at X, where
/// X = α^(step × position from the right).
#[derive(Clone, Debug)]
pub(super) struct Locator {
    current: Vec<u16>,
    previous: Vec<u16>,
    saved: Vec<u16>,
}

impl Locator {
    pub fn new(checks: usize) -> Self {
        Self {
            current: vec![0; checks + 1],
            previous: vec![0; checks + 1],
            saved: vec![0; checks + 1],
        }
    }

    fn solve(&mut self, field: &Gf2m, syndromes: &[u16]) -> Result<usize, Uncorrectable> {
        self.current.fill(0);
        self.previous.fill(0);
        self.current[0] = 1;
        self.previous[0] = 1;
        let (mut length, mut shift, mut last) = (0, 1, 1);
        for (i, &sample) in syndromes.iter().enumerate() {
            let mut delta = sample;
            for j in 1..=length {
                delta ^= field.product(self.current[j], syndromes[i - j]);
            }
            if delta == 0 {
                shift += 1;
                continue;
            }
            let gain = field.div(delta, last).ok_or(Uncorrectable::Capacity)?;
            self.saved.copy_from_slice(&self.current);
            for j in shift..=syndromes.len() {
                self.current[j] ^= field.product(gain, self.previous[j - shift]);
            }
            if 2 * length <= i {
                length = i + 1 - length;
                if 2 * length > syndromes.len() {
                    return Err(Uncorrectable::Capacity);
                }
                std::mem::swap(&mut self.previous, &mut self.saved);
                last = delta;
                shift = 1;
            } else {
                shift += 1;
            }
        }
        Ok(length)
    }

    /// Chien search restricted to transmitted positions. Existing entries
    /// are known erasures and must not also appear as unknown errors.
    pub fn locate(
        &mut self,
        field: &Gf2m,
        syndromes: &[u16],
        n: usize,
        step: usize,
        positions: &mut Vec<usize>,
    ) -> Result<(), Uncorrectable> {
        let degree = self.solve(field, syndromes)?;
        if degree == 0 {
            return Ok(());
        }
        let target = positions.len() + degree;
        for i in 0..n {
            let x = field.alpha((i * step) as i64);
            if evaluate(field, &self.current[..=degree], x) == 0 {
                let pos = n - 1 - i;
                if positions.contains(&pos) {
                    return Err(Uncorrectable::Capacity);
                }
                positions.push(pos);
            }
        }
        if positions.len() != target {
            return Err(Uncorrectable::Capacity);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_locations_and_virtual_fill() {
        let f = Gf2m::new(8, 0x11d).expect("field");
        let mut poly = [1, 0, 0];
        factor(&f, &mut poly[..2], f.alpha(9));
        factor(&f, &mut poly, f.alpha(12));
        assert_eq!(evaluate(&f, &poly, f.alpha(9)), 0);
        let s: Vec<_> = (0..4)
            .map(|i| f.alpha(9 * i + 3) ^ f.alpha(12 * i + 7))
            .collect();
        let mut loc = Locator::new(4);
        let mut positions = vec![];
        loc.locate(&f, &s, 20, 1, &mut positions)
            .expect("two errors");
        assert_eq!(positions, [10, 7]);
        assert!(loc.locate(&f, &s, 20, 1, &mut positions).is_err());
        assert!(loc.locate(&f, &s, 10, 1, &mut vec![]).is_err());
        assert!(loc.locate(&f, &[0, 0, 0, 1], 10, 1, &mut vec![]).is_err());
    }
}
