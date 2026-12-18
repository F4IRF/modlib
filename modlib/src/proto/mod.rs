//! Shared helpers for interpreting frame payloads. Application-specific
//! message types live in the separate `modlib-protocols` crate.

use crate::frame::Frame;
use std::fmt;

pub mod bcd;
pub mod checksum;
pub mod fields;
pub mod sixbit;

/// A malformed or unsupported message. Field names refer to the protocol
/// definition, never to untrusted input.
///
/// ```
/// use modlib::proto::ProtoError;
/// assert_eq!(ProtoError::Length.to_string(), "invalid message length");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProtoError {
    /// Inconsistent, incomplete or excessive size.
    Length,
    /// Failed integrity check.
    Integrity,
    /// Required integrity information is missing.
    Unchecked,
    /// Invalid or out-of-range field.
    Field(&'static str),
    /// Unsupported message type or encoding.
    Unsupported(&'static str),
}
impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length => f.write_str("invalid message length"),
            Self::Integrity => f.write_str("failed integrity check"),
            Self::Unchecked => f.write_str("missing integrity check"),
            Self::Field(name) => write!(f, "invalid field {name}"),
            Self::Unsupported(name) => write!(f, "unsupported {name}"),
        }
    }
}
impl std::error::Error for ProtoError {}

/// Verifies exact storage size and the result of a required lower-layer
/// check. For protocols carrying their own checksum, verify that instead.
///
/// ```
/// use modlib::{
///     frame::{Frame, FrameMeta},
///     proto::checked,
/// };
/// let view = Frame::from_slice(&[42], 8, Some(true), FrameMeta::default())?;
/// assert_eq!(checked(&view)?, [42]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn checked<B: AsRef<[u8]>>(frame: &Frame<B>) -> Result<&[u8], ProtoError> {
    let bytes = frame.bytes.as_ref();
    if frame.bit_len.div_ceil(8) != bytes.len() {
        return Err(ProtoError::Length);
    }
    match frame.check() {
        Some(true) => Ok(bytes),
        Some(false) => Err(ProtoError::Integrity),
        None => Err(ProtoError::Unchecked),
    }
}

/// A typed interpretation of an owned frame. Decoders must validate the
/// framing and applicable checksums before interpreting fields.
///
/// ```
/// use modlib::{
///     frame::Frame,
///     proto::{Message, ProtoError},
/// };
/// fn describe<M: Message>(frame: &Frame) -> Result<String, ProtoError> {
///     Ok(M::decode(frame)?.summary())
/// }
/// ```
pub trait Message: Sized {
    /// Parses one frame or reports an invalid or unsupported message.
    fn decode(frame: &Frame) -> Result<Self, ProtoError>;
    /// Returns a concise description suitable for a receiver display.
    fn summary(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_messages() {
        for e in [
            ProtoError::Length,
            ProtoError::Integrity,
            ProtoError::Unchecked,
            ProtoError::Field("address"),
            ProtoError::Unsupported("version"),
        ] {
            assert!(!e.to_string().is_empty());
        }
    }
}
