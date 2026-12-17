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
