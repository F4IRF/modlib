//! Signal processing primitives for real and complex baseband streams.
//!
//! A typical receiver removes the DC bias with [DcBlocker], selects a
//! carrier with [Mixer], limits the bandwidth with [FirDecimator], adapts
//! the sample rate with [Resampler] and stabilizes the level with [Agc].
//! [Afc] estimates an offset to apply with [Mixer::tune]. [OffsetChannel]
//! combines DC rejection, mixing and rate conversion for off-center IQ.
//!
//! Constructors validate parameters before processing. Keep a block alive
//! between calls to [crate::Block::process] to preserve its delay lines and
//! sample clock. Reuse output vectors with `clear()` to retain capacity.
//!
//! The optional `fft` feature enables frame transforms, Welch spectra and
//! polyphase channelization.

mod afc;
mod agc;
mod biquad;
mod blanker;
#[cfg(feature = "fft")]
mod channelizer;
mod cic;
mod correlator;
mod dc;
#[cfg(feature = "fft")]
mod fft;
mod fir;
pub mod firdes;
mod goertzel;
mod hilbert;
mod iq_correction;
mod mixer;
mod nco;
mod offset;
mod power;
mod resample;
mod snr;
#[cfg(feature = "fft")]
mod spectrum;
mod squelch;

pub use afc::Afc;
pub use agc::Agc;
pub use biquad::Biquad;
pub use blanker::NoiseBlanker;
#[cfg(feature = "fft")]
pub use channelizer::Channelizer;
pub use cic::Cic;
pub use correlator::{Correlator, Detection};
pub use dc::DcBlocker;
#[cfg(feature = "fft")]
pub use fft::Fft;
pub use fir::{Fir, FirDecimator, Sample};
pub use goertzel::Goertzel;
pub use hilbert::Hilbert;
pub use iq_correction::IqCorrection;
pub use mixer::Mixer;
pub use nco::Nco;
pub use offset::OffsetChannel;
pub use power::PowerMeter;
pub use resample::Resampler;
pub use snr::SnrEstimator;
#[cfg(feature = "fft")]
pub use spectrum::Spectrum;
pub use squelch::Squelch;
