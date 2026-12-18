[Contents](../README.md) · 1.23 · Front end

# Hilbert transform and analytic signals

The Hilbert transform produces a quadrature component from a real input. Their complex sum favors positive frequencies.

## Principle

The ideal impulse response equals 2/(πn) at odd indices and zero at even indices. The filter truncates it with a Blackman window and delays the real channel by D = (N−1)/2 samples.

> `z[n] = x[n−D] + j (h ∗ x)[n]`

![A cosine and its sine quadrature form a positive-frequency complex exponential.](../figures/hilbert.svg)

*Figure 1.23 — A cosine and its sine quadrature form a positive-frequency complex exponential.*

## Worked example

At N = 63 and Fs = 48 kHz, both channels have a 31-sample delay, about 646 µs. A quarter period of the illustrated 3 kHz tone spans four samples.

## Implementation and limitations

The plot shows the ideal steady state after alignment. Image rejection degrades near DC and Nyquist. Exclude the initial transient when measuring rejection.

- [`Hilbert`](../../../modlib/src/dsp/hilbert.rs) · [Rust tests](../../../modlib/tests/filters.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← Polyphase resampling](resample.md) · [Contents](../README.md) · [→ FFT](fft.md)
