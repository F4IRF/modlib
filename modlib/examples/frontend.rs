//! Select a 24 kHz offset channel from a 192 ksample/s CS16 LE recording.
//! Write gain-controlled 32 ksample/s CF32 LE IQ to standard output.
//!
//! ```text
//! cargo run --release -p modlib --features io --example frontend < input.cs16 > channel.cf32
//! ```

use modlib::{
    Block, SampleRate,
    dsp::{
        Agc, DcBlocker, FirDecimator, Mixer, Resampler,
        firdes::{self, Window},
    },
    io::{Endian, IqFormat},
};
use std::io::{self, Read, Write};

fn convert(mut source: impl Read, mut sink: impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let fs = SampleRate::new(192_000)?;
    let mut decoder = IqFormat::Cs16(Endian::Little).decoder();
    let mut dc = DcBlocker::new(fs, 50.0)?;
    let mut mixer = Mixer::new(fs, 24_000.0)?;
    let taps = firdes::low_pass(193, 12_000.0 / f64::from(fs.hz()), Window::Blackman)?;
    let mut channel = FirDecimator::new(4, &taps)?;
    let mut resampler = Resampler::new(2, 3)?;
    let mut agc = Agc::new(SampleRate::new(32_000)?, 0.5, 0.001, 0.010, 20.0)?;

    let mut bytes = [0; 8192];
    let (mut a, mut b, mut encoded) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        let n = match source.read(&mut bytes) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        // Reuse two buffers. Each block appends to its destination.
        a.clear();
        decoder.process(&bytes[..n], &mut a);
        b.clear();
        dc.process(&a, &mut b);
        a.clear();
        mixer.process(&b, &mut a);
        b.clear();
        channel.process(&a, &mut b);
        a.clear();
        resampler.process(&b, &mut a);
        b.clear();
        agc.process(&a, &mut b);
        encoded.clear();
        IqFormat::Cf32(Endian::Little).encode(&b, &mut encoded);
        sink.write_all(&encoded)?;
    }
    decoder.finish()?;
    sink.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    convert(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use modlib::Complex32;

    #[test]
    fn recovers_a_station_despite_receiver_bias() -> Result<(), Box<dyn std::error::Error>> {
        let mut bytes = Vec::new();
        for n in 0..38_400 {
            let t = std::f64::consts::TAU * 25_000.0 * f64::from(n) / 192_000.0;
            for x in [t.cos() + 0.3, t.sin() - 0.15] {
                bytes.extend(((x * 8192.0).round() as i16).to_le_bytes());
            }
        }
        let mut raw = Vec::new();
        convert(&bytes[..], &mut raw)?;
        let mut out = Vec::new();
        IqFormat::Cf32(Endian::Little).decode(&raw, &mut out)?;
        assert_eq!(out.len(), 6400);
        let step = Complex32::from_polar(1.0, std::f32::consts::TAU / 32.0);
        for pair in out[3200..].windows(2) {
            assert!((pair[0].norm() - 0.5).abs() < 0.001);
            assert!((pair[0] * step - pair[1]).norm() < 0.0001);
        }
        Ok(())
    }

    #[test]
    fn incomplete_recording_is_reported() {
        let error = convert(&[0_u8; 7][..], io::sink()).expect_err("truncated pair");
        assert_eq!(
            error.downcast_ref::<io::Error>().map(io::Error::kind),
            Some(io::ErrorKind::UnexpectedEof)
        );
    }
}
