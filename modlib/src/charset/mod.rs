//! Character codes delimited directly by a serial bit stream.
//!
//! [Ita2] reads five-bit groups with persistent shifts. Remove any
//! start and stop intervals first. [Varicode] uses a run of at least
//! two zeros as a delimiter. Both decoders report partial characters
//! through `finish()` without discarding buffered data.
//!
//! References include ITU-T S.1 (1993), Table 1, and P. Martinez,
//! *PSK31: A New Radio-Teletype Mode* (QEX, July/August 1999), Table 1.

mod ita2;
mod varicode;

pub use ita2::{Ita2, Ita2Encoder, Shift};
pub use varicode::{Varicode, VaricodeEncoder};
