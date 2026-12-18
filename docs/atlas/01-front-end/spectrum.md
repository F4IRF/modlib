[Contents](../README.md) · 1.25 · Front end · Feature `fft`

# Welch power spectral density

Welch’s method reduces spectral estimate variability by averaging periodograms. For complex inputs, the two halves of the spectrum carry distinct information.

## Principle

For each segment m, multiply N samples by window w and transform the result into Xₘ. The sum of squared window weights sets the normalization in power per hertz.

> `S[k] = Σₘ |Xₘ[k]|² / (K Fs Σₙ w[n]²)`

![Averaging sixteen segments reduces noise floor fluctuations around a 3 kHz tone.](../figures/spectrum.svg)

*Figure 1.25 — Averaging sixteen segments reduces noise floor fluctuations around a 3 kHz tone.*

## Worked example

At 48 kS/s with N = 256, hop 128 and K = 16, the first estimate requires 2,176 samples. Multiply the sum of the bins by 187.5 Hz to recover window-weighted mean power.

## Implementation and limitations

The plot centers frequencies and converts to decibels for display. With `fft`, the block returns linear power densities in FFT order. Average before converting to decibels.

- [`Spectrum`](../../../modlib/src/dsp/spectrum.rs) · [Rust tests](../../../modlib/tests/spectrum.rs) · [Layer guide](../../guide/src/frontend.md)
- [P. D. Welch, spectral estimation by segmentation, 1967](https://doi.org/10.1109/TAU.1967.1161901)

---

[← FFT](fft.md) · [Contents](../README.md) · [→ Polyphase filter bank](channelizer.md)
