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
