//! Transform and spectral calibration checks.
use modlib::{Block, Complex32, ConfigError, dsp::Fft};
use std::f64::consts::TAU;

fn tone(bin: f64, size: usize, frames: usize) -> Vec<Complex32> {
    (0..size * frames)
        .map(|n| {
            let (s, c) = (TAU * n as f64 * bin / size as f64).sin_cos();
            Complex32::new(c as f32, s as f32)
        })
        .collect()
}

#[test]
fn signed_bins_and_parseval() -> Result<(), ConfigError> {
    let n = 257;
    let input = tone(-21.0, n, 2);
    let mut out = Vec::new();
    Fft::new(n)?.process(&input, &mut out);
    assert_eq!(out.len(), input.len());
    for (frame, x) in out.chunks_exact(n).zip(input.chunks_exact(n)) {
        assert!((frame[n - 21].norm() - n as f32).abs() < 1e-3);
        let energy = |v: &[Complex32]| v.iter().map(|z| z.norm_sqr()).sum::<f32>();
        assert!((energy(frame) / n as f32 - energy(x)).abs() < 0.001);
    }
    Ok(())
}

#[test]
fn welch_calibration_and_overlap() -> Result<(), ConfigError> {
    use modlib::{
        SampleRate,
        dsp::{Spectrum, firdes::Window},
    };
    for window in [Window::Rectangular, Window::Blackman, Window::Kaiser(7.0)] {
        let n = 128;
        let mut psd = Spectrum::new(SampleRate::new(8192)?, n, 64, 3, window)?;
        let mut out = Vec::new();
        psd.process(&tone(7.0, n, 5), &mut out);
        assert_eq!(out.len(), 3 * n);
        for bins in out.chunks_exact(n) {
            assert!(bins.iter().all(|&x| x <= bins[7]));
            assert!((bins.iter().sum::<f64>() * 64.0 - 1.0).abs() < 2e-6);
        }
    }
    Ok(())
}
