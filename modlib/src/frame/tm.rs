use crate::ConfigError;

/// Six-octet TM primary header, CCSDS 132.0-B-3 section 4.1.2.
/// The data field status is kept intact for mission-specific handling.
///
/// ```
/// use modlib::frame::TmHeader;
/// let header=TmHeader::parse(&[0x01,0x24,0xff,0x02,0x18,0x00])?;
/// assert_eq!((header.spacecraft,header.virtual_channel),(18,2));
/// assert_eq!(header.encode()?[2],0xff);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TmHeader {
    /// Ten-bit spacecraft identifier.
    pub spacecraft: u16,
    /// Three-bit virtual channel identifier.
    pub virtual_channel: u8,
    /// Presence of an operational control field.
    pub ocf: bool,
    /// Master channel sequence counter.
    pub master_count: u8,
    /// Virtual channel sequence counter.
    pub virtual_count: u8,
    /// Flags, segment length identifier and first header pointer.
    pub status: u16,
}

impl TmHeader {
    /// Reads the header from a TM frame, rejecting other version numbers.
    pub fn parse(bytes: &[u8]) -> Result<Self, ConfigError> {
        if bytes.len() < 6 || bytes[0] >> 6 != 0 {
            return Err(ConfigError("TM primary header"));
        }
        let id = u16::from_be_bytes([bytes[0], bytes[1]]);
        Ok(Self {
            spacecraft: id >> 4,
            virtual_channel: (bytes[1] >> 1) & 7,
            ocf: id & 1 != 0,
            master_count: bytes[2],
            virtual_count: bytes[3],
            status: u16::from_be_bytes([bytes[4], bytes[5]]),
        })
    }
    /// Serializes the header with version bits 00, rejecting oversized IDs.
    pub fn encode(self) -> Result<[u8; 6], ConfigError> {
        if self.spacecraft > 1023 || self.virtual_channel > 7 {
            return Err(ConfigError("TM identifier"));
        }
        let id =
            (self.spacecraft << 4) | (u16::from(self.virtual_channel) << 1) | u16::from(self.ocf);
        let [a, b] = id.to_be_bytes();
        let [c, d] = self.status.to_be_bytes();
        Ok([a, b, self.master_count, self.virtual_count, c, d])
    }
    /// Returns the raw 11-bit pointer including reserved values.
    pub fn first_header_pointer(self) -> u16 {
        self.status & 0x7ff
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_roundtrip_and_bounds() -> Result<(), ConfigError> {
        assert!(TmHeader::parse(&[0; 5]).is_err());
        assert!(TmHeader::parse(&[0x40; 6]).is_err());
        let bytes = [0x3f, 0xff, 5, 8, 0x1f, 0xfe];
        let h = TmHeader::parse(&bytes)?;
        assert_eq!(h.encode()?, bytes);
        assert!(h.ocf);
        assert_eq!(h.first_header_pointer(), 0x7fe);
        assert!(
            TmHeader {
                spacecraft: 1024,
                ..h
            }
            .encode()
            .is_err()
        );
        assert!(
            TmHeader {
                virtual_channel: 8,
                ..h
            }
            .encode()
            .is_err()
        );
        Ok(())
    }
}
