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
