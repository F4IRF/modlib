//! Frequency and purity against an independent, absolute-time reference.
use modlib::{ConfigError, SampleRate, dsp::Nco};
use std::f64::consts::TAU;

#[test]
fn million_sample_drift_and_residual() -> Result<(), ConfigError> {
    let fs = 2_400_000;
    let frequency = -137_123.456;
    let mut nco = Nco::new(SampleRate::new(fs)?, frequency)?;
    let count = 1_000_000;
    let mut error_power = 0.0;
    let mut phase_error = 0.0;
    for n in 0..=count {
        let z = nco.next_sample();
        let (s, c) = (TAU * frequency * f64::from(n) / f64::from(fs)).sin_cos();
        let (i, q) = (f64::from(z.re), f64::from(z.im));
        error_power += (i - c).powi(2) + (q - s).powi(2);
        phase_error = (q * c - i * s).atan2(i * c + q * s);
    }
    let drift_hz = phase_error * f64::from(fs) / (TAU * f64::from(count));
    assert!(drift_hz.abs() < 1e-6, "{drift_hz} Hz");
    assert!(error_power / f64::from(count) < 1e-13);
    Ok(())
}

#[test]
fn translates_tone_across_dc() -> Result<(), ConfigError> {
    use modlib::{Block, Complex32, dsp::Mixer};
    let tone = |f: f32, t: u16| {
        Complex32::from_polar(1.0, std::f32::consts::TAU * f * f32::from(t) / 48_000.0)
    };
    let input: Vec<_> = (0..256).map(|t| tone(3200.0, t)).collect();
    let mut output = Vec::new();
    Mixer::new(SampleRate::new(48_000)?, 5000.0)?.process(&input, &mut output);
    for (t, &z) in (0..).zip(&output) {
        assert!((z - tone(-1800.0, t)).norm() < 2e-5);
    }
    Ok(())
}
