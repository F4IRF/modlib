//! AIS broadcasts after HDLC decoding, in message octet order.
//! Positions use decimal degrees. Unavailable readings remain absent.
use crate::{Message, ProtoError};
use modlib::{
    frame::Frame,
    proto::{checked, fields::Field},
};
mod nmea;
mod position;
mod voyage;
pub use position::Position;
pub use voyage::Voyage;

/// Public vessel report.
///
/// ```
/// use modlib_protocols::ais::{Position, Report};
/// let report = Report::Position(Position::new(1)?);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Report {
    /// Class A or class B navigation report.
    Position(Position),
    /// Type 5 static and voyage information.
    Voyage(Voyage),
}

/// AIS application payload, excluding HDLC framing and FCS.
///
/// ```
/// use modlib_protocols::ais::{AisMessage, Position, Report};
/// let msg = AisMessage {
///     repeat: 0,
///     mmsi: 123456789,
///     report: Report::Position(Position::new(18)?),
/// };
/// assert_eq!(AisMessage::parse(&msg.encode()?)?, msg);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AisMessage {
    /// Two-bit repeat indicator.
    pub repeat: u8,
    /// Nine-digit maritime mobile service identity.
    pub mmsi: u32,
    /// Typed message content.
    pub report: Report,
}

const MMSI: Field = Field::new("MMSI", 8, 30);
fn identity(value: u32) -> Result<u32, ProtoError> {
    if (1..=999999999).contains(&value) {
        Ok(value)
    } else {
        Err(ProtoError::Field("MMSI"))
    }
}

impl AisMessage {
    /// Parses bytes from a previously verified transport, including NMEA.
    pub fn parse(b: &[u8]) -> Result<Self, ProtoError> {
        let kind = b.first().ok_or(ProtoError::Length)? >> 2;
        let report = match kind {
            1..=3 | 18 => Report::Position(Position::parse(kind, b)?),
            5 => Report::Voyage(Voyage::parse(b)?),
            _ => return Err(ProtoError::Unsupported("AIS type")),
        };
        Ok(Self {
            repeat: b[0] & 3,
            mmsi: identity(MMSI.read(b)? as u32)?,
            report,
        })
    }
    /// Serializes the message for HDLC or NMEA encapsulation.
    pub fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        if self.repeat > 3 {
            return Err(ProtoError::Field("repeat"));
        }
        let mut b = match &self.report {
            Report::Position(p) => p.encode()?,
            Report::Voyage(v) => v.encode()?,
        };
        b[0] |= self.repeat;
        MMSI.write(&mut b, u64::from(identity(self.mmsi)?))?;
        Ok(b)
    }
}
impl Message for AisMessage {
    fn decode(f: &Frame) -> Result<Self, ProtoError> {
        if f.bit_len % 8 != 0 {
            return Err(ProtoError::Length);
        }
        Self::parse(checked(f)?)
    }
    fn summary(&self) -> String {
        let text = match &self.report {
            Report::Voyage(v) => format!("{}  {}  {}", v.callsign, v.name, v.destination),
            Report::Position(p) => p.location().map_or_else(
                || "position unavailable".into(),
                |l| format!("{:.5}, {:.5}", l.latitude, l.longitude),
            ),
        };
        format!("MMSI {:09}  {text}", self.mmsi)
    }
}
