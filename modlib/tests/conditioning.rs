//! Receiver conditioning on synthetic signals with known impairments.
use modlib::{Block, Complex32, ConfigError, SampleRate, dsp::*};

#[test]
fn remove_complex_offset_and_retain_signal() -> Result<(), ConfigError> {
    let mut dc = DcBlocker::new(SampleRate::new(48000)?, 100.0)?;
    let input: Vec<_> = (0..4800)
        .map(|n| {
            Complex32::new(0.25, -0.5)
                + Complex32::from_polar(0.3, std::f32::consts::FRAC_PI_2 * (n % 4) as f32)
        })
        .collect();
    let mut y = Vec::new();
    dc.process(&input, &mut y);
    let tail = &y[2400..];
    assert!(tail.iter().sum::<Complex32>().norm() / 2400.0 < 1e-5);
    assert!(tail.iter().all(|z| (z.norm() - 0.3).abs() < 0.0001));
    Ok(())
}

#[test]
fn agc_recovers_faster_from_a_rise_than_a_fall() -> Result<(), ConfigError> {
    let mut agc = Agc::new(SampleRate::new(1000)?, 0.5, 0.002, 0.05, 100.0)?;
    let mut out = Vec::new();
    for level in [0.1, 1.0, 0.1] {
        agc.process(&[Complex32::new(0.0, level); 600], &mut out);
        assert!((out.last().expect("samples").im - 0.5).abs() < 0.0001);
    }
    assert!((out[620].im - 0.5).abs() < 0.001);
    assert!(out[1220].im < 0.1);
    Ok(())
}

#[test]
fn gate_remembers_previous_state_inside_hysteresis_band() -> Result<(), ConfigError> {
    let mut gate = Squelch::new(SampleRate::new(1000)?, 0.00001, -10.0, -20.0)?;
    let input = [0.2, 0.5, 0.2, 0.05, 0.2].map(|x| Complex32::new(x, 0.0));
    let mut out = Vec::new();
    gate.process(&input, &mut out);
    assert_eq!(
        out.iter().map(|z| z.re).collect::<Vec<_>>(),
        [0.0, 0.5, 0.2, 0.0, 0.0]
    );
    Ok(())
}

#[test]
fn successive_impulses_extend_blanking_across_chunks() -> Result<(), ConfigError> {
    let mut blanker = NoiseBlanker::new(1.0, 2)?;
    let mut y = Vec::new();
    let x = [0.5, 2.0, 0.5, 3.0, 0.5, 0.5, 0.5].map(|x| Complex32::new(x, 0.0));
    for chunk in x.chunks(2) {
        blanker.process(chunk, &mut y);
    }
    assert_eq!(
        y.iter().map(|z| z.re).collect::<Vec<_>>(),
        [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5]
    );
    Ok(())
}

#[test]
fn acquisition_then_mixing_removes_signed_offset() -> Result<(), ConfigError> {
    let fs = SampleRate::new(48000)?;
    for offset in [-3567.25, 1234.125] {
        let signal: Vec<_> = (0..2000)
            .map(|n| {
                let (s, c) = (std::f64::consts::TAU * offset * f64::from(n) / 48000.0).sin_cos();
                Complex32::new(c as f32, s as f32)
            })
            .collect();
        let mut estimates = Vec::new();
        Afc::new(fs, signal.len())?.process(&signal, &mut estimates);
        let mut baseband = Vec::new();
        Mixer::new(fs, estimates[0].expect("tone"))?.process(&signal, &mut baseband);
        assert!(baseband.iter().all(|z| (*z - 1.0).norm() < 1e-5));
    }
    Ok(())
}

#[test]
fn iq_calibration_restores_the_unit_circle() -> Result<(), ConfigError> {
    let x: Vec<_> = (0..360)
        .map(|n| {
            let t = f64::from(n).to_radians();
            Complex32::new(t.cos() as f32, (1.2 * (t + 0.12).sin()) as f32)
        })
        .collect();
    let mut y = Vec::new();
    IqCorrection::new(1.2, 0.12)?.process(&x, &mut y);
    for (n, z) in y.iter().enumerate() {
        let t = (n as f64).to_radians();
        assert!((f64::from(z.im) - t.sin()).abs() < 2e-7);
        assert!((z.norm() - 1.0).abs() < 2e-7);
    }
    Ok(())
}

#[test]
fn fm_deemphasis_matches_rc_step_response() -> Result<(), ConfigError> {
    for tau in [50e-6, 75e-6] {
        let mut y = Vec::new();
        Biquad::deemphasis(SampleRate::new(48000)?, tau)?.process(&[1.0_f32; 64], &mut y);
        for (n, &level) in y.iter().enumerate() {
            let expected = 1.0 - (-((n + 1) as f64) / (48000.0 * tau)).exp();
            assert!((f64::from(level) - expected).abs() < 3e-7);
        }
    }
    Ok(())
}
