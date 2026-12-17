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

#[test]
fn band_pass_rejects_both_adjacent_channels() -> Result<(), ConfigError> {
    let h = band_pass(151, 0.12, 0.23, Window::Blackman)?;
    for n in 0..=500 {
        let f = f64::from(n) / 1000.0;
        if (0.15..=0.20).contains(&f) {
            assert!((gain(&h, f) - 1.0).abs() < 0.001);
        }
        if !(0.09..=0.26).contains(&f) {
            assert!(gain(&h, f) < 0.0002);
        }
    }
    Ok(())
}

#[test]
fn matched_rrc_has_negligible_inter_symbol_interference() -> Result<(), ConfigError> {
    for alpha in [0.2, 0.25, 0.35, 1.0] {
        let h = rrc(32, 8, alpha)?;
        assert!((h.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-6);
        for lag in (8..=96).step_by(8) {
            let isi = h.iter().zip(&h[lag..]).map(|(a, b)| a * b).sum::<f32>();
            assert!(isi.abs() < 0.001, "{alpha} {lag} {isi}");
        }
    }
    assert!(rrc(8, 4, 0.0)?[12].abs() < 1e-6);
    Ok(())
}

#[test]
fn gaussian_bandwidth_is_half_power() -> Result<(), ConfigError> {
    for bt in [0.3, 0.4, 0.5] {
        let h = gaussian(6, 8, bt)?;
        assert!((gain(&h, 0.0) - 1.0).abs() < 1e-6);
        assert!((gain(&h, bt / 8.0).powi(2) - 0.5).abs() < 1e-5);
    }
    Ok(())
}
