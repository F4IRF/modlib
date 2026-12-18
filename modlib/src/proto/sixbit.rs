//! Six-bit text fields. AIS text symbols and NMEA payload armoring use
//! different alphabets. Here each value represents one text symbol.

use super::ProtoError;

/// AIS text alphabet (including `@` padding) or ADS-B identification
/// (uppercase Latin letters, digits and spaces).
///
/// ```
/// use modlib::proto::sixbit::Alphabet;
/// let mut codes = [0; 8];
/// Alphabet::Adsb.encode("ABC12", &mut codes)?;
/// assert_eq!(Alphabet::Adsb.decode(&codes)?, "ABC12");
/// # Ok::<(), modlib::proto::ProtoError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Alphabet {
    /// AIS six-bit text with trailing `@` padding.
    Ais,
    /// ADS-B aircraft identification with trailing space padding.
    Adsb,
}

impl Alphabet {
    fn valid(self, x: u8) -> bool {
        match self {
            Self::Ais => (32..=95).contains(&x),
            Self::Adsb => x == b' ' || x.is_ascii_uppercase() || x.is_ascii_digit(),
        }
    }
    /// Writes a fixed number of six-bit codes, filling unused positions.
    /// Invalid input leaves the destination unchanged.
    pub fn encode(self, text: &str, codes: &mut [u8]) -> Result<(), ProtoError> {
        if text.len() > codes.len() {
            return Err(ProtoError::Length);
        }
        if !text.bytes().all(|b| self.valid(b)) {
            return Err(ProtoError::Field("six-bit text"));
        }
        codes.fill(if self == Self::Ais { 0 } else { 32 });
        for (dst, b) in codes.iter_mut().zip(text.bytes()) {
            *dst = b & 63;
        }
        Ok(())
    }
    /// Converts one six-bit symbol, preserving padding characters.
    pub fn symbol(self, code: u8) -> Result<char, ProtoError> {
        let b = if code < 32 { code + 64 } else { code };
        if code >= 64 || !self.valid(b) {
            return Err(ProtoError::Field("six-bit code"));
        }
        Ok(char::from(b))
    }
    /// Decodes a field, removing trailing padding only.
    pub fn decode(self, codes: &[u8]) -> Result<String, ProtoError> {
        let mut text = String::with_capacity(codes.len());
        for &c in codes {
            text.push(self.symbol(c)?);
        }
        let pad = if self == Self::Ais { '@' } else { ' ' };
        text.truncate(text.trim_end_matches(pad).len());
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_codes_and_non_ascii() {
        let mut codes = [0xff; 4];
        assert!(Alphabet::Ais.encode("É", &mut codes).is_err());
        assert!(Alphabet::Adsb.encode("TOOLONG", &mut codes).is_err());
        assert_eq!(codes, [255; 4]);
        for code in [0, 27, 47, 63, 64, 255] {
            assert!(Alphabet::Adsb.symbol(code).is_err());
        }
        assert!(Alphabet::Ais.symbol(64).is_err());
    }
}
