//! Measurements with analytically known input levels.
use modlib::{Block, Complex32, ConfigError, SampleRate, dsp::PowerMeter};

#[test]
fn meter_step_response() -> Result<(), ConfigError> {
    let mut meter = PowerMeter::new(SampleRate::new(48000)?, 0.01)?;
    let mut levels = Vec::new();
    meter.process(&[Complex32::new(0.0, 0.5); 100], &mut levels);
    assert!((levels[99] + 6.0206).abs() < 0.0001);
    meter.process(&[Complex32::default(); 480], &mut levels);
    assert!((levels[579] - levels[99] + 10.0 * std::f64::consts::LOG10_E).abs() < 1e-8);
    Ok(())
}

// Box-Muller on a deterministic sequence of open-interval uniforms.
fn noisy_carrier(db: f64) -> Vec<Complex32> {
    let mut seed = 0x5eed_u32;
    let mut uniform = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (f64::from(seed) + 0.5) / 4294967296.0
    };
    (0..65536)
        .map(|_| {
            let r = (-uniform().ln() * 10.0_f64.powf(-db / 10.0)).sqrt();
            let (s, c) = (std::f64::consts::TAU * uniform()).sin_cos();
            Complex32::new((1.0 + r * c) as f32, (r * s) as f32)
        })
        .collect()
}

#[test]
fn m2m4_recovers_injected_snr() -> Result<(), ConfigError> {
    use modlib::dsp::SnrEstimator;
    for db in [0.0, 3.0, 10.0, 20.0] {
        let signal = noisy_carrier(db);
        let mut out = Vec::new();
        SnrEstimator::new(signal.len())?.process(&signal, &mut out);
        let measured = out[0].expect("identifiable");
        assert!((db - measured).abs() < 1.0, "{db}, measured {measured}");
    }
    Ok(())
}

#[cfg(feature = "fft")]
#[test]
fn spectral_snr_from_welch() -> Result<(), ConfigError> {
    use modlib::dsp::{SnrEstimator, Spectrum, firdes::Window};
    for db in [0.0, 3.0, 10.0, 20.0] {
        let mut out = Vec::new();
        Spectrum::new(SampleRate::new(48000)?, 256, 256, 256, Window::Rectangular)?
            .process(&noisy_carrier(db), &mut out);
        let measured = SnrEstimator::spectral(&out, 0..1).expect("DC carrier");
        assert!((db - measured).abs() < 1.0, "{db}, measured {measured}");
    }
    Ok(())
}
