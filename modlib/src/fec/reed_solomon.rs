use super::{
    BlockCode, Gf2m, Uncorrectable,
    cyclic::{Locator, factor},
};
use crate::ConfigError;

// CCSDS 131.0-B-5, 4.3.9. Rows correspond to the most significant
// bit first. Multiplication by the binary matrix is a row-wise XOR.
const TO_DUAL: [u8; 8] = [0x8d, 0xef, 0xec, 0x86, 0xfa, 0x99, 0xaf, 0x7b];
const TO_POLY: [u8; 8] = [0xc5, 0x42, 0x2e, 0xfd, 0xf0, 0x79, 0xac, 0xcc];

fn translate(bytes: &mut [u8], rows: &[u8; 8]) {
    for byte in bytes {
        let mut result = 0;
        for (i, &row) in rows.iter().enumerate() {
            if (*byte & (0x80 >> i)) != 0 {
                result ^= row;
            }
        }
        *byte = result;
    }
}

/// Systematic byte-oriented Reed–Solomon with implicit leading zero
/// shortening. Symbols are highest polynomial coefficient first. The
/// roots are α^(step × (first_root + i)), i = 0 .. n−k exclusive.
///
/// ```
/// use modlib::fec::{BlockCode, ReedSolomon};
/// let mut rs = ReedSolomon::dvb();
/// let mut word = rs.encode(&[42; 188])?;
/// word[9] ^= 0x7d;
/// assert_eq!(rs.decode(&word)?.errors_fixed, 1);
/// # Ok::<(), modlib::fec::Uncorrectable>(())
/// ```
#[derive(Clone, Debug)]
pub struct ReedSolomon {
    field: Gf2m,
    dual: bool,
    n: usize,
    first: usize,
    step: usize,
    generator: Vec<u16>,
    roots: Vec<u16>,
    locator: Locator,
    positions: Vec<usize>,
    syndromes: Vec<u16>,
    polynomial: Vec<u16>,
}

impl ReedSolomon {
    /// Repairs a word with known missing byte positions. Pass distinct
    /// zero-based offsets into the shortened word. The correction bound
    /// is 2 × unknown errors + erasures ≤ n−k. Only changes are counted.
    pub fn correct_erasures(
        &mut self,
        word: &mut [u8],
        erasures: &[usize],
    ) -> Result<usize, Uncorrectable> {
        if word.len() != self.n {
            return Err(Uncorrectable::Length);
        }
        if !self.dual {
            return self.repair_poly(word, erasures);
        }
        translate(word, &TO_POLY);
        let result = self.repair_poly(word, erasures);
        translate(word, &TO_DUAL);
        result
    }

    /// CCSDS (255,223), with the transmitted dual basis. For a conventional
    /// basis use `new(255, 223, 0x187, 112, 11)`.
    pub fn ccsds() -> Self {
        let mut code = Self::new(255, 223, 0x187, 112, 11).expect("fixed code");
        code.dual = true;
        code
    }

    fn repair_poly(&mut self, word: &mut [u8], erasures: &[usize]) -> Result<usize, Uncorrectable> {
        if erasures.len() > self.syndromes.len() {
            return Err(Uncorrectable::Capacity);
        }
        self.positions.clear();
        for &pos in erasures {
            if pos >= self.n || self.positions.contains(&pos) {
                return Err(Uncorrectable::Value);
            }
            self.positions.push(pos);
        }
        if !self.calculate(word) {
            return Ok(0);
        }
        let mut reduced = [0; 255];
        let mut count = self.syndromes.len();
        reduced[..count].copy_from_slice(&self.syndromes);
        for &pos in erasures {
            // S[j+1] + X*S[j] removes the contribution of the known location X.
            let x = self.location(pos);
            count -= 1;
            for j in 0..count {
                reduced[j] = reduced[j + 1] ^ self.field.product(x, reduced[j]);
            }
        }
        self.locator.locate(
            &self.field,
            &reduced[..count],
            self.n,
            self.step,
            &mut self.positions,
        )?;
        self.repair(word)
    }

    /// n ≤ 255. The primitive polynomial has degree eight. The exponent
    /// step must be coprime to 255 so that all transmitted locations differ.
    pub fn new(
        n: usize,
        k: usize,
        polynomial: u32,
        first_root: u8,
        step: u8,
    ) -> Result<Self, ConfigError> {
        if n > 255 || k == 0 || k >= n || step % 3 == 0 || step % 5 == 0 || step % 17 == 0 {
            return Err(ConfigError("Reed-Solomon dimensions or root step"));
        }
        let field = Gf2m::new(8, polynomial)?;
        let r = n - k;
        let first = usize::from(first_root);
        let step = usize::from(step);
        let roots: Vec<_> = (0..r)
            .map(|i| field.alpha((step * (first + i)) as i64))
            .collect();
        let mut generator = vec![1];
        for &root in &roots {
            generator.push(0);
            factor(&field, &mut generator, root);
        }
        Ok(Self {
            field,
            n,
            first,
            step,
            roots,
            generator,
            dual: false,
            locator: Locator::new(r),
            positions: Vec::with_capacity(r),
            syndromes: vec![0; r],
            polynomial: vec![0; r + 1],
        })
    }

    /// DVB shortened (204,188) derived from (255,239).
    pub fn dvb() -> Self {
        Self::new(204, 188, 0x11d, 0, 1).expect("fixed code")
    }

    fn location(&self, pos: usize) -> u16 {
        self.field.alpha(((self.n - 1 - pos) * self.step) as i64)
    }

    fn calculate(&mut self, word: &[u8]) -> bool {
        for (s, &x) in self.syndromes.iter_mut().zip(&self.roots) {
            *s = word
                .iter()
                .fold(0, |acc, &b| self.field.product(acc, x) ^ u16::from(b));
        }
        self.syndromes.iter().any(|&s| s != 0)
    }

    // S_j = sum_i e_i X_i^(first+j). For each location divide the
    // locator product by (x+X_i). Dotting those coefficients with S
    // cancels every other term, leaving only this location's error.
    fn repair(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        self.polynomial.fill(0);
        self.polynomial[0] = 1;
        let count = self.positions.len();
        for (i, &pos) in self.positions.iter().enumerate() {
            let x = self.location(pos);
            factor(&self.field, &mut self.polynomial[..i + 2], x);
        }
        let mut changed = 0;
        for &pos in &self.positions {
            let x = self.location(pos);
            let mut coefficient = 1;
            let (mut value, mut scale) = (0, 0);
            for j in (0..count).rev() {
                value ^= self.field.product(coefficient, self.syndromes[j]);
                scale = self.field.product(scale, x) ^ coefficient;
                coefficient = self.polynomial[count - j] ^ self.field.product(coefficient, x);
            }
            let weight = self
                .field
                .alpha(((self.n - 1 - pos) * self.step * self.first) as i64);
            let delta = self
                .field
                .div(value, self.field.product(scale, weight))
                .ok_or(Uncorrectable::Capacity)?;
            word[pos] ^= delta as u8;
            changed += usize::from(delta != 0);
        }
        if self.calculate(word) {
            return Err(Uncorrectable::Capacity);
        }
        Ok(changed)
    }
}

impl BlockCode for ReedSolomon {
    fn n(&self) -> usize {
        self.n
    }
    fn k(&self) -> usize {
        self.n - self.roots.len()
    }

    fn encode_into(&self, data: &[u8], out: &mut [u8]) -> Result<(), Uncorrectable> {
        if data.len() != self.k() || out.len() != self.n {
            return Err(Uncorrectable::Length);
        }
        out.fill(0);
        out[..data.len()].copy_from_slice(data);
        if self.dual {
            translate(&mut out[..data.len()], &TO_POLY);
        }
        for i in 0..data.len() {
            let lead = u16::from(out[i]);
            for (b, &g) in out[i..].iter_mut().zip(&self.generator) {
                *b ^= self.field.product(lead, g) as u8;
            }
        }
        out[..data.len()].copy_from_slice(data);
        if self.dual {
            translate(&mut out[data.len()..], &TO_DUAL);
        }
        Ok(())
    }

    fn correct(&mut self, word: &mut [u8]) -> Result<usize, Uncorrectable> {
        self.correct_erasures(word, &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dual_basis_is_bijective() {
        let original: Vec<_> = (0..=255).collect();
        let mut symbols = original.clone();
        translate(&mut symbols, &TO_DUAL);
        assert_eq!(symbols[1], 0x7b);
        assert_eq!(symbols[128], 0x8d);
        translate(&mut symbols, &TO_POLY);
        assert_eq!(symbols, original);
        let code = ReedSolomon::ccsds();
        assert!(code.generator.iter().eq(code.generator.iter().rev()));
    }

    #[test]
    fn generator_and_bounds() {
        let mut rs = ReedSolomon::dvb();
        // DVB generator in polynomial basis, independently expanded by shift and XOR.
        let coefficients = [
            1, 59, 13, 104, 189, 68, 209, 30, 8, 163, 65, 41, 229, 98, 50, 36, 59,
        ];
        assert_eq!(rs.generator, coefficients);
        assert!(rs.encode(&[]).is_err());
        assert!(rs.correct(&mut []).is_err());
        assert!(ReedSolomon::new(256, 210, 0x11d, 0, 1).is_err());
        assert!(ReedSolomon::new(255, 223, 0x187, 112, 3).is_err());
    }
}
