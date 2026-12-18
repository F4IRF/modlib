[Contents](../README.md) · 1.24 · Front end · Feature `fft`

# FFT · Discrete Fourier analysis

The discrete Fourier transform projects an IQ block onto N complex exponentials. The FFT speeds up this computation. Enable the `fft` feature.

## Principle

The forward transform is unnormalized. Indices run from 0 to N−1. Above half the sample rate, subtract N from the index to read signed frequency in multiples of Fs/N.

> `X[k] = Σ x[n] exp(−j2πkn/N),  n = 0 … N−1`

![In natural output order, +2 kHz and −1 kHz occupy bins 2 and 7.](../figures/fft.svg)

*Figure 1.24 — In natural output order, +2 kHz and −1 kHz occupy bins 2 and 7.*

## Worked example

For N = 8 at 8 kS/s, spacing is 1 kHz. Two exponentials with amplitudes 1 and 0.5 at these frequencies give magnitudes 8 and 4. Mean power is (8²+4²)/8² = 1.25.

## Implementation and limitations

A tone between bins spreads its energy across them. Window the data before transforming to limit sidelobes. Bin spacing alone does not determine effective resolution.

- [`Fft`](../../../modlib/src/dsp/fft.rs) · [Rust tests](../../../modlib/tests/spectrum.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Frequency domain](https://pysdr.org/content/frequency_domain.html)

---

[← Hilbert transform and analytic signals](hilbert.md) · [Contents](../README.md) · [→ Welch power spectral density](spectrum.md)
