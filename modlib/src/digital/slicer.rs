use crate::{
    Block, Complex32, ConfigError, Symbol,
    sync::{TimingDetector, TimingRecovery},
};
use std::collections::VecDeque;

/// Uniform real-valued decision levels. Optional peak tracking follows
/// multiplicative gain when the outer levels occur regularly.
///
/// ```
/// use modlib::digital::Slicer;
/// let mut decision = Slicer::new(4, -3.0, 3.0)?;
/// assert_eq!(decision.slice(0.7), 2);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub struct Slicer {
    levels: u16,
    low: f64,
    high: f64,
    decay: Option<f64>,
    peak: f64,
}

impl Slicer {
    /// First and last decision levels, with intermediate levels equally spaced.
    pub fn new(levels: u16, low: f32, high: f32) -> Result<Self, ConfigError> {
        if levels < 2 || !low.is_finite() || !high.is_finite() || low >= high {
            return Err(ConfigError("decision levels"));
        }
        Ok(Self {
            levels,
            low: low.into(),
            high: high.into(),
            decay: None,
            peak: 0.0,
        })
    }
    /// Enables peak tracking with instantaneous attack and an exponential
    /// release time measured in symbols.
    pub fn adaptive(mut self, symbols: f64) -> Result<Self, ConfigError> {
        if !symbols.is_finite() || symbols < 1.0 {
            return Err(ConfigError("peak release"));
        }
        self.decay = Some((-1.0 / symbols).exp());
        Ok(self)
    }
    /// Returns the nearest index, saturating at either edge. A non-finite
    /// sample maps to zero without changing the level estimate.
    pub fn slice(&mut self, x: f32) -> Symbol {
        if !x.is_finite() {
            return 0;
        }
        let mut v = f64::from(x);
        if let Some(decay) = self.decay {
            self.peak = (self.peak * decay).max(v.abs());
            if self.peak > 0.0 {
                v *= self.low.abs().max(self.high.abs()) / self.peak;
            }
        }
        let max = f64::from(self.levels - 1);
        (((v - self.low) / (self.high - self.low)) * max)
            .round()
            .clamp(0.0, max) as Symbol
    }
}
impl Block for Slicer {
    type In = f32;
    type Out = Symbol;
    fn process(&mut self, input: &[f32], out: &mut Vec<Symbol>) {
        out.extend(input.iter().map(|&x| self.slice(x)));
    }
    fn reset(&mut self) {
        self.peak = 0.0;
    }
}
// For rectangular pulses, slide a one-symbol boxcar before timing.
// Inputs are centered and normalized for the timing detector, then
// rescaled for the slicer. Already matched RRC samples use a unit window.
pub(super) struct LevelClock {
    history: VecDeque<f64>,
    length: usize,
    sum: f64,
    center: f64,
    range: f64,
    loop_filter: TimingRecovery,
}
impl LevelClock {
    pub(super) fn new(
        slicer: &Slicer,
        sps: usize,
        length: usize,
        bandwidth: f64,
    ) -> Result<Self, ConfigError> {
        let loop_filter = TimingRecovery::new(sps as f64, TimingDetector::Gardner, bandwidth)?;
        Ok(Self {
            history: VecDeque::with_capacity(length),
            length,
            sum: 0.0,
            center: (slicer.high + slicer.low) / 2.0,
            range: (slicer.high - slicer.low) / 2.0,
            loop_filter,
        })
    }
    pub(super) fn update(&mut self, level: f64) -> Option<f32> {
        if self.history.len() == self.length {
            self.sum -= self.history.pop_front().unwrap_or_default();
        }
        let value = if level.is_finite() { level } else { 0.0 };
        self.history.push_back(value);
        self.sum += value;
        if self.history.len() < self.length {
            return None;
        }
        let centered = (self.sum / self.length as f64 - self.center) / self.range;
        self.loop_filter
            .update(Complex32::new(centered as f32, 0.0))
            .map(|z| (self.center + self.range * f64::from(z.re)) as f32)
    }
    pub(super) fn reset(&mut self) {
        self.history.clear();
        self.sum = 0.0;
        self.loop_filter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_and_ties() -> Result<(), ConfigError> {
        assert!(Slicer::new(1, -1.0, 1.0).is_err());
        assert!(Slicer::new(2, 1.0, 1.0).is_err());
        assert!(Slicer::new(2, 0.0, 1.0)?.adaptive(0.0).is_err());
        let mut out = Vec::new();
        Slicer::new(4, -3.0, 3.0)?.process(&[-9.0, -2.0, 0.0, 2.1, f32::NAN], &mut out);
        assert_eq!(out, [0, 1, 2, 3, 0]);
        Ok(())
    }
}
