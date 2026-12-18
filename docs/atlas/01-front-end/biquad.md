[Contents](../README.md) · 1.20 · Front end

# Biquad · Second-order recursive filter

A recursive section uses earlier outputs to produce a long response with few coefficients. The same real coefficients work on audio and IQ.

## Principle

The denominator sets the poles, which must lie strictly inside the unit circle. Transposed direct form II stores two states. Mind the signs of the denominator coefficients in the feedback path.

> `H(z) = (b₀+b₁z⁻¹+b₂z⁻²)/(1+a₁z⁻¹+a₂z⁻²)`

![For FM de-emphasis, 50 µs gives a faster rise than 75 µs.](../figures/biquad.svg)

*Figure 1.20 — For FM de-emphasis, 50 µs gives a faster rise than 75 µs.*

## Worked example

The single-pole `deemphasis` case uses p = exp(−1/(Fs τ)), b₀ = 1−p and a₁ = −p. At 48 kHz and 50 µs, p ≈ 0.6592. The response exceeds 99% after five time constants.

## Implementation and limitations

Keep state across reads. Resetting the section for each audio packet reintroduces the transient and can cause periodic clicks.

- [`Biquad`](../../../modlib/src/dsp/biquad.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [S. W. Smith, The Scientist and Engineer’s Guide to DSP, chap. 19](https://www.dspguide.com/ch19.htm)

---

[← FIR convolution and decimation](fir.md) · [Contents](../README.md) · [→ CIC](cic.md)
