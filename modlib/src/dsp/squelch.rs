use super::PowerMeter;
use crate::{Block, Complex32, ConfigError, SampleRate};

/// Power gate. Opens at the high threshold, closes at the low threshold,
/// and inserts zeros while closed to preserve timing.
///
/// ```
/// use modlib::{Block, Complex32, SampleRate, dsp::Squelch};
/// let mut y = Vec::new();
/// let mut gate = Squelch::new(SampleRate::new(48000)?, 0.01, -35.0, -40.0)?;
/// gate.process(&[Complex32::new(0.001, 0.0)], &mut y);
/// assert_eq!(y[0].re, 0.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Squelch {
    meter: PowerMeter,
    high: f64,
    low: f64,
    open: bool,
}

impl Squelch {
    /// Sets the averaging time in seconds and finite thresholds in dBFS.
    /// The open threshold must exceed the close threshold.
    pub fn new(
        rate: SampleRate,
        seconds: f64,
        open_db: f64,
        close_db: f64,
    ) -> Result<Self, ConfigError> {
        if !open_db.is_finite() || !close_db.is_finite() || open_db <= close_db {
            return Err(ConfigError("squelch thresholds"));
        }
        Ok(Self {
            meter: PowerMeter::new(rate, seconds)?,
            high: open_db,
            low: close_db,
            open: false,
        })
    }

    /// Whether the current power estimate enables reception.
    pub fn is_open(&self) -> bool {
        self.open
    }
}

impl Block for Squelch {
    type In = Complex32;
    type Out = Complex32;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Complex32>) {
        for &x in input {
            let p = self.meter.update(x);
            if p >= self.high {
                self.open = true;
            }
            if p <= self.low {
                self.open = false;
            }
            out.push(if self.open && x.is_finite() {
                x
            } else {
                Complex32::default()
            });
        }
    }
    fn reset(&mut self) {
        self.meter.reset();
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_and_reset() -> Result<(), ConfigError> {
        let fs = SampleRate::new(48000)?;
        assert!(Squelch::new(fs, 0.01, -40.0, -35.0).is_err());
        let mut gate = Squelch::new(fs, 0.01, -35.0, -40.0)?;
        gate.process(&[Complex32::new(1.0, 0.0)], &mut Vec::new());
        assert!(gate.is_open());
        gate.reset();
        assert!(!gate.is_open());
        Ok(())
    }
}
