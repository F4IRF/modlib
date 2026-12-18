use super::AisMessage;
use crate::ProtoError;
use modlib::proto::checksum::xor;

fn symbol(c: u8) -> Result<u8, ProtoError> {
    match c {
        48..=87 => Ok(c - 48),
        96..=119 => Ok(c - 56),
        _ => Err(ProtoError::Field("AIS armoring")),
    }
}
fn digit(s: &str) -> Result<u8, ProtoError> {
    match s.as_bytes() {
        [x @ b'0'..=b'9'] => Ok(x - b'0'),
        _ => Err(ProtoError::Field("NMEA counter")),
    }
}
fn body(s: &str) -> Result<&str, ProtoError> {
    let s = s
        .strip_suffix("\r\n")
        .or_else(|| s.strip_suffix('\n'))
        .unwrap_or(s);
    if s.len() > 80 || !s.is_ascii() {
        return Err(ProtoError::Length);
    }
    let (b, check) = s
        .strip_prefix('!')
        .and_then(|s| s.split_once('*'))
        .ok_or(ProtoError::Field("NMEA envelope"))?;
    if check.len() != 2
        || !check.bytes().all(|c| c.is_ascii_hexdigit())
        || u8::from_str_radix(check, 16) != Ok(xor(b.as_bytes()))
    {
        return Err(ProtoError::Integrity);
    }
    Ok(b)
}
impl AisMessage {
    /// Verifies and joins one ordered set of AIVDM or AIVDO sentences.
    /// The caller groups fragments by source and sequence number.
    pub fn from_nmea(lines: &[&str]) -> Result<Self, ProtoError> {
        if !(1..=9).contains(&lines.len()) {
            return Err(ProtoError::Length);
        }
        let mut key = None;
        let mut bytes = Vec::with_capacity(53);
        let mut acc = 0u16;
        let mut used = 0;
        for (i, &line) in lines.iter().enumerate() {
            let mut fields = body(line)?.split(',');
            let mut next = || fields.next().ok_or(ProtoError::Length);
            let name = next()?;
            let count = usize::from(digit(next()?)?);
            let number = usize::from(digit(next()?)?);
            let sequence = next()?;
            let channel = next()?;
            let data = next()?;
            let fill = digit(next()?)?;
            if fields.next().is_some()
                || !matches!(name, "AIVDM" | "AIVDO")
                || !matches!(channel, "A" | "B" | "1" | "2" | "")
                || data.is_empty()
            {
                return Err(ProtoError::Field("NMEA fields"));
            }
            if !sequence.is_empty() {
                digit(sequence)?;
            }
            let id = (name, sequence, channel);
            if count != lines.len() || number != i + 1 || key.is_some_and(|k| k != id) {
                return Err(ProtoError::Field("fragment order"));
            }
            key = Some(id);
            if fill > 5 || (number < count && fill != 0) {
                return Err(ProtoError::Field("fill bits"));
            }
            for c in data.bytes() {
                acc = (acc << 6) | u16::from(symbol(c)?);
                used += 6;
                if used >= 8 {
                    used -= 8;
                    bytes.push((acc >> used) as u8);
                    acc &= (1 << used) - 1;
                }
            }
            if number == count && (used != fill || acc != 0) {
                return Err(ProtoError::Field("NMEA padding"));
            }
        }
        Self::parse(&bytes)
    }

    /// Emits checksummed AIVDM sentences with CRLF endings. The sequence
    /// digit is used only when multiple fragments are needed.
    pub fn to_nmea(&self, channel: char, sequence: u8) -> Result<Vec<String>, ProtoError> {
        if !matches!(channel, 'A' | 'B') || sequence > 9 {
            return Err(ProtoError::Field("NMEA channel or sequence"));
        }
        let bytes = self.encode()?;
        let bits = bytes.len() * 8;
        let groups = bits.div_ceil(6);
        let count = groups.div_ceil(60);
        let seq = if count == 1 {
            String::new()
        } else {
            sequence.to_string()
        };
        let mut result = Vec::with_capacity(count);
        for i in 0..count {
            let mut armor = String::new();
            for j in i * 60..groups.min((i + 1) * 60) {
                let mut code = 0;
                for k in j * 6..j * 6 + 6 {
                    code <<= 1;
                    if k < bits {
                        code |= (bytes[k / 8] >> (7 - k % 8)) & 1;
                    }
                }
                armor.push(char::from(code + if code < 40 { 48 } else { 56 }));
            }
            let fill = if i + 1 == count { groups * 6 - bits } else { 0 };
            let text = format!("AIVDM,{count},{},{seq},{channel},{armor},{fill}", i + 1);
            result.push(format!("!{text}*{:02X}\r\n", xor(text.as_bytes())));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_gaps_and_invalid_padding() {
        for c in 88..96 {
            assert!(symbol(c).is_err());
        }
        for b in [
            "AIVDM,1,1,,B,1,6",
            "AIVDM,1,1,,A,X,0",
            "AIVDM,1,1,,A,11,4",
            "AIVDM,1,1,,A,00,2",
            "AIVDM,1,1,,A,0000,0,x",
            "AIVDM,1,1,,Z,0000,0",
            "AIVDM,1,x,,A,0000,0",
        ] {
            let s = format!("!{b}*{:02X}", xor(b.as_bytes()));
            assert!(AisMessage::from_nmea(&[&s]).is_err(), "{s}");
        }
        assert!(AisMessage::from_nmea(&[]).is_err());
        assert!(body(&"a".repeat(81)).is_err());
    }
}
