//! Compare the output directly to a sinusoid sampled on the new clock.
use modlib::{Block, Complex32, ConfigError, dsp::Resampler};
use std::f64::consts::TAU;

fn tone(time: f64, f: f64) -> Complex32 {
    let (s, c) = (TAU * time * f).sin_cos();
    Complex32::new(c as f32, s as f32)
}

fn check_tone(mut r: Resampler<Complex32>, ratio: f64) {
    let f = 0.32 * ratio.min(1.0);
    let delay = r.delay() as f64;
    let input: Vec<_> = (0..4096)
        .map(|n| {
            let t = f64::from(n);
            let interference = if ratio < 0.7 {
                tone(t, 0.42)
            } else {
                Complex32::default()
            };
            tone(t, f) + interference
        })
        .collect();
    let mut out = Vec::new();
    r.process(&input, &mut out);
    let skip = (2.0 * delay * ratio).ceil() as usize;
    let error: f32 = out
        .iter()
        .enumerate()
        .skip(skip)
        .map(|(n, &y)| (y - tone(n as f64 / ratio - delay, f)).norm_sqr())
        .sum();
    let db = 10.0 * (error / (out.len() - skip) as f32).log10();
    assert!(db < -60.0, "ratio {ratio}, residual {db} dB");
}

#[test]
fn rational_clocks() -> Result<(), ConfigError> {
    for (l, m) in [(160, 147), (147, 160), (1, 4), (2, 5), (5, 2), (1001, 1000)] {
        check_tone(Resampler::new(l, m)?, f64::from(l) / f64::from(m));
    }
    Ok(())
}

#[test]
fn fractional_clock() -> Result<(), ConfigError> {
    for ratio in [2.0_f64.sqrt(), 0.999_912_5, 0.424_242_1] {
        check_tone(Resampler::fractional(ratio)?, ratio);
    }
    Ok(())
}
