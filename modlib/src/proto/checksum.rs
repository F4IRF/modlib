//! Simple message checksums. For polynomial checks see [crate::frame::Crc].
//!
//! ```
//! use modlib::proto::checksum::{fletcher16, sum8, xor};
//! assert_eq!(xor(b"GPGLL,4916.45,N,12311.12,W,225444,A"), 0x31);
//! assert_eq!(sum8(&[255, 2]), 1);
//! assert_eq!(fletcher16(b"abcde"), 0xc8f0);
//! ```

/// XOR of the NMEA body, excluding the opening delimiter and `*HH`.
pub fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |acc, &b| acc ^ b)
}
/// Unsigned sum modulo 256.
pub fn sum8(bytes: &[u8]) -> u8 {
    bytes.iter().copied().fold(0, u8::wrapping_add)
}
/// Fletcher-16 with zero initial sums, modulo 255, first sum in the low byte.
pub fn fletcher16(bytes: &[u8]) -> u16 {
    let (mut a, mut b) = (0u16, 0u16);
    for &byte in bytes {
        a = (a + u16::from(byte)) % 255;
        b = (b + a) % 255;
    }
    (b << 8) | a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zeroes_and_carries() {
        assert_eq!(xor(&[]), 0);
        assert_eq!(sum8(&[255; 257]), 255);
        assert_eq!(fletcher16(&[255; 257]), 0);
        assert_eq!(fletcher16(b"abcdef"), 0x2057);
    }
}
