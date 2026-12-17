//! Signal processing primitives for real and complex baseband streams.

mod nco;
pub use nco::Nco;
mod mixer;
pub use mixer::Mixer;
pub mod firdes;

mod fir;
pub use fir::{Fir, FirDecimator, Sample};

mod resample;
pub use resample::Resampler;

#[cfg(feature = "fft")]
mod fft;
#[cfg(feature = "fft")]
pub use fft::Fft;

#[cfg(feature = "fft")]
mod spectrum;
#[cfg(feature = "fft")]
pub use spectrum::Spectrum;

mod power;
pub use power::PowerMeter;

mod snr;
pub use snr::SnrEstimator;

mod correlator;
pub use correlator::{Correlator, Detection};

mod dc;
pub use dc::DcBlocker;

mod agc;
pub use agc::Agc;

mod squelch;
pub use squelch::Squelch;

mod blanker;
pub use blanker::NoiseBlanker;

mod afc;
pub use afc::Afc;

mod iq_correction;
pub use iq_correction::IqCorrection;

mod biquad;
pub use biquad::Biquad;

mod cic;
pub use cic::Cic;

mod hilbert;
pub use hilbert::Hilbert;

mod goertzel;
pub use goertzel::Goertzel;

#[cfg(feature = "fft")]
mod channelizer;
#[cfg(feature = "fft")]
pub use channelizer::Channelizer;
