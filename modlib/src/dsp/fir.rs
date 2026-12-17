use crate::{Block, Complex32, ConfigError};
use std::ops::{Add, Mul, Sub};

/// Real or complex sample supporting linear combinations with real taps.
/// The default value must be zero.
///
/// ```
/// use modlib::dsp::Sample;
/// fn half<T: Sample>(x: T) -> T {
///     x * 0.5
/// }
/// assert_eq!(half(0.5_f32), 0.25);
/// ```
pub trait Sample:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
}
impl Sample for f32 {}
impl Sample for Complex32 {}

// Mirrored circular history keeps the newest-first dot product contiguous.
pub(super) struct History<T> {
    data: Vec<T>,
    start: usize,
}

impl<T: Copy + Default> History<T> {
    pub(super) fn new(len: usize) -> Self {
        Self {
            data: vec![T::default(); len * 2],
            start: 0,
        }
    }

    pub(super) fn push(&mut self, x: T) {
        let len = self.data.len() / 2;
        self.start = if self.start == 0 {
            len - 1
        } else {
            self.start - 1
        };
        self.data[self.start] = x;
        self.data[self.start + len] = x;
    }

    pub(super) fn samples(&self) -> &[T] {
        &self.data[self.start..self.start + self.data.len() / 2]
    }

    pub(super) fn reset(&mut self) {
        self.data.fill(T::default());
        self.start = 0;
    }
}

pub(super) fn fir_dot<T: Sample>(taps: &[f32], samples: &[T]) -> T {
    taps.iter()
        .zip(samples)
        .fold(T::default(), |acc, (&h, &x)| acc + x * h)
}

/// Causal FIR with zero initial history. The first coefficient multiplies
/// the current sample. Feed zeros explicitly to drain the tail.
///
/// ```
/// use modlib::{Block, dsp::Fir};
/// let mut fir = Fir::new(&[0.5, 0.5])?;
/// let mut out = Vec::new();
/// fir.process(&[2.0, 4.0, 0.0], &mut out);
/// assert_eq!(out, [1.0, 3.0, 2.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Fir<T> {
    taps: Vec<f32>,
    history: History<T>,
}

impl<T: Sample> Fir<T> {
    /// Copies a nonempty slice of finite real coefficients.
    pub fn new(taps: &[f32]) -> Result<Self, ConfigError> {
        if taps.is_empty() || !taps.iter().all(|h| h.is_finite()) {
            return Err(ConfigError("FIR coefficients"));
        }
        Ok(Self {
            taps: taps.to_vec(),
            history: History::new(taps.len()),
        })
    }

    fn output(&self) -> T {
        fir_dot(&self.taps, self.history.samples())
    }

    /// Updates the delay line and returns one filtered sample.
    pub fn filter(&mut self, x: T) -> T {
        self.history.push(x);
        self.output()
    }
}

impl<T: Sample> Block for Fir<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        out.extend(input.iter().map(|&x| self.filter(x)));
    }
    fn reset(&mut self) {
        self.history.reset();
    }
}

/// FIR decimator retaining indices 0, M, 2M, … . All M phases share one
/// interleaved delay line. Evaluating the dot product only at those indices
/// costs one multiply per tap per output and preserves FIR summation order.
///
/// ```
/// use modlib::{Block, dsp::FirDecimator};
/// let mut d = FirDecimator::new(2, &[0.5, 0.5])?;
/// let mut out = Vec::new();
/// d.process(&[2.0, 4.0, 6.0], &mut out);
/// assert_eq!(out, [1.0, 5.0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct FirDecimator<T> {
    fir: Fir<T>,
    factor: usize,
    phase: usize,
}

impl<T: Sample> FirDecimator<T> {
    /// Select a positive factor and taps rejecting frequencies above 0.5/M.
    pub fn new(factor: usize, taps: &[f32]) -> Result<Self, ConfigError> {
        if factor == 0 {
            return Err(ConfigError("decimation factor"));
        }
        Ok(Self {
            fir: Fir::new(taps)?,
            factor,
            phase: 0,
        })
    }
}

impl<T: Sample> Block for FirDecimator<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        for &x in input {
            self.fir.history.push(x);
            if self.phase == 0 {
                out.push(self.fir.output());
            }
            self.phase += 1;
            if self.phase == self.factor {
                self.phase = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.fir.reset();
        self.phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asymmetric_impulse_wraps_and_drains() -> Result<(), ConfigError> {
        assert!(FirDecimator::<f32>::new(0, &[1.0]).is_err());
        assert!(Fir::<f32>::new(&[]).is_err());
        assert!(Fir::<Complex32>::new(&[f32::NAN]).is_err());
        let mut fir = Fir::new(&[1.0, 2.0, -0.5])?;
        let mut out = Vec::new();
        fir.process(&[1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0], &mut out);
        assert_eq!(out, [1.0, 2.0, -0.5, 0.0, 2.0, 4.0, -1.0]);
        Ok(())
    }
}
