//! Check masks using the direct frequency response, independent of the FFT.
use modlib::{ConfigError, dsp::firdes::*};
use std::f64::consts::TAU;

fn gain(h: &[f32], f: f64) -> f64 {
    let mut i = 0.0;
    let mut q = 0.0;
    for (n, &tap) in h.iter().enumerate() {
        let (s, c) = (TAU * f * n as f64).sin_cos();
        i += f64::from(tap) * c;
        q += f64::from(tap) * s;
    }
    i.hypot(q)
}

#[test]
fn low_pass_masks() -> Result<(), ConfigError> {
    for (taps, tolerance) in [
        (low_pass(101, 0.125, Window::Hamming)?, 0.003),
        (low_pass(101, 0.125, Window::Blackman)?, 0.0004),
        (kaiser_low_pass(0.125, 0.05, 80.0)?, 0.0002),
        (kaiser_low_pass(0.125, 0.05, 45.0)?, 0.012),
    ] {
        for n in 0..=512 {
            let f = f64::from(n) / 1024.0;
            let response = gain(&taps, f);
            if f < 0.09 {
                assert!((response - 1.0).abs() < tolerance, "{f} {response}");
            }
            if f > 0.16 {
                assert!(response < tolerance, "{f} {response}");
            }
        }
    }
    Ok(())
}
