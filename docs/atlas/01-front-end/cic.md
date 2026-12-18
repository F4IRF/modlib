[Contents](../README.md) · 1.21 · Front end

# CIC · Decimation by moving sums

A cascaded integrator-comb decimator chains K moving averages of length R. It reduces the rate by an integer factor with additions and subtractions in the high-rate section.

## Principle

For frequency f in cycles per input sample, zeros occur at k/R for integers k that are not multiples of R. Take the limit at DC to obtain the gain.

> `|H(f)| = |sin(πRf)/(R sin(πf))|ᴷ`

![A three-tap compensator flattens the response near DC for R = 8 and K = 3.](../figures/cic.svg)

*Figure 1.21 — A three-tap compensator flattens the response near DC for R = 8 and K = 3.*

## Worked example

With a 384 kS/s input the output rate is 48 kS/s and the first null is at 48 kHz. The output compensator taps are [−a, 1+2a, −a], where a = K(1−1/R²)/24 ≈ 0.123.

## Implementation and limitations

The compensator corrects local curvature. Check rejection of channels folding into the passband. The first output follows R inputs and depends on the initial filter history.

- [`Cic`](../../../modlib/src/dsp/cic.rs) · [Rust tests](../../../modlib/tests/filters.rs) · [Layer guide](../../guide/src/frontend.md)
- [E. B. Hogenauer, CIC filters, 1981](https://doi.org/10.1109/TASSP.1981.1163535)

---

[← Biquad](biquad.md) · [Contents](../README.md) · [→ Polyphase resampling](resample.md)
