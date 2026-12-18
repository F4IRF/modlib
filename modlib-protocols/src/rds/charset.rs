//! Printable subset of the default RDS G0 repertoire. The high byte
//! ranges below are indexed by the low nibble, starting at column zero.
//! See NRSC-G300-C section 9 and the EBU Latin table in PIRA P232 section 15.1.
use crate::ProtoError;

fn symbol(code: u8) -> Option<char> {
    let row = match code {
        0x24 => return Some('¤'),
        0xab => return Some('$'),
        0x5c | 0x5e | 0x60 | 0x7e => return None,
        0x20..=0x7e => return Some(char::from(code)),
        0x80..=0x8b => "áàéèíìóòúùÑÇ",
        0x90..=0x9b => "âäêëîïôöûüñç",
        0xc0..=0xc9 => "ÁÀÉÈÍÌÓÒÚÙ",
        0xd0..=0xd9 => "ÂÄÊËÎÏÔÖÛÜ",
        0xe0..=0xe3 => "ÃÅÆŒ",
        0xf0..=0xf3 => "ãåæœ",
        _ => return None,
    };
    row.chars().nth(usize::from(code & 15))
}

/// Converts common printable G0 codes to Unicode. Unsupported symbols
/// and control codes return an error. [super::StationText] retains the
/// original bytes regardless of display support.
///
/// ```
/// use modlib_protocols::rds::decode_text;
/// assert_eq!(decode_text(b"Caf\x82")?, "Café");
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
pub fn decode_text(codes: &[u8]) -> Result<String, ProtoError> {
    codes
        .iter()
        .map(|&code| symbol(code).ok_or(ProtoError::Unsupported("RDS G0 code")))
        .collect()
}

/// Converts the supported printable subset to G0 bytes, without padding
/// or control codes. Length limits apply to these bytes, not UTF-8.
///
/// ```
/// use modlib_protocols::rds::encode_text;
/// assert_eq!(encode_text("été")?, [0x82, b't', 0x82]);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
pub fn encode_text(text: &str) -> Result<Vec<u8>, ProtoError> {
    text.chars()
        .map(|ch| {
            if ch.is_ascii() && symbol(ch as u8) == Some(ch) {
                return Ok(ch as u8);
            }
            (0x20..=0xff)
                .find(|&code| symbol(code) == Some(ch))
                .ok_or(ProtoError::Unsupported("RDS G0 character"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn printable_codes_are_reversible() -> Result<(), ProtoError> {
        for b in 0..=255 {
            if let Ok(s) = decode_text(&[b]) {
                assert_eq!(encode_text(&s)?, [b]);
            }
        }
        assert_eq!(encode_text("Ça coûte 5 $")?, b"\x8ba co\x98te 5 \xab");
        assert_eq!(decode_text(&[0x24, 0xab])?, "¤$");
        assert!(encode_text("🙂").is_err());
        assert!(decode_text(&[0x0d]).is_err());
        Ok(())
    }
}
