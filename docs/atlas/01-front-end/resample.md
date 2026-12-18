[Contents](../README.md) · 1.22 · Front end

# Polyphase resampling

To change sample rate while preserving in-band frequencies, reconstruct the filtered signal at the new clock instants.

## Principle

A ratio L/M corresponds to interpolation by L, filtering and decimation by M. The polyphase implementation selects the coefficients needed at each output instant.

> `Fs′ = Fs × L/M    ·    t[k] = kM/(L Fs)`

![The 48 and 32 kS/s grids coincide every three input periods.](../figures/resample.svg)

*Figure 1.22 — The 48 and 32 kS/s grids coincide every three input periods.*

## Worked example

For L = 2 and M = 3, a 4 kHz sinusoid goes from twelve to eight points per cycle. The plot compares ideal instants after delay compensation. The causal block starts with zero history.

## Implementation and limitations

The target passband extends to 80% of the smaller Nyquist frequency, here 12.8 kHz. Account for `delay()` in input samples when comparing waveforms.

- [`Resampler`](../../../modlib/src/dsp/resample.rs) · [Rust tests](../../../modlib/tests/resample.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Digital filters](https://pysdr.org/content/filters.html)

---

[← CIC](cic.md) · [Contents](../README.md) · [→ Hilbert transform and analytic signals](hilbert.md)
