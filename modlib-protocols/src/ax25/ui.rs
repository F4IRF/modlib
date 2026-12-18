use super::Address;
use crate::{Message, ProtoError};
use modlib::{frame::Frame, proto::checked};

/// AX.25 UI frame with a single-byte PID and an APRS-compatible path
/// of up to eight digipeaters. HDLC supplies the flags and FCS.
///
/// ```
/// use modlib_protocols::ax25::{Address, Ax25Frame};
/// let tx = Ax25Frame::ui(
///     Address::new("APRS", 0, true)?,
///     Address::new("N0CALL", 1, false)?,
///     b">OK",
/// )?;
/// assert_eq!(&tx.encode()?[14..], &[3, 0xf0, b'>', b'O', b'K']);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Ax25Frame {
    /// Receiving station or application identifier.
    pub destination: Address,
    /// Originating station.
    pub source: Address,
    /// Ordered relay addresses.
    pub path: Vec<Address>,
    /// Poll/final bit of the UI control byte.
    pub poll_final: bool,
    /// Protocol identifier.
    pub pid: u8,
    /// Information field, without the FCS.
    pub info: Vec<u8>,
}
impl Ax25Frame {
    /// Creates a UI frame with no layer-three protocol (PID 0xF0).
    pub fn ui(destination: Address, source: Address, info: &[u8]) -> Result<Self, ProtoError> {
        if info.len() > 256 {
            return Err(ProtoError::Length);
        }
        Ok(Self {
            destination,
            source,
            path: vec![],
            poll_final: false,
            pid: 0xf0,
            info: info.to_vec(),
        })
    }
    /// Encodes octets suitable for [modlib::frame::Hdlc::encode].
    pub fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        if self.path.len() > 8 || self.info.len() > 256 {
            return Err(ProtoError::Length);
        }
        if self.pid == 0xff {
            return Err(ProtoError::Unsupported("extended PID"));
        }
        let mut bytes = Vec::with_capacity(16 + self.path.len() * 7 + self.info.len());
        bytes.extend(self.destination.encode(false));
        bytes.extend(self.source.encode(self.path.is_empty()));
        for (i, a) in self.path.iter().enumerate() {
            bytes.extend(a.encode(i + 1 == self.path.len()));
        }
        bytes.extend([if self.poll_final { 0x13 } else { 3 }, self.pid]);
        bytes.extend(&self.info);
        Ok(bytes)
    }
    /// Accepts owned or borrowed HDLC frames with a successful FCS.
    pub fn from_frame<B: AsRef<[u8]>>(frame: &Frame<B>) -> Result<Self, ProtoError> {
        let bytes = checked(frame)?;
        if frame.bit_len % 8 != 0 || !(16..=328).contains(&bytes.len()) {
            return Err(ProtoError::Length);
        }
        let (destination, end) = Address::parse(&bytes[..7])?;
        if end {
            return Err(ProtoError::Field("premature address end"));
        }
        let (source, mut last) = Address::parse(&bytes[7..14])?;
        let mut rest = &bytes[14..];
        let mut path = vec![];
        while !last {
            if path.len() == 8 || rest.len() < 7 {
                return Err(ProtoError::Length);
            }
            let (addr, end) = Address::parse(&rest[..7])?;
            path.push(addr);
            rest = &rest[7..];
            last = end;
        }
        let [control, pid, info @ ..] = rest else {
            return Err(ProtoError::Length);
        };
        if control & !0x10 != 3 {
            return Err(ProtoError::Unsupported("AX.25 control"));
        }
        if *pid == 0xff {
            return Err(ProtoError::Unsupported("extended PID"));
        }
        let mut result = Self::ui(destination, source, info)?;
        result.path = path;
        result.pid = *pid;
        result.poll_final = control & 0x10 != 0;
        Ok(result)
    }
}
impl Message for Ax25Frame {
    fn decode(frame: &Frame) -> Result<Self, ProtoError> {
        Self::from_frame(frame)
    }
    fn summary(&self) -> String {
        format!(
            "{} > {}  UI  PID {:02X}  {} bytes",
            self.source,
            self.destination,
            self.pid,
            self.info.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_extensions() -> Result<(), ProtoError> {
        let a = Address::new("TEST", 0, false)?;
        assert!(Ax25Frame::ui(a.clone(), a.clone(), &[0; 257]).is_err());
        let mut tx = Ax25Frame::ui(a.clone(), a.clone(), &[])?;
        tx.pid = 255;
        assert!(tx.encode().is_err());
        tx.path = vec![a; 9];
        assert!(tx.encode().is_err());
        Ok(())
    }
}
