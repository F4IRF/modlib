//! Frequency-modulated waveform checks.
use modlib::{Block, Complex32, ConfigError, SampleRate, digital::*};

#[test]
fn continuous_phase_links_with_unknown_initial_phase() -> Result<(), ConfigError> {
    for (mode, n, sps) in [
        (Cpfsk::msk(), 2, 4),
        (Cpfsk::msk().gaussian(0.3), 2, 8),
        (Cpfsk::new(2, 0.7).gaussian(0.5), 2, 8),
        (Cpfsk::new(4, 0.27), 4, 10),
        (Cpfsk::new(4, 0.25).rrc(0.5), 4, 10),
        (Cpfsk::new(8, 1.0), 8, 16),
        (Cpfsk::new(64, 1.0), 64, 80),
    ] {
        let (mut tx, mut rx) = mode.link(SampleRate::new(48000)?, sps)?;
        let data: Vec<_> = (0..257u32)
            .map(|k| ((k * 101 + 17) ^ ((k * k) >> 2)) as u16 % n)
            .collect();
        let mut iq = Vec::new();
        tx.process(&data, &mut iq);
        tx.drain(&mut iq);
        for z in &mut iq {
            assert!((z.norm() - 1.0).abs() < 1e-6);
            *z *= Complex32::from_polar(0.5, 2.4);
        }
        let mut got = Vec::new();
        for chunk in iq.chunks(31) {
            rx.process(chunk, &mut got);
        }
        assert_eq!(got.len(), data.len());
        for (i, (a, b)) in data.iter().zip(got).enumerate() {
            assert_eq!(*a, b, "{mode:?} at {i}");
        }
    }
    Ok(())
}

#[test]
fn afsk_through_an_fm_audio_channel() -> Result<(), ConfigError> {
    let rate = SampleRate::new(48000)?;
    for preset in [Afsk::BELL_202, Afsk::V23] {
        let (mut tx, mut rx) = preset.link(rate, 40)?;
        let (mut fm, mut disc) = modlib::analog::Analog::nbfm().link(rate)?;
        let bits: Vec<_> = (0..1000).map(|k| ((k * 31 + k / 3) % 2) as u16).collect();
        let (mut audio, mut iq, mut got) = (Vec::new(), Vec::new(), Vec::new());
        tx.process(&bits, &mut audio);
        fm.process(&audio, &mut iq);
        audio.clear();
        disc.process(&iq, &mut audio);
        for part in audio.chunks(53) {
            rx.process(part, &mut got);
        }
        assert_eq!(got, bits);
    }
    Ok(())
}

#[cfg(feature = "fft")]
#[test]
fn fft_tone_bank_handles_half_bin_centers() -> Result<(), ConfigError> {
    let rate = SampleRate::new(48000)?;
    for m in [2, 3, 8, 32, 64, 65] {
        let (mut tx, _) = Cpfsk::new(m, 1.0).link(rate, 80)?;
        let mut rx = MfskDemod::new(rate, 80, m)?;
        let data: Vec<_> = (0..m).rev().collect();
        let mut iq = Vec::new();
        tx.process(&data, &mut iq);
        let mut y = Vec::new();
        rx.process(&iq, &mut y);
        assert_eq!(y, data);
    }
    Ok(())
}

#[cfg(feature = "fft")]
#[test]
fn chirp_links_recover_all_spreading_factors() -> Result<(), ConfigError> {
    use modlib::Demodulator;
    for sf in 7..=12 {
        let n = 1u16 << sf;
        let data = [0, 1, n / 2, n - 1, 39];
        let mut tx = CssMod::new(sf)?;
        let mut rx = CssDemod::new(SampleRate::new(125000)?, sf)?;
        assert_eq!(rx.sample_rate().hz(), 125000);
        let mut iq = Vec::new();
        tx.process(&data, &mut iq);
        for (k, z) in iq.iter_mut().enumerate() {
            *z = *z * Complex32::from_polar(0.35, 1.3) + Complex32::from_polar(0.6, k as f32 * 0.7);
        }
        let mut got = Vec::new();
        for part in iq.chunks(97) {
            rx.process(part, &mut got);
        }
        assert_eq!(got, data);
    }
    Ok(())
}

#[test]
fn coherent_half_sine_arms_track_msk_and_gmsk() -> Result<(), ConfigError> {
    for mode in [
        Cpfsk::msk(),
        Cpfsk::msk().gaussian(0.3),
        Cpfsk::msk().gaussian(0.4),
    ] {
        let (mut tx, mut rx) = mode.coherent_msk(SampleRate::new(48000)?, 8)?;
        let data: Vec<_> = (0..256)
            .flat_map(|k| (0..8).map(move |bit| ((k >> bit) & 1) as u16))
            .collect();
        let mut x = Vec::new();
        tx.process(&data, &mut x);
        tx.drain(&mut x);
        let mut y = Vec::new();
        rx.process(&x, &mut y);
        assert!(data == y, "{mode:?}");
    }
    Ok(())
}

#[test]
fn frequency_levels_track_a_slow_clock() -> Result<(), ConfigError> {
    use modlib::Demodulator;
    let fs = SampleRate::new(48000)?;
    let source: Vec<_> = (0..18000u32)
        .map(|k| (((k * 71) ^ (k >> 3)) % 2) as u16)
        .collect();
    for mode in [
        Cpfsk::msk(),
        Cpfsk::msk().gaussian(0.3),
        Cpfsk::msk().rrc(0.4),
    ] {
        let (mut tx, rx) = mode.link(fs, 4)?;
        let mut rx = rx.timing(0.01)?;
        assert_eq!(rx.sample_rate(), fs);
        let mut x = Vec::new();
        tx.process(&source, &mut x);
        tx.drain(&mut x);
        let mut y = Vec::new();
        for n in 0..x.len() - 2 {
            let time = n as f64 / 1.0001;
            let k = time as usize;
            rx.process(
                &[x[k] + (x[k + 1] - x[k]) * (time - k as f64) as f32],
                &mut y,
            );
        }
        assert!(y.len() >= source.len() - 5);
        assert!(y.iter().zip(&source).all(|(a, b)| a == b), "{mode:?}");
    }
    Ok(())
}

#[cfg(feature = "io")]
#[test]
fn independent_four_tone_cs16_capture() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::io::{Endian, IqFormat};
    let raw = include_bytes!("fixtures/4fsk.cs16");
    let mut decoder = IqFormat::Cs16(Endian::Little).decoder();
    let (_, mut rx) = Cpfsk::new(4, 0.25).link(SampleRate::new(48_000)?, 10)?;
    let mut samples = Vec::new();
    let mut data = Vec::new();
    for piece in raw.chunks(13) {
        samples.clear();
        decoder.process(piece, &mut samples);
        rx.process(&samples, &mut data);
    }
    decoder.finish()?;
    assert_eq!(data, [0, 3, 2, 1, 2, 3, 0, 1]);
    Ok(())
}
