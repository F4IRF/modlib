[Contents](../README.md) · 1.26 · Front end · Feature `fft`

# Polyphase filter bank

To extract regularly spaced channels, share a prototype filter across M polyphase branches. A Fourier transform then separates and centers each band.

## Principle

Each group of M IQ samples produces one complex sample per channel. Index k denotes frequency modulo Fs in natural FFT order. Enable the bank with the `fft` feature.

> `fₖ = k Fs/M mod Fs    ·    per-channel rate = Fs/M`

![Four adjacent responses cross at half amplitude at channel boundaries.](../figures/channelizer.svg)

*Figure 1.26 — Four adjacent responses cross at half amplitude at channel boundaries.*

## Worked example

For Fs = 192 kHz and M = 8, centers are 24 kHz apart. Channel 7 corresponds to −24 kHz. Channel 0 has edges at ±12 kHz. The plot shows four of the eight channels.

## Implementation and limitations

The Blackman prototype has a finite transition width. More taps per channel improve separation and increase delay. Allow a guard band for signals near the edges.

- [`Channelizer`](../../../modlib/src/dsp/channelizer.rs) · [Rust tests](../../../modlib/tests/spectrum.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Digital filters](https://pysdr.org/content/filters.html)

---

[← Welch power spectral density](spectrum.md) · [Contents](../README.md) · [→ AM](../02-modulation/am.md)
