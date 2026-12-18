//! Typed payloads independent of radio hardware and modulation.
//! Optional `serde` support serializes decoded messages.
//!
//! A typical packet receiver separates physical synchronization, frame
//! validation and message interpretation.
//!
//! ```text
//! IQ -> modem -> line decoder -> checked frame -> Message -> summary
//! ```
//!
//! `Message::decode` expects the integrity status from the framing
//! layer, except for complete DF17 messages which carry their own parity.
//! Byte parsers marked as accepting verified data leave that check to the
//! caller. The `io` feature enables the `adsb_iq` and `pluto_rx` examples.
//!
//! ## Wire format references
//!
//! - [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf) and
//!   [APRS 1.0.1](https://www.aprs.org/doc/APRS101.PDF)
//! - [The 1090 MHz Riddle](https://mode-s.org/1090mhz/content/introduction.html)
//! - [AIVDM/AIVDO decoding](https://gpsd.gitlab.io/gpsd/AIVDM.html)
//! - [NRSC-4](https://www.nrscstandards.org/standards-and-guidelines/documents/archive/nrsc-4-1998.pdf)

pub use modlib::proto::{Message, ProtoError};
pub mod adsb;
pub mod ais;
pub mod aprs;
pub mod ax25;
#[cfg(feature = "serde")]
pub mod export;
pub mod rds;

/// Geographic coordinates in decimal degrees.
///
/// ```
/// use modlib_protocols::Location;
/// let location = Location::new(48.5, -1.2)?;
/// assert_eq!(location.longitude, -1.2);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Location {
    /// Degrees north.
    pub latitude: f64,
    /// Degrees east.
    pub longitude: f64,
}

impl Location {
    /// Checks the physical latitude and longitude ranges.
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, ProtoError> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return Err(ProtoError::Field("geographic coordinates"));
        }
        Ok(Self {
            latitude,
            longitude,
        })
    }
}
