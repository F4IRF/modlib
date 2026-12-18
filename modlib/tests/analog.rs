//! Baseband-to-audio validation with independent reference waveforms.
use modlib::{Block, Complex32, ConfigError, Demodulator, SampleRate, analog::*};

#[test]
fn discriminator_tracks_tones_through_phase_wraps() -> Result<(), ConfigError> {
    let rate = SampleRate::new(48000)?;
    for hz in [-19200.0, 6000.0] {
        let signal: Vec<_> = (0..1000)
            .map(|k| {
                let (s, c) = (std::f64::consts::TAU * hz * f64::from(k) / 48000.0).sin_cos();
                Complex32::new(c as f32, s as f32)
            })
            .collect();
        let mut d = FmDiscriminator::new(rate);
        assert_eq!(d.sample_rate(), rate);
        let mut out = Vec::new();
        d.process(&signal, &mut out);
        assert_eq!(out.len(), signal.len());
        assert!(out[1..].iter().all(|&x| (f64::from(x) - hz).abs() < 0.005));
    }
    Ok(())
}

fn audio_link(
    mode: Analog,
    fs: u32,
    tone: f64,
    delay: usize,
    min_sinad: f64,
) -> Result<(), ConfigError> {
    let rate = SampleRate::new(fs)?;
    let (mut tx, mut rx) = mode.link(rate)?;
    assert_eq!(rx.sample_rate(), rate);
    let audio: Vec<_> = (0..12000)
        .map(|k| (0.5 * (std::f64::consts::TAU * tone * f64::from(k) / f64::from(fs)).sin()) as f32)
        .collect();
    let mut iq = Vec::new();
    tx.process(&audio, &mut iq);
    let mut y = Vec::new();
    for piece in iq.chunks(71) {
        rx.process(piece, &mut y);
    }
    assert_eq!(y.len(), audio.len());
    let mut noise = 0.0;
    let mut power = 0.0;
    for (a, b) in audio.iter().zip(&y[delay..]).skip(4096) {
        noise += f64::from(a - b).powi(2);
        power += f64::from(*a).powi(2);
    }
    let db = 10.0_f64 * (power / noise).log10();
    assert!(db > min_sinad, "{mode:?} SINAD {db} dB");
    Ok(())
}

#[test]
fn fm_audio_fidelity() -> Result<(), ConfigError> {
    audio_link(Analog::nbfm(), 48000, 1000.0, 0, 85.0)?;
    for tau in [50e-6, 75e-6] {
        audio_link(Analog::wbfm(tau), 240000, 1000.0, 0, 90.0)?;
    }
    Ok(())
}

#[test]
fn pm_unwraps_multiple_turns() -> Result<(), ConfigError> {
    audio_link(Analog::Pm(16.0), 48000, 1000.0, 0, 100.0)
}

#[test]
fn am_and_suppressed_carrier_audio() -> Result<(), ConfigError> {
    for synchronous in [false, true] {
        audio_link(
            Analog::Am {
                depth: 0.8,
                synchronous,
            },
            48000,
            2000.0,
            0,
            40.0,
        )?;
    }
    audio_link(Analog::Dsb, 48000, 1000.0, 0, 90.0)
}

#[test]
fn ssb_selects_only_the_requested_sideband() -> Result<(), ConfigError> {
    for mode in [Analog::Usb(5000.0), Analog::Lsb(-5000.0)] {
        audio_link(mode, 48000, 3000.0, 126, 60.0)?;
    }
    let rate = SampleRate::new(48000)?;
    let (mut tx, _) = Analog::Usb(0.0).link(rate)?;
    let (_, mut rx) = Analog::Lsb(0.0).link(rate)?;
    let mut iq = Vec::new();
    let mut out = Vec::new();
    let tone: Vec<_> = (0..2000)
        .map(|k| (std::f32::consts::TAU * (k % 16) as f32 / 16.0).cos())
        .collect();
    tx.process(&tone, &mut iq);
    rx.process(&iq, &mut out);
    assert!(out[300..].iter().all(|v| v.abs() < 0.001));
    Ok(())
}

#[test]
fn cw_beat_oscillator_rejects_an_adjacent_carrier() -> Result<(), ConfigError> {
    let (mut tx, mut rx) = Analog::Cw {
        pitch: 750.0,
        cutoff: 250.0,
    }
    .link(SampleRate::new(8000)?)?;
    let mut iq = Vec::new();
    tx.process(&[1.0; 2000], &mut iq);
    for (n, x) in iq.iter_mut().enumerate() {
        *x += Complex32::from_polar(1.0, std::f32::consts::TAU * (n % 8) as f32 / 8.0);
    }
    let mut out = Vec::new();
    rx.process(&iq, &mut out);
    for (n, y) in out.iter().enumerate().skip(500) {
        assert!((y - (std::f32::consts::TAU * 3.0 * (n % 32) as f32 / 32.0).cos()).abs() < 0.001);
    }
    Ok(())
}
