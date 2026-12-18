//! Amplitude and time-domain pulse decisions.
use modlib::{Block, ConfigError, digital::*};

#[test]
fn adaptive_thresholds_follow_gain_steps() -> Result<(), ConfigError> {
    let mut slicer = Slicer::new(4, 0.0, 3.0)?.adaptive(64.0)?;
    for gain in [0.1, 0.4, 1.0, 2.0] {
        let mut y = Vec::new();
        slicer.process(&[3.0 * gain, 0.0, gain, 2.0 * gain], &mut y);
        assert_eq!(y, [3, 0, 1, 2]);
    }
    Ok(())
}

#[test]
fn pulse_links_tolerate_unknown_phase_and_interference() -> Result<(), ConfigError> {
    use modlib::{Complex32, SampleRate};
    for (mode, n) in [
        (Pulse::Ook, 2),
        (Pulse::Ask(8), 8),
        (Pulse::Ppm(4), 4),
        (Pulse::Pwm { short: 3, long: 9 }, 2),
    ] {
        let (mut tx, mut rx) = mode.link(SampleRate::new(48000)?, 12)?;
        if matches!(mode, Pulse::Ook | Pulse::Ask(_)) {
            rx = rx.adaptive(512.0)?;
        }
        let data: Vec<_> = (0..128).map(|k| n - 1 - k % n).collect();
        let mut signal = Vec::new();
        tx.process(&data, &mut signal);
        for (k, x) in signal.iter_mut().enumerate() {
            *x = *x * Complex32::from_polar(0.45, 0.127 * k as f32) + Complex32::new(0.003, 0.0);
        }
        let mut decoded = Vec::new();
        for part in signal.chunks(7) {
            rx.process(part, &mut decoded);
        }
        assert_eq!(decoded, data);
    }
    Ok(())
}

#[test]
fn envelope_clock_follows_a_faster_source() -> Result<(), ConfigError> {
    use modlib::{Demodulator, SampleRate};
    let fs = SampleRate::new(48000)?;
    for (mode, n) in [(Pulse::Ook, 2), (Pulse::Ask(4), 4)] {
        let data: Vec<_> = (0..18000u32)
            .map(|k| (((k * 71) ^ (k >> 3)) % n) as u16)
            .collect();
        let (mut tx, rx) = mode.link(fs, 4)?;
        let mut rx = rx.timing(0.01)?;
        assert_eq!(rx.sample_rate(), fs);
        let mut x = Vec::new();
        tx.process(&data, &mut x);
        let mut y = Vec::new();
        for j in 0..x.len() - 10 {
            let time = j as f64 / 0.9999;
            let k = time as usize;
            rx.process(
                &[x[k] + (x[k + 1] - x[k]) * (time - k as f64) as f32],
                &mut y,
            );
        }
        assert!(y.len() >= data.len() - 4);
        assert!(y.iter().zip(&data).all(|(a, b)| a == b), "{mode:?}");
    }
    Ok(())
}
