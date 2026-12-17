use crate::{Block, Complex32, ConfigError};
use rustfft::FftPlanner;
use std::sync::Arc;

/// Unnormalized forward FFT in natural order (DC, positive, then negative
/// frequencies). As a [Block], buffers incomplete frames between calls and
/// appends each complete transform as N consecutive complex bins.
///
/// ```
/// use modlib::{Block, Complex32, dsp::Fft};
/// let mut bins = Vec::new();
/// Fft::new(8)?.process(&[Complex32::new(1.0, 0.0); 8], &mut bins);
/// assert_eq!(bins[0].re, 8.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Fft {
    plan: Arc<dyn rustfft::Fft<f32>>,
    scratch: Vec<Complex32>,
    frame: Vec<Complex32>,
}

impl Fft {
    /// Plans a transform of length 2 to 2²⁰ and preallocates working storage.
    pub fn new(size: usize) -> Result<Self, ConfigError> {
        if !(2..=1 << 20).contains(&size) {
            return Err(ConfigError("FFT length"));
        }
        let plan = FftPlanner::new().plan_fft_forward(size);
        Ok(Self {
            scratch: vec![Complex32::default(); plan.get_inplace_scratch_len()],
            plan,
            frame: Vec::with_capacity(size),
        })
    }

    /// Transforms exactly one full frame in place, independently of any
    /// buffered stream. Returns an error before modifying a wrong-sized input.
    pub fn transform(&mut self, frame: &mut [Complex32]) -> Result<(), ConfigError> {
        if frame.len() != self.plan.len() {
            return Err(ConfigError("FFT frame length"));
        }
        self.transform_frame(frame);
        Ok(())
    }

    // Only used internally with exactly one frame of the planned length.
    pub(super) fn transform_frame(&mut self, frame: &mut [Complex32]) {
        self.plan.process_with_scratch(frame, &mut self.scratch);
    }
}

impl Block for Fft {
    type In = Complex32;
    type Out = Complex32;

    fn process(&mut self, mut input: &[Complex32], out: &mut Vec<Complex32>) {
        while !input.is_empty() {
            let n = input.len().min(self.plan.len() - self.frame.len());
            self.frame.extend_from_slice(&input[..n]);
            input = &input[n..];
            if self.frame.len() == self.plan.len() {
                self.plan
                    .process_with_scratch(&mut self.frame, &mut self.scratch);
                out.extend_from_slice(&self.frame);
                self.frame.clear();
            }
        }
    }

    fn reset(&mut self) {
        self.frame.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn length_guards_and_impulse() -> Result<(), ConfigError> {
        assert!(Fft::new(0).is_err());
        assert!(Fft::new(usize::MAX).is_err());
        let mut fft = Fft::new(7)?;
        let mut x = [Complex32::default(); 7];
        x[0].re = 1.0;
        assert!(fft.transform(&mut x[..5]).is_err());
        fft.transform(&mut x)?;
        assert!(
            x.iter()
                .all(|z| (z.re - 1.0).abs() < 1e-6 && z.im.abs() < 1e-6)
        );
        Ok(())
    }
}
