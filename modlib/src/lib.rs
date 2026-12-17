//! Streaming radio signal processing primitives.
//!
//! Rates are in samples per second and frequencies in Hz. A positive
//! frequency rotates counterclockwise in the I + jQ plane.
//!
//! ```
//! use modlib::{Complex32, SampleRate};
//! let rate = SampleRate::new(48_000)?;
//! assert_eq!(rate.hz(), 48_000);
//! assert_eq!(Complex32::new(0.0, 1.0).norm_sqr(), 1.0);
//! # Ok::<(), modlib::ConfigError>(())
//! ```

use std::{fmt, num::NonZeroU32};

pub use num_complex::Complex32;

pub mod dsp;

#[cfg(feature = "io")]
pub mod io;

/// A configuration error identifying the invalid parameter.
///
/// ```
/// use modlib::{ConfigError, SampleRate};
/// assert_eq!(SampleRate::new(0), Err(ConfigError("sample rate")));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConfigError(pub &'static str);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

/// A positive integral sampling rate, in Hz.
///
/// ```
/// let rate = modlib::SampleRate::new(2_400_000)?;
/// assert_eq!(rate.hz(), 2_400_000);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SampleRate(NonZeroU32);

impl SampleRate {
    /// Rejects a zero sampling rate.
    pub fn new(hz: u32) -> Result<Self, ConfigError> {
        NonZeroU32::new(hz)
            .map(Self)
            .ok_or(ConfigError("sample rate"))
    }

    /// Returns the number of samples per second.
    pub const fn hz(self) -> u32 {
        self.0.get()
    }
}

/// A stateful processor. Chunk boundaries, including empty chunks, have
/// no effect. Reserve space in the output vector to avoid reallocations.
///
/// ```
/// use modlib::Block;
/// fn run<B: Block>(block: &mut B, input: &[B::In]) -> Vec<B::Out> {
///     block.reset();
///     let mut output = Vec::new();
///     block.process(input, &mut output);
///     output
/// }
/// ```
pub trait Block {
    /// Type of an input sample.
    type In: Copy;
    /// Type of an output sample.
    type Out;

    /// Consumes the entire slice and appends results to `out`.
    fn process(&mut self, input: &[Self::In], out: &mut Vec<Self::Out>);
    /// Restores the initial state, preserving the configuration.
    fn reset(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_rate_bounds() {
        assert_eq!(
            SampleRate::new(0).expect_err("zero").to_string(),
            "invalid sample rate"
        );
        assert_eq!(SampleRate::new(u32::MAX).expect("positive").hz(), u32::MAX);
    }
}
