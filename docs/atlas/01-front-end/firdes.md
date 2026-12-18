[Contents](../README.md) · 1.18 · Front end

# Windowed FIR filter design

An ideal frequency cutoff requires an infinite impulse response. A window limits the length and trades transition width against sidelobe level.

## Principle

For odd N, center the impulse at D = (N−1)/2. Express fc in cycles per sample and use sinc(u) = sin(πu)/(πu), with sinc(0) = 1. Divide the coefficients by their sum for unity DC gain.

> `h[n] ∝ w[n] × 2fc × sinc(2fc(n−D))`

![At equal length, Blackman lowers distant sidelobes and widens the transition compared with a rectangular window.](../figures/firdes.svg)

*Figure 1.18 — At equal length, Blackman lowers distant sidelobes and widens the transition compared with a rectangular window.*

## Worked example

With 101 taps, Fs = 48 kHz and a 6 kHz cutoff, pass 0.125 to the constructor. The delay is 50 samples or 1.042 ms. The cutoff is the amplitude midpoint of the transition.

## Implementation and limitations

Check gain at both mask edges. The module also provides Gaussian and root-raised-cosine pulses for symbol shaping.

- [`firdes::low_pass`](../../../modlib/src/dsp/firdes.rs) · [Rust tests](../../../modlib/tests/filters.rs) · [Layer guide](../../guide/src/frontend.md)
- [F. J. Harris, windows and harmonic analysis, 1978](https://doi.org/10.1109/PROC.1978.10837)

---

[← Goertzel](goertzel.md) · [Contents](../README.md) · [→ FIR convolution and decimation](fir.md)
