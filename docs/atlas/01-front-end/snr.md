[Contents](../README.md) · 1.15 · Front end

# Moment-based signal-to-noise ratio

In circular complex white Gaussian noise, second and fourth moments separate the powers of a constant-envelope signal and the noise.

## Principle

Estimate M₂ and M₄ by averaging |x|² and |x|⁴. For signal power S and noise power B, M₂ = S+B and M₄ = S²+4SB+2B². Eliminating B gives the M2M4 model.

> `S = √(2M₂² − M₄)    ·    SNR = 10 log₁₀[S/(M₂−S)]`

![The estimates spread out as noise power comes to dominate carrier power.](../figures/snr.svg)

*Figure 1.15 — The estimates spread out as noise power comes to dominate carrier power.*

## Worked example

With S = 1 and B = 0.1, the theoretical moments are 1.1 and 1.42. The formula returns 10 dB. The simulation plots the 10th, 50th and 90th percentiles of finite estimates from 200 windows of 256 points per level.

## Implementation and limitations

At low SNR the empirical radicand can turn negative, leaving some windows without an estimate. QAM amplitude variations also invalidate the model.

- [`SnrEstimator`](../../../modlib/src/dsp/snr.rs) · [Rust tests](../../../modlib/tests/measurements.rs) · [Layer guide](../../guide/src/frontend.md)
- [D. R. Pauluzzi and N. C. Beaulieu, SNR estimation, 2000](https://doi.org/10.1109/26.871393)

---

[← Mean power and level in dBFS](power.md) · [Contents](../README.md) · [→ Normalized correlation and preamble detection](correlator.md)
