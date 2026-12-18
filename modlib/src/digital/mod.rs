//! Digital baseband modems. Symbol labels use the most significant bit first.
//!
//! ```text
//! IQ -> matched filter -> timing -> carrier -> equalizer -> soft bits
//! IQ -> FM discriminator -> matched filter -> level decisions -> symbols
//! IQ -> envelope -> slot integral or amplitude -> symbols
//! ```
//!
//! [LinearDemod] and the OFDM receiver use a [Constellation] normalized
//! to unit average energy. For the two minimum squared distances d0 and
//! d1 to symbols carrying bit zero and one, the max-log approximation
//! is `LLR = (d1 - d0) / noise_variance`.
//!
//! [Cpfsk] spaces adjacent tones by the symbol rate times the modulation
//! index. [Afsk] works on real audio. [Pulse] supports both amplitude
//! and time-based decisions. Enable `fft` for OFDM, MFSK and chirp spread
//! spectrum. See Proakis, *Digital Communications*, for detection in noise.

mod afsk;
mod constellation;
mod cpfsk;
#[cfg(feature = "fft")]
mod css;
mod dsss;
mod equalizer;
mod linear;
#[cfg(feature = "fft")]
mod mfsk;
#[cfg(feature = "fft")]
mod ofdm;
mod pulse;
mod slicer;

pub use afsk::{Afsk, AfskDemod, AfskMod};
pub use constellation::Constellation;
pub use cpfsk::{Cpfsk, CpfskDemod, CpfskMod, MskDemod};
#[cfg(feature = "fft")]
pub use css::{CssDemod, CssMod};
pub use dsss::{DsssDespreader, DsssSpreader};
pub use equalizer::Equalizer;
pub use linear::{Linear, LinearBuilder, LinearDemod, LinearMod};
#[cfg(feature = "fft")]
pub use mfsk::MfskDemod;
#[cfg(feature = "fft")]
pub use ofdm::{Ofdm, OfdmDemod, OfdmMod};
pub use pulse::{Pulse, PulseDemod, PulseMod};
pub use slicer::Slicer;
