//! Linear-phase FIR design. Frequencies are in cycles per sample (Nyquist
//! is 0.5). Odd lengths give an integral group delay of (length − 1)/2.
//! See Harris (1978), *On the use of windows for harmonic analysis*.

use crate::ConfigError;
use std::f64::consts::{PI, TAU};

/// Symmetric window for a finite sequence.
///
/// ```
/// use modlib::dsp::firdes::Window;
/// let w = Window::Blackman.weights(5)?;
/// assert_eq!(w[2], 1.0);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub enum Window {
    /// Equal weights.
    Rectangular,
    /// Raised cosine with nonzero endpoints.
    Hamming,
    /// Three-term Blackman window.
    Blackman,
    /// Kaiser window with beta in [0, 60].
    Kaiser(f64),
}

// Modified Bessel function I0 by its convergent power series.
fn i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..=128 {
        term *= (x / (2.0 * f64::from(k))).powi(2);
        sum += term;
        if term <= sum * f64::EPSILON {
            break;
        }
    }
    sum
}

impl Window {
    /// Computes 2 to 2²⁰ weights, including both endpoints.
    pub fn weights(self, len: usize) -> Result<Vec<f32>, ConfigError> {
        if !(2..=1 << 20).contains(&len) {
            return Err(ConfigError("window length"));
        }
        let scale = match self {
            Self::Kaiser(beta) if !(0.0..=60.0).contains(&beta) => {
                return Err(ConfigError("Kaiser beta"));
            }
            Self::Kaiser(beta) => 1.0 / i0(beta),
            _ => 1.0,
        };
        Ok((0..len)
            .map(|k| {
                let t = k.min(len - 1 - k) as f64 / (len - 1) as f64;
                let w = match self {
                    Self::Rectangular => 1.0,
                    Self::Hamming => 0.54 - 0.46 * (TAU * t).cos(),
                    Self::Blackman => 0.42 - 0.5 * (TAU * t).cos() + 0.08 * (2.0 * TAU * t).cos(),
                    Self::Kaiser(beta) => i0(2.0 * beta * (t * (1.0 - t)).sqrt()) * scale,
                };
                w as f32
            })
            .collect())
    }
}

pub(super) fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

fn normalize(mut taps: Vec<f32>, gain: f64) -> Result<Vec<f32>, ConfigError> {
    if !gain.is_finite() || gain.abs() < f64::EPSILON {
        return Err(ConfigError("filter gain"));
    }
    for h in &mut taps {
        *h = (f64::from(*h) / gain) as f32;
    }
    Ok(taps)
}

fn prototype(
    len: usize,
    window: Window,
    response: impl Fn(f64) -> f64,
) -> Result<Vec<f32>, ConfigError> {
    if len % 2 == 0 {
        return Err(ConfigError("even filter length"));
    }
    let mut taps = window.weights(len)?;
    for (n, h) in taps.iter_mut().enumerate() {
        *h *= response(n.abs_diff(len / 2) as f64) as f32;
    }
    Ok(taps)
}

/// Windowed sinc with unity DC gain. Cutoff is the transition midpoint,
/// strictly between DC and Nyquist. Length must be odd and at least three.
///
/// ```
/// use modlib::dsp::firdes::{Window, low_pass};
/// let taps = low_pass(101, 6000.0 / 48000.0, Window::Hamming)?;
/// assert_eq!(taps.len(), 101);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
pub fn low_pass(len: usize, cutoff: f64, window: Window) -> Result<Vec<f32>, ConfigError> {
    if !(0.0 < cutoff && cutoff < 0.5) {
        return Err(ConfigError("cutoff"));
    }
    let taps = prototype(len, window, |n| sinc(2.0 * cutoff * n))?;
    let dc = taps.iter().map(|&h| f64::from(h)).sum();
    normalize(taps, dc)
}

/// Estimates the length and Kaiser beta for a transition width in cycles
/// per sample and a stopband rejection of 21 to 180 dB. The Kaiser order
/// estimate is approximate. Verify the resulting response for tight masks.
pub fn kaiser_low_pass(
    cutoff: f64,
    transition: f64,
    attenuation_db: f64,
) -> Result<Vec<f32>, ConfigError> {
    if !(transition > 0.0 && cutoff >= transition / 2.0 && cutoff + transition / 2.0 <= 0.5) {
        return Err(ConfigError("transition width"));
    }
    if !(21.0..=180.0).contains(&attenuation_db) {
        return Err(ConfigError("attenuation"));
    }
    let beta = if attenuation_db > 50.0 {
        0.1102 * (attenuation_db - 8.7)
    } else {
        let a = attenuation_db - 21.0;
        0.5842 * a.powf(0.4) + 0.07886 * a
    };
    let order = ((attenuation_db - 8.0) / (2.285 * TAU * transition)).ceil() as usize;
    low_pass(order.saturating_add(1) | 1, cutoff, Window::Kaiser(beta))
}

/// Windowed band-pass with unity gain at the center between the two
/// transition midpoints, in cycles per sample. Both edges must lie in (0, 0.5).
pub fn band_pass(len: usize, low: f64, high: f64, window: Window) -> Result<Vec<f32>, ConfigError> {
    if !(0.0 < low && low < high && high < 0.5) {
        return Err(ConfigError("band edges"));
    }
    let center = PI * (high + low);
    let taps = prototype(len, window, |n| sinc((high - low) * n) * (center * n).cos())?;
    let gain = taps
        .iter()
        .enumerate()
        .map(|(n, &h)| f64::from(h) * (center * n.abs_diff(len / 2) as f64).cos())
        .sum();
    normalize(taps, gain)
}

/// Unit-energy root-raised-cosine pulse. `span` is the full duration in
/// symbols. The length is span × samples per symbol + 1 and must be odd.
/// The roll-off lies in [0, 1]. Zero roll-off reduces to sinc.
pub fn rrc(span: usize, sps: usize, rolloff: f64) -> Result<Vec<f32>, ConfigError> {
    if !(0.0..=1.0).contains(&rolloff) {
        return Err(ConfigError("roll-off"));
    }
    let a = rolloff;
    let taps = pulse(span, sps, |t| {
        if t == 0.0 {
            return 1.0 + a * (4.0 / PI - 1.0);
        }
        let x = 4.0 * a * t;
        if (x - 1.0).abs() < 1e-8 {
            let (s, c) = (PI * t).sin_cos();
            return a / std::f64::consts::SQRT_2 * ((1.0 + 2.0 / PI) * s + (1.0 - 2.0 / PI) * c);
        }
        ((PI * t * (1.0 - a)).sin() + x * (PI * t * (1.0 + a)).cos()) / (PI * t * (1.0 - x * x))
    })?;
    let energy = taps.iter().map(|&h| f64::from(h).powi(2)).sum::<f64>();
    normalize(taps, energy.sqrt())
}

fn pulse(span: usize, sps: usize, shape: impl Fn(f64) -> f64) -> Result<Vec<f32>, ConfigError> {
    if sps < 2 {
        return Err(ConfigError("samples per symbol"));
    }
    let len = span.saturating_mul(sps).saturating_add(1);
    prototype(len, Window::Rectangular, |n| shape(n / sps as f64))
}

/// Unity-DC Gaussian pulse with half-power bandwidth B and symbol time T.
/// The positive BT product must place B below Nyquist. As for [rrc], use
/// at least two samples per symbol and an even span × sps.
pub fn gaussian(span: usize, sps: usize, bt: f64) -> Result<Vec<f32>, ConfigError> {
    if !(0.0 < bt && bt < sps as f64 / 2.0) {
        return Err(ConfigError("bandwidth-time product"));
    }
    let taps = pulse(span, sps, |t| {
        (-(PI * bt * t).powi(2) * 2.0 / std::f64::consts::LN_2).exp()
    })?;
    let dc = taps.iter().map(|&h| f64::from(h)).sum();
    normalize(taps, dc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_bounds_and_symmetry() -> Result<(), ConfigError> {
        assert!(gaussian(4, 8, f64::INFINITY).is_err());
        assert!(rrc(4, 1, 0.2).is_err());
        assert!(rrc(4, 8, 1.01).is_err());
        assert!(rrc(usize::MAX, 8, 0.2).is_err());
        assert!(band_pass(31, 0.2, 0.1, Window::Blackman).is_err());
        for window in [
            Window::Rectangular,
            Window::Hamming,
            Window::Blackman,
            Window::Kaiser(7.5),
        ] {
            let h = low_pass(31, 0.2, window)?;
            assert!(h.iter().eq(h.iter().rev()));
            assert!((h.iter().sum::<f32>() - 1.0).abs() < 2e-6);
        }
        assert!(Window::Kaiser(f64::NAN).weights(3).is_err());
        assert!(Window::Hamming.weights(usize::MAX).is_err());
        assert!(low_pass(10, 0.1, Window::Hamming).is_err());
        assert!(low_pass(5, f64::NAN, Window::Hamming).is_err());
        assert!(kaiser_low_pass(0.01, 0.1, 80.0).is_err());
        assert!(kaiser_low_pass(0.1, 0.1, 0.0).is_err());
        assert!(kaiser_low_pass(0.1, f64::MIN_POSITIVE, 40.0).is_err());
        Ok(())
    }
}
