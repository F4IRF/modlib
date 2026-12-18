use crate::{Complex32, ConfigError, SoftBit, Symbol};
use std::f64::consts::TAU;

/// Unit-mean-energy constellation indexed by bit label. Nearest-neighbor
/// decisions minimize squared Euclidean distance. For each bit, max-log
/// LLR = (minimum distance² to a one − minimum distance² to a zero) / N₀.
///
/// ```
/// use modlib::digital::Constellation;
/// let map = Constellation::psk(4, std::f64::consts::FRAC_PI_4)?;
/// let mut bits = Vec::new();
/// map.llr(map.point(2).expect("QPSK"), 0.1, &mut bits)?;
/// assert!(bits[0] < 0.0 && bits[1] > 0.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Constellation {
    points: Vec<Complex32>,
}

fn valid_size(n: usize) -> bool {
    (2..=1024).contains(&n) && n.is_power_of_two()
}
fn gray(i: usize) -> usize {
    crate::line::gray::encode(i as u32) as usize
}

impl Constellation {
    /// Configurable APSK rings (count, radius, phase in radians).
    /// Labels run counterclockwise in ring order. For a standard-specific
    /// labeling, pass its ordered point table to [Self::new].
    pub fn apsk(rings: &[(usize, f32, f32)]) -> Result<Self, ConfigError> {
        let mut points = Vec::new();
        for &(count, radius, phase) in rings {
            if count == 0
                || count > 1024 - points.len()
                || !radius.is_finite()
                || radius <= 0.0
                || !phase.is_finite()
            {
                return Err(ConfigError("APSK ring"));
            }
            points.extend((0..count).map(|k| {
                Complex32::from_polar(
                    radius,
                    phase + std::f32::consts::TAU * k as f32 / count as f32,
                )
            }));
        }
        Self::new(&points)
    }

    /// Square QAM with independent Gray codes along I (high bits) and Q (low bits).
    pub fn qam(order: usize) -> Result<Self, ConfigError> {
        if !valid_size(order) || order.ilog2() % 2 != 0 {
            return Err(ConfigError("square QAM order"));
        }
        let side = order.isqrt();
        let mut points = vec![Complex32::default(); order];
        for i in 0..side {
            for q in 0..side {
                let level = |n: usize| (2 * n + 1) as f32 - side as f32;
                points[gray(i) * side + gray(q)] = Complex32::new(level(i), level(q));
            }
        }
        Self::new(&points)
    }

    /// Copies 2 to 1024 distinct, finite points in label order and normalizes
    /// their mean energy. The size must be a power of two.
    pub fn new(points: &[Complex32]) -> Result<Self, ConfigError> {
        if !valid_size(points.len()) || points.iter().any(|z| !z.is_finite()) {
            return Err(ConfigError("constellation"));
        }
        let energy: f64 = points
            .iter()
            .map(|z| f64::from(z.re).powi(2) + f64::from(z.im).powi(2))
            .sum();
        if energy == 0.0 {
            return Err(ConfigError("constellation energy"));
        }
        let gain = (points.len() as f64 / energy).sqrt();
        let points: Vec<_> = points
            .iter()
            .map(|p| {
                Complex32::new(
                    (f64::from(p.re) * gain) as f32,
                    (f64::from(p.im) * gain) as f32,
                )
            })
            .collect();
        if points
            .iter()
            .enumerate()
            .any(|(i, p)| points[..i].contains(p))
        {
            return Err(ConfigError("duplicate constellation point"));
        }
        Ok(Self { points })
    }

    /// Gray-labeled PSK, counterclockwise from the given phase in radians.
    pub fn psk(order: usize, phase: f64) -> Result<Self, ConfigError> {
        if !valid_size(order) || !phase.is_finite() {
            return Err(ConfigError("PSK geometry"));
        }
        let mut points = vec![Complex32::default(); order];
        for i in 0..order {
            let (s, c) = (phase.rem_euclid(TAU) + TAU * i as f64 / order as f64).sin_cos();
            points[gray(i)] = Complex32::new(c as f32, s as f32);
        }
        Self::new(&points)
    }

    /// Bits per symbol.
    pub fn bits(&self) -> usize {
        self.points.len().ilog2() as usize
    }

    /// Returns the point for a valid label.
    pub fn point(&self, label: Symbol) -> Option<Complex32> {
        self.points.get(usize::from(label)).copied()
    }

    /// Decides a finite symbol, breaking ties in favor of the smaller label.
    pub fn decide(&self, z: Complex32) -> Option<Symbol> {
        if !z.is_finite() {
            return None;
        }
        let mut best = (0, f64::INFINITY);
        for (i, &p) in self.points.iter().enumerate() {
            let d = distance(z, p);
            if d < best.1 {
                best = (i as Symbol, d);
            }
        }
        Some(best.0)
    }

    /// Appends signed soft bits, MSB first. Noise is total complex variance
    /// per symbol (N₀). Invalid samples emit zero reliability for every bit.
    pub fn llr(&self, z: Complex32, noise: f32, out: &mut Vec<SoftBit>) -> Result<(), ConfigError> {
        if noise <= 0.0 || !noise.is_finite() {
            return Err(ConfigError("noise variance"));
        }
        self.demap(z, noise, out);
        Ok(())
    }

    pub(super) fn demap(&self, z: Complex32, noise: f32, out: &mut Vec<SoftBit>) {
        let mut minima = [[f64::INFINITY; 2]; 10];
        let bits = &mut minima[..self.bits()];
        if !z.is_finite() {
            out.extend(std::iter::repeat_n(0.0, bits.len()));
            return;
        }
        for (i, &p) in self.points.iter().enumerate() {
            let d = distance(z, p);
            for (shift, m) in bits.iter_mut().enumerate() {
                let bin = &mut m[(i >> shift) & 1];
                *bin = bin.min(d);
            }
        }
        let max = f64::from(f32::MAX);
        out.extend(
            bits.iter()
                .rev()
                .map(|m| ((m[1] - m[0]) / f64::from(noise)).clamp(-max, max) as f32),
        );
    }
}

fn distance(z: Complex32, p: Complex32) -> f64 {
    (f64::from(z.re) - f64::from(p.re)).powi(2) + (f64::from(z.im) - f64::from(p.im)).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_bpsk_llrs_and_erasures() -> Result<(), ConfigError> {
        let c = Constellation::psk(2, 0.0)?;
        let mut out = vec![9.0];
        c.llr(Complex32::new(-0.25, 0.0), 0.5, &mut out)?;
        c.llr(Complex32::new(f32::NAN, 0.0), 0.5, &mut out)?;
        assert!(c.llr(Complex32::default(), 0.0, &mut out).is_err());
        assert_eq!(out, [9.0, -2.0, 0.0]);
        assert_eq!(c.point(2), None);
        assert!(c.decide(Complex32::new(f32::NAN, 0.0)).is_none());
        Ok(())
    }
    #[test]
    fn malformed_sets() {
        assert!(Constellation::apsk(&[(usize::MAX, 1.0, 0.0)]).is_err());
        assert!(Constellation::qam(32).is_err());
        assert!(Constellation::new(&[]).is_err());
        for v in [0.0, 1.0, f32::INFINITY] {
            assert!(Constellation::new(&[Complex32::new(v, 0.0); 2]).is_err());
        }
        assert!(Constellation::psk(3, 0.0).is_err());
    }
}
