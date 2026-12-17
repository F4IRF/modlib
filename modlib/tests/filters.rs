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

fn tone(n: usize, f: f64) -> modlib::Complex32 {
    let (s, c) = (TAU * n as f64 * f).sin_cos();
    modlib::Complex32::new(c as f32, s as f32)
}

#[test]
fn filter_a_two_tone_channel() -> Result<(), ConfigError> {
    use modlib::{Block, dsp::Fir};
    let mut fir = Fir::new(&low_pass(101, 0.1, Window::Blackman)?)?;
    let input: Vec<_> = (0..1000).map(|n| tone(n, 0.025) + tone(n, -0.2)).collect();
    let mut out = Vec::new();
    fir.process(&input, &mut out);
    for (n, &x) in out.iter().enumerate().skip(100) {
        assert!((x - tone(n - 50, 0.025)).norm() < 0.0002);
    }
    Ok(())
}

#[test]
fn decimation_matches_direct_filtering_and_rejects_alias() -> Result<(), ConfigError> {
    use modlib::{
        Block,
        dsp::{Fir, FirDecimator},
    };
    let h = low_pass(129, 0.09, Window::Blackman)?;
    let input: Vec<_> = (0..2001).map(|n| tone(n, 0.02) + tone(n, 0.27)).collect();
    let mut full = Vec::new();
    Fir::new(&h)?.process(&input, &mut full);
    let mut out = Vec::new();
    FirDecimator::new(4, &h)?.process(&input, &mut out);
    assert!(out.iter().eq(full.iter().step_by(4)));
    for (n, &x) in out.iter().enumerate().skip(32) {
        assert!((x - tone(n * 4 - 64, 0.02)).norm() < 0.0001);
    }
    Ok(())
}

#[test]
fn compensated_cic_rejects_an_image_and_limits_droop() -> Result<(), ConfigError> {
    use modlib::{Block, dsp::Cic};
    let mut cic = Cic::new(64, 4)?;
    for (f, expected) in [(0.08, 1.0), (1.0, 0.0)] {
        let x: Vec<_> = (0..8192).map(|n| tone(n, f / 64.0)).collect();
        let mut y = Vec::new();
        cic.process(&x, &mut y);
        assert_eq!(y.len(), 128);
        for z in &y[8..] {
            assert!((z.norm() - expected).abs() < 0.003, "{}", z.norm());
        }
        cic.reset();
    }
    Ok(())
}

#[test]
fn hilbert_produces_a_positive_frequency_analytic_signal() -> Result<(), ConfigError> {
    use modlib::{Block, dsp::Hilbert};
    let mut hilbert = Hilbert::new(127)?;
    for f in [0.05, 0.15, 0.3, 0.45] {
        let x: Vec<_> = (0..1000).map(|n| tone(n, f).re).collect();
        let mut y = Vec::new();
        hilbert.process(&x, &mut y);
        for (n, &z) in y.iter().enumerate().skip(126) {
            assert!((z - tone(n - 63, f)).norm() < 0.0002);
        }
        hilbert.reset();
    }
    Ok(())
}
