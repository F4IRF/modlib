//! Offline 8x interpolation for one complex channel. No IIO access.
//! stdin and stdout use CS16 LE with left-aligned signed 12-bit codes.
//! Keep headroom for filter overshoot. Discard output on any error.
use modlib::{
    Block, Complex32,
    dsp::Resampler,
    io::{Endian, IqFormat},
};
use std::io::{self, Read, Write};

const FACTOR: usize = 8;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn convert(mut input: impl Read, mut output: impl Write) -> Result<()> {
    let mut resampler = Resampler::<Complex32>::new(FACTOR as u32, 1)?;
    let delay = resampler.delay();
    let mut skip = delay * FACTOR;
    let mut decoder = IqFormat::Cs16(Endian::Little).decoder();
    let mut buf = [0; 8192];
    let (mut iq, mut filtered, mut bytes) = (vec![], vec![], vec![]);
    let mut seen = false;
    loop {
        let n = input.read(&mut buf)?;
        iq.clear();
        if n == 0 {
            if !seen {
                return Err("empty IQ stream".into());
            }
            iq.resize(delay, Complex32::default());
        } else {
            decoder.process(&buf[..n], &mut iq);
            seen |= !iq.is_empty();
            if iq
                .iter()
                .any(|z| [z.re, z.im].iter().any(|v| (v * 2048.).fract() != 0.))
            {
                return Err("expected left-aligned 12-bit IQ".into());
            }
        }
        filtered.clear();
        resampler.process(&iq, &mut filtered);
        bytes.clear();
        let trim = skip.min(filtered.len());
        skip -= trim;
        for z in &filtered[trim..] {
            for value in [z.re, z.im] {
                let code = (value * 2048.).round();
                if !(-2048.0..=2047.0).contains(&code) {
                    return Err("interpolated sample out of range".into());
                }
                bytes.extend_from_slice(&((code as i16) << 4).to_le_bytes());
            }
        }
        output.write_all(&bytes)?;
        if n == 0 {
            decoder.finish()?;
            return Ok(output.flush()?);
        }
    }
}

fn main() -> Result<()> {
    convert(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_tone_and_duration_across_reads() -> Result<()> {
        let mut input = vec![];
        for i in 0..4101 {
            let phase = std::f64::consts::TAU * i as f64 / 16.;
            for x in [phase.cos(), phase.sin()] {
                let code = (480. * x).round() as i16;
                input.extend_from_slice(&(code << 4).to_le_bytes());
            }
        }
        let mut data = vec![];
        convert(&input[..], &mut data)?;
        assert_eq!(data.len(), input.len() * FACTOR);
        for (i, pair) in data.chunks_exact(4).enumerate().skip(512).take(31000) {
            let phase = std::f64::consts::TAU * i as f64 / 128.;
            for (bytes, x) in pair.chunks_exact(2).zip([phase.cos(), phase.sin()]) {
                let code = i16::from_le_bytes([bytes[0], bytes[1]]);
                assert_eq!(code & 15, 0);
                assert!((f64::from(code >> 4) - 480. * x).abs() < 2.);
            }
        }
        Ok(())
    }

    #[test]
    fn rejects_empty_partial_and_misaligned_data() {
        for input in [&[][..], &[0, 0, 0], &[0; 5], &[1, 0, 0, 0]] {
            assert!(convert(input, io::sink()).is_err());
        }
    }

    #[test]
    fn refuses_overshoot_instead_of_wrapping_dac_codes() {
        let mut input = vec![0; 512];
        for pair in input[256..].chunks_exact_mut(4) {
            pair[..2].copy_from_slice(&(2047_i16 << 4).to_le_bytes());
        }
        assert!(convert(&input[..], io::sink()).is_err());
    }
}
