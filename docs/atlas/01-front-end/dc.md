[Contents](../README.md) · 1.08 · Front end

# DC rejection

A constant offset in I or Q produces a spectral line at zero frequency. A single-pole high-pass filter gradually removes it.

## Principle

The zero at z = 1 cancels DC. For a −3 dB corner fc, set u = tan(π fc/Fs) and r = (1 − u)/(1 + u). The normalization factor gives unity gain at Nyquist.

> `H(z) = (1+r)(1−z⁻¹) / [2(1−r z⁻¹)]`

![Gain rises from zero toward unity, reaching 0.707 at 50 Hz.](../figures/dc.svg)

*Figure 1.08 — Gain rises from zero toward unity, reaching 0.707 at 50 Hz.*

## Worked example

At 48 kS/s with fc = 50 Hz, r is about 0.99348. A constant unit input produces a tail proportional to rⁿ. After 20 ms its amplitude is below 0.002.

## Implementation and limitations

A desired carrier near DC also suffers attenuation. For AM with a carrier, tune off center during capture or reject DC before centering the channel.

- [`DcBlocker`](../../../modlib/src/dsp/dc.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [S. W. Smith, The Scientist and Engineer’s Guide to DSP, chap. 19](https://www.dspguide.com/ch19.htm)

---

[← Offset tuning and LO leakage rejection](offset.md) · [Contents](../README.md) · [→ IQ imbalance correction](iq-correction.md)
