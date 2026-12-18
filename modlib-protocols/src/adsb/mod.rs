//! ADS-B 1090ES downlink format 17 with direct parity. Other Mode S
//! formats can have parity overlays and are deliberately rejected.

mod position;
mod receiver;
use crate::{Message, ProtoError};
use modlib::{
    frame::{Crc, Frame, crc::catalog::CRC24_MODE_S},
    proto::{checked, fields::Field, sixbit::Alphabet},
};
pub use position::{AirbornePosition, Altitude};
pub use receiver::{AdsbReceiver, Burst};

/// Interpreted 56-bit extended squitter payload.
///
/// ```
/// use modlib_protocols::adsb::Payload;
/// let id = Payload::Identification {
///     type_code: 4,
///     category: 0,
///     callsign: "TEST123".into(),
/// };
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Payload {
    /// Aircraft identification, type codes 1 to 4.
    Identification {
        /// Emitter category set.
        type_code: u8,
        /// Emitter category within the set.
        category: u8,
        /// Uppercase aircraft identification.
        callsign: String,
    },
    /// Encoded airborne position and altitude.
    Airborne(AirbornePosition),
    /// Preserved message field for unrecognized type codes.
    Other([u8; 7]),
}

impl Payload {
    fn parse(me: [u8; 7]) -> Result<Self, ProtoError> {
        match me[0] >> 3 {
            type_code @ 1..=4 => {
                let mut codes = [0; 8];
                for (i, c) in codes.iter_mut().enumerate() {
                    *c = Field::new("callsign", 8 + i * 6, 6).read(&me)? as u8;
                }
                Ok(Self::Identification {
                    type_code,
                    category: me[0] & 7,
                    callsign: Alphabet::Adsb.decode(&codes)?,
                })
            }
            9..=18 | 20..=22 => Ok(Self::Airborne(AirbornePosition::parse(me)?)),
            _ => Ok(Self::Other(me)),
        }
    }

    fn encode(&self) -> Result<[u8; 7], ProtoError> {
        match self {
            Self::Identification {
                type_code,
                category,
                callsign,
            } => {
                if !(1..=4).contains(type_code) || *category > 7 {
                    return Err(ProtoError::Field("aircraft category"));
                }
                let mut me = [0; 7];
                me[0] = type_code << 3 | category;
                let mut codes = [0; 8];
                Alphabet::Adsb.encode(callsign, &mut codes)?;
                for (i, &c) in codes.iter().enumerate() {
                    Field::new("callsign", 8 + i * 6, 6).write(&mut me, u64::from(c))?;
                }
                Ok(me)
            }
            Self::Airborne(p) => p.encode(),
            Self::Other(bytes) => {
                Self::parse(*bytes)?;
                Ok(*bytes)
            }
        }
    }
}

/// Public DF17 message. The ICAO address is a 24-bit integer.
///
/// ```
/// use modlib_protocols::adsb::{AdsbMessage, Payload};
/// let msg = AdsbMessage {
///     icao: 0xabcdef,
///     capability: 5,
///     payload: Payload::Identification {
///         type_code: 4,
///         category: 0,
///         callsign: "TEST".into(),
///     },
/// };
/// assert_eq!(AdsbMessage::parse(&msg.encode()?)?, msg);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AdsbMessage {
    /// Unique aircraft address, without the format byte.
    pub icao: u32,
    /// Three-bit capability field.
    pub capability: u8,
    /// Message type and fields.
    pub payload: Payload,
}

impl AdsbMessage {
    fn body(data: &[u8]) -> Result<Self, ProtoError> {
        if data.len() != 11 {
            return Err(ProtoError::Length);
        }
        if data[0] >> 3 != 17 {
            return Err(ProtoError::Unsupported("Mode S downlink format"));
        }
        let me = data[4..].try_into().map_err(|_| ProtoError::Length)?;
        Ok(Self {
            icao: u32::from_be_bytes([0, data[1], data[2], data[3]]),
            capability: data[0] & 7,
            payload: Payload::parse(me)?,
        })
    }
    /// Verifies the complete 112-bit message, including CRC-24.
    pub fn parse(bytes: &[u8]) -> Result<Self, ProtoError> {
        if bytes.len() != 14 {
            return Err(ProtoError::Length);
        }
        if Crc::new(CRC24_MODE_S).checksum(bytes) != 0 {
            return Err(ProtoError::Integrity);
        }
        Self::body(&bytes[..11])
    }
    /// Builds the 14-byte message, including its three parity octets.
    pub fn encode(&self) -> Result<[u8; 14], ProtoError> {
        if self.icao > 0xffffff || self.capability > 7 {
            return Err(ProtoError::Field("DF17 address or capability"));
        }
        let mut bytes = [0; 14];
        bytes[0] = 0x88 | self.capability;
        bytes[1..4].copy_from_slice(&self.icao.to_be_bytes()[1..]);
        bytes[4..11].copy_from_slice(&self.payload.encode()?);
        let parity = Crc::new(CRC24_MODE_S).checksum(&bytes[..11]);
        bytes[11..].copy_from_slice(&parity.to_be_bytes()[5..]);
        Ok(bytes)
    }
}

impl Message for AdsbMessage {
    /// Accepts a full message or a checked 88-bit payload without its CRC.
    fn decode(frame: &Frame) -> Result<Self, ProtoError> {
        if frame.check() == Some(false) {
            return Err(ProtoError::Integrity);
        }
        match frame.bit_len {
            112 => Self::parse(&frame.bytes),
            88 => Self::body(checked(frame)?),
            _ => Err(ProtoError::Length),
        }
    }
    fn summary(&self) -> String {
        match &self.payload {
            Payload::Identification { callsign, .. } => format!("{:06X}  {callsign}", self.icao),
            Payload::Airborne(p) => format!(
                "{:06X}  {:?}  CPR {}",
                self.icao,
                p.altitude(),
                if p.odd { "odd" } else { "even" }
            ),
            Payload::Other(me) => format!("{:06X}  TC {}", self.icao, me[0] >> 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_formats() {
        assert!(AdsbMessage::body(&[0; 11]).is_err());
        assert!(AdsbMessage::body(&[0; 7]).is_err());
        assert!(AdsbMessage::parse(&[0; 15]).is_err());
        let mut a = AdsbMessage {
            icao: 1 << 24,
            capability: 0,
            payload: Payload::Other([0; 7]),
        };
        assert!(a.encode().is_err());
        a.icao = 0;
        a.payload = Payload::Identification {
            type_code: 5,
            category: 0,
            callsign: String::new(),
        };
        assert!(a.encode().is_err());
    }
}
