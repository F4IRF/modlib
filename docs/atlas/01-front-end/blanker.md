[Contents](../README.md) · 1.10 · Front end

# Impulse noise blanking

A short interference pulse can excite a filter for many samples. The blanker zeros the peak and a configurable interval after it.

## Principle

For amplitude threshold A and hold time H, each crossing starts a window of H + 1 samples. Successive windows can overlap.

> `y[n] = 0 if max(|x[n−k]|, 0 ≤ k ≤ H) > A, otherwise y[n] = x[n]`

![The peak at index 8 and the next two samples disappear without shifting later samples.](../figures/blanker.svg)

*Figure 1.10 — The peak at index 8 and the next two samples disappear without shifting later samples.*

## Worked example

At 48 kS/s with A = 1 and H = 2, the block replaces three samples with zeros over 62.5 µs. A second impulse at index 10 extends blanking through index 12.

## Implementation and limitations

Nonfinite values also trigger blanking. A valid PPM pulse may exceed the threshold. Inspect the amplitude distribution before choosing A.

- [`NoiseBlanker`](../../../modlib/src/dsp/blanker.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Noise and random variables](https://pysdr.org/content/noise.html)

---

[← IQ imbalance correction](iq-correction.md) · [Contents](../README.md) · [→ Automatic gain control](agc.md)
