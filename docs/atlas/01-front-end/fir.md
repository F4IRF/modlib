[Contents](../README.md) · 1.19 · Front end

# FIR convolution and decimation

A finite impulse response filter combines recent samples with fixed weights. Decimation then retains one point in M.

## Principle

The first coefficient multiplies the current sample. The block evaluates the sum at indices 0, M, 2M and so on, with zero initial history. Setting M = 1 recovers the basic `Fir` filter.

> `y[k] = Σ h[r] x[kM−r]    ·    Fs_out = Fs/M`

![Decimation retains even indices of the two-point moving average.](../figures/fir.svg)

*Figure 1.19 — Decimation retains even indices of the two-point moving average.*

## Worked example

With two coefficients of 0.5 and x = [2, 4, 0, 2, 0, 0], causal convolution gives 1, 3, 2, 1, 1, 0. For M = 2 the output is 1, 2, 1.

## Implementation and limitations

This short average illustrates timing. To limit aliasing, attenuate frequencies above the new Nyquist frequency sufficiently. Feed zeros to drain the filter at the end of a burst.

- [`FirDecimator`](../../../modlib/src/dsp/fir.rs) · [Rust tests](../../../modlib/tests/filters.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Digital filters](https://pysdr.org/content/filters.html)

---

[← Windowed FIR filter design](firdes.md) · [Contents](../README.md) · [→ Biquad](biquad.md)
