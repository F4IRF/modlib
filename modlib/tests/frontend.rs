//! End-to-end front end fed by an independent, quantized two-station signal.
use modlib::{
    Block, Complex32, SampleRate,
    dsp::{
        FirDecimator, Mixer, Resampler,
        firdes::{self, Window},
    },
    io::{Endian, IqFormat},
};
use std::f64::consts::TAU;

fn station(t: f64, hz: f64, amplitude: f64) -> Complex32 {
    let (s, c) = (TAU * t * hz).sin_cos();
    Complex32::new((amplitude * c) as f32, (amplitude * s) as f32)
}

fn recording() -> Vec<u8> {
    let mut raw = Vec::new();
    for n in 0..19200 {
        let t = f64::from(n) / 192000.0;
        let z = station(t, 25000.0, 0.25) + station(t, -22000.0, 0.65);
        for x in [z.re, z.im] {
            raw.extend(((x * 32768.0).round() as i16).to_le_bytes());
        }
    }
    raw
}

fn receive(raw: &[u8], chunk: usize) -> Result<Vec<Complex32>, Box<dyn std::error::Error>> {
    let mut decoder = IqFormat::Cs16(Endian::Little).decoder();
    let mut mixer = Mixer::new(SampleRate::new(192000)?, 24000.0)?;
    let taps = firdes::low_pass(193, 12000.0 / 192000.0, Window::Blackman)?;
    let mut channel = FirDecimator::new(4, &taps)?;
    let mut resampler = Resampler::new(2, 3)?;
    let (mut a, mut b, mut out) = (Vec::new(), Vec::new(), Vec::new());
    for bytes in raw.chunks(chunk) {
        a.clear();
        decoder.process(bytes, &mut a);
        b.clear();
        mixer.process(&a, &mut b);
        a.clear();
        channel.process(&b, &mut a);
        resampler.process(&a, &mut out);
    }
    decoder.finish()?;
    Ok(out)
}

#[test]
fn raw_iq_to_32_khz_rejects_stronger_alias() -> Result<(), Box<dyn std::error::Error>> {
    let raw = recording();
    let out = receive(&raw, 251)?;
    assert_eq!(out, receive(&raw, raw.len())?);
    assert_eq!(out.len(), 3200);

    // Compensate 96 input samples and 60 samples at the intermediate rate.
    let delay = 96.0 / 192000.0 + 60.0 / 48000.0;
    let mut residual = 0.0;
    for (n, &x) in out.iter().enumerate().skip(128) {
        let expected = station(n as f64 / 32000.0 - delay, 1000.0, 0.25);
        residual += (x - expected).norm_sqr();
    }
    let db = 10.0 * (residual / (out.len() - 128) as f32 / 0.25_f32.powi(2)).log10();
    assert!(db < -60.0, "residual {db} dB");
    Ok(())
}
