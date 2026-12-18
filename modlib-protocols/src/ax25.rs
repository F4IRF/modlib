//! AX.25 address and unnumbered information fields (AX.25 v2.2, section 3).
use crate::ProtoError;
use std::fmt;
mod ui;
pub use ui::Ax25Frame;

/// One shifted callsign and SSID. The high bit denotes command/response
/// for endpoints, or a repeated address in a digipeater path.
///
/// ```
/// use modlib_protocols::ax25::Address;
/// let call = Address::new("N0CALL", 7, false)?;
/// assert_eq!(call.to_string(), "N0CALL-7");
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Address {
    call: String,
    ssid: u8,
    /// Command/response or has-been-repeated bit.
    pub flag: bool,
}

impl Address {
    /// Checks the one to six uppercase alphanumerics and four-bit SSID.
    pub fn new(call: &str, ssid: u8, flag: bool) -> Result<Self, ProtoError> {
        if !(1..=6).contains(&call.len())
            || !call
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            || ssid > 15
        {
            return Err(ProtoError::Field("AX.25 address"));
        }
        Ok(Self {
            call: call.to_owned(),
            ssid,
            flag,
        })
    }
    /// Unpadded station identifier.
    pub fn callsign(&self) -> &str {
        &self.call
    }
    /// Secondary station identifier.
    pub fn ssid(&self) -> u8 {
        self.ssid
    }
    /// Encodes the address with the specified extension bit.
    pub fn encode(&self, last: bool) -> [u8; 7] {
        let mut bytes = [b' ' << 1; 7];
        for (b, c) in bytes.iter_mut().zip(self.call.bytes()) {
            *b = c << 1;
        }
        bytes[6] = 0x60 | (self.ssid << 1) | (u8::from(self.flag) << 7) | u8::from(last);
        bytes
    }
    /// Decodes a seven-byte standard address and its extension bit.
    pub fn parse(raw: &[u8]) -> Result<(Self, bool), ProtoError> {
        let mut bytes: [u8; 7] = raw.try_into().map_err(|_| ProtoError::Length)?;
        let flags = bytes[6];
        if flags & 0x60 != 0x60 {
            return Err(ProtoError::Unsupported("AX.25 reserved bits"));
        }
        for b in &mut bytes[..6] {
            if *b & 1 != 0 {
                return Err(ProtoError::Field("AX.25 shifted character"));
            }
            *b >>= 1;
        }
        let call = std::str::from_utf8(&bytes[..6])
            .map_err(|_| ProtoError::Field("callsign"))?
            .trim_end_matches(' ');
        Ok((
            Self::new(call, (flags >> 1) & 15, flags & 128 != 0)?,
            flags & 1 != 0,
        ))
    }
}
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.call)?;
        if self.ssid != 0 {
            write!(f, "-{}", self.ssid)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_addresses() {
        for name in ["", "ABCDEFG", "N 1", "café", "lower"] {
            assert!(Address::new(name, 0, false).is_err());
        }
        assert!(Address::new("A", 16, false).is_err());
        assert!(Address::parse(&[]).is_err());
        assert!(Address::parse(&[0; 7]).is_err());
        assert!(Address::parse(&[255; 7]).is_err());
    }
}
