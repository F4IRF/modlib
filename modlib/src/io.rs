//! Raw interleaved I/Q, with I first. Integer full scale is a power of
//! two, so all integer codes are exactly representable in `f32`.

use crate::{Block, Complex32};
use std::io::{Error, ErrorKind, Result};

/// Byte order of each multi-byte component.
///
/// ```
/// use modlib::io::{Endian, IqFormat};
/// assert_eq!(IqFormat::Cs16(Endian::Big).bytes_per_sample(), 4);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Endian {
    /// Least significant byte first.
    Little,
    /// Most significant byte first.
    Big,
}

impl Endian {
    fn native<const N: usize>(self, mut bytes: [u8; N]) -> [u8; N] {
        if cfg!(target_endian = "little") != (self == Self::Little) {
            bytes.reverse();
        }
        bytes
    }
}

/// A pair of components encoded in a raw IQ stream.
///
/// ```
/// use modlib::{Complex32, io::IqFormat};
/// let mut samples = Vec::new();
/// IqFormat::Cu8.decode(&[128, 0], &mut samples)?;
/// assert_eq!(samples, [Complex32::new(0.0, -1.0)]);
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IqFormat {
    /// Unsigned 8-bit components with zero at 128.
    Cu8,
    /// Signed 8-bit components.
    Cs8,
    /// Signed 16-bit components.
    Cs16(Endian),
    /// IEEE 754 binary32 components, preserving all bit patterns.
    Cf32(Endian),
}

impl IqFormat {
    /// Total number of bytes occupied by I and Q together.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::Cu8 | Self::Cs8 => 2,
            Self::Cs16(_) => 4,
            Self::Cf32(_) => 8,
        }
    }

    fn component(self, bytes: &[u8]) -> f32 {
        match self {
            Self::Cu8 => (f32::from(bytes[0]) - 128.0) / 128.0,
            Self::Cs8 => f32::from(bytes[0] as i8) / 128.0,
            Self::Cs16(order) => {
                f32::from(i16::from_ne_bytes(order.native([bytes[0], bytes[1]]))) / 32768.0
            }
            Self::Cf32(order) => {
                f32::from_ne_bytes(order.native([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
        }
    }

    fn pair(self, bytes: &[u8]) -> Complex32 {
        let (i, q) = bytes.split_at(self.bytes_per_sample() / 2);
        Complex32::new(self.component(i), self.component(q))
    }

    /// Appends decoded samples. A truncated pair returns `UnexpectedEof`
    /// and leaves `out` unchanged. Use [Self::decoder] for partial reads.
    pub fn decode(self, bytes: &[u8], out: &mut Vec<Complex32>) -> Result<()> {
        let chunks = bytes.chunks_exact(self.bytes_per_sample());
        if !chunks.remainder().is_empty() {
            return Err(Error::new(ErrorKind::UnexpectedEof, "incomplete IQ pair"));
        }
        out.extend(chunks.map(|chunk| self.pair(chunk)));
        Ok(())
    }

    /// Appends encoded pairs. Integer encodings round to nearest (ties
    /// away from zero), saturate at the endpoints and map NaN to silence.
    pub fn encode(self, samples: &[Complex32], out: &mut Vec<u8>) {
        for &sample in samples {
            for x in [sample.re, sample.im] {
                match self {
                    Self::Cu8 => out.push(((x * 128.0).round() as i8 as u8) ^ 128),
                    Self::Cs8 => out.push((x * 128.0).round() as i8 as u8),
                    Self::Cs16(order) => {
                        out.extend(order.native(((x * 32768.0).round() as i16).to_ne_bytes()))
                    }
                    Self::Cf32(order) => out.extend(order.native(x.to_ne_bytes())),
                }
            }
        }
    }

    /// Creates a decoder that accepts arbitrary byte boundaries.
    pub fn decoder(self) -> IqDecoder {
        IqDecoder {
            format: self,
            partial: [0; 8],
            used: 0,
        }
    }
}

/// Streaming decoder with room for one incomplete pair.
///
/// ```
/// use modlib::{Block, io::IqFormat};
/// let mut rx = IqFormat::Cs8.decoder();
/// let mut out = Vec::new();
/// rx.process(&[0], &mut out);
/// rx.process(&[64], &mut out);
/// rx.finish()?;
/// assert_eq!(out[0].im, 0.5);
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct IqDecoder {
    format: IqFormat,
    partial: [u8; 8],
    used: usize,
}

impl IqDecoder {
    /// Checks that the last pair was complete at end of stream.
    pub fn finish(self) -> Result<()> {
        if self.used != 0 {
            return Err(Error::new(ErrorKind::UnexpectedEof, "incomplete IQ pair"));
        }
        Ok(())
    }
}

impl Block for IqDecoder {
    type In = u8;
    type Out = Complex32;

    fn process(&mut self, mut input: &[u8], out: &mut Vec<Complex32>) {
        let size = self.format.bytes_per_sample();
        if self.used != 0 {
            let count = (size - self.used).min(input.len());
            self.partial[self.used..self.used + count].copy_from_slice(&input[..count]);
            self.used += count;
            if self.used != size {
                return;
            }
            out.push(self.format.pair(&self.partial[..size]));
            input = &input[count..];
        }
        let chunks = input.chunks_exact(size);
        self.used = chunks.remainder().len();
        self.partial[..self.used].copy_from_slice(chunks.remainder());
        out.extend(chunks.map(|chunk| self.format.pair(chunk)));
    }

    fn reset(&mut self) {
        self.used = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Endian::*;
    use IqFormat::*;

    #[test]
    fn known_wire_bytes_and_clipping() -> Result<()> {
        for (format, expected) in [
            (Cu8, &[0, 255][..]),
            (Cs8, &[128, 127]),
            (Cs16(Big), &[128, 0, 127, 255]),
            (Cs16(Little), &[0, 128, 255, 127]),
        ] {
            let mut raw = Vec::new();
            format.encode(&[Complex32::new(-2.0, 1.0)], &mut raw);
            assert_eq!(raw, expected);
            let mut out = Vec::new();
            format.decode(&raw, &mut out)?;
            assert_eq!(out[0].re, -1.0);
            assert_eq!(
                out[0].im,
                if raw.len() == 2 {
                    127.0 / 128.0
                } else {
                    32767.0 / 32768.0
                }
            );
        }
        let mut raw = Vec::new();
        Cf32(Big).encode(&[Complex32::new(1.0, -0.0)], &mut raw);
        assert_eq!(raw, [63, 128, 0, 0, 128, 0, 0, 0]);
        Cu8.encode(&[Complex32::new(f32::NAN, 0.0)], &mut raw);
        assert_eq!(&raw[8..], &[128, 128]);
        Ok(())
    }

    #[test]
    fn truncation_is_explicit() {
        let mut out = vec![Complex32::default()];
        assert_eq!(
            Cs8.decode(&[1, 2, 3], &mut out)
                .expect_err("odd length")
                .kind(),
            ErrorKind::UnexpectedEof
        );
        assert_eq!(out.len(), 1);
        let mut decoder = Cs8.decoder();
        decoder.process(&[1], &mut out);
        assert!(decoder.finish().is_err());
    }
}
