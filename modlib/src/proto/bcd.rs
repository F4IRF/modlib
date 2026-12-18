//! Packed decimal. The high nibble comes first and a final 0xF nibble
//! pads odd digit counts. Text preserves significant leading zeroes.
//!
//! ```
//! use modlib::proto::bcd;
//! assert_eq!(bcd::encode("00123")?, [0, 0x12, 0x3f]);
//! assert_eq!(bcd::decode(&[0x09, 0x30])?, "0930");
//! # Ok::<(), modlib::proto::ProtoError>(())
//! ```
use super::ProtoError;

/// Packs ASCII decimal digits.
pub fn encode(digits: &str) -> Result<Vec<u8>, ProtoError> {
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtoError::Field("BCD digit"));
    }
    Ok(digits
        .as_bytes()
        .chunks(2)
        .map(|p| ((p[0] - b'0') << 4) | p.get(1).map_or(15, |&d| d - b'0'))
        .collect())
}

/// Rejects nondecimal digits and misplaced padding.
pub fn decode(bytes: &[u8]) -> Result<String, ProtoError> {
    let mut digits = String::new();
    for (i, &byte) in bytes.iter().enumerate() {
        let (hi, lo) = (byte >> 4, byte & 15);
        if hi > 9 || (lo > 9 && !(lo == 15 && i + 1 == bytes.len())) {
            return Err(ProtoError::Field("BCD digit"));
        }
        digits.push(char::from(b'0' + hi));
        if lo != 15 {
            digits.push(char::from(b'0' + lo));
        }
    }
    Ok(digits)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_nondecimal_and_embedded_padding() {
        for raw in [&[0x1f, 0x12][..], &[0x0a], &[0xf1]] {
            assert!(decode(raw).is_err());
        }
        assert!(encode("１２").is_err());
    }
}
