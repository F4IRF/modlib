use crate::{Block, Complex32, ConfigError};
use std::ops::{Add, Mul, Sub};

/// Real or complex sample supporting linear combinations with real taps.
/// The default value must be zero.
///
/// ```
/// use modlib::dsp::Sample;
/// fn half<T: Sample>(x: T) -> T { x * 0.5 }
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
/// use modlib::{Block,dsp::Fir};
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asymmetric_impulse_wraps_and_drains() -> Result<(), ConfigError> {
        assert!(Fir::<f32>::new(&[]).is_err());
        assert!(Fir::<Complex32>::new(&[f32::NAN]).is_err());
        let mut fir = Fir::new(&[1.0, 2.0, -0.5])?;
        let mut out = Vec::new();
        fir.process(&[1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0], &mut out);
        assert_eq!(out, [1.0, 2.0, -0.5, 0.0, 2.0, 4.0, -1.0]);
        Ok(())
    }
}
