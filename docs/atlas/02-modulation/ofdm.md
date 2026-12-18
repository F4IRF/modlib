[Contents](../README.md) · 2.28 · Modulation · Feature `fft`

# OFDM · Orthogonal subcarriers and cyclic prefix

OFDM transmits several complex symbols simultaneously. Over the useful duration Tu, adjacent subcarriers are spaced exactly 1/Tu apart.

## Principle

A unitary inverse transform combines all N bins including pilots. Copy the last P samples to the front. The receiver removes the prefix, computes the FFT and uses known pilots to estimate the channel.

> `x[n] = (1/√N) Σₖ X[k] exp(j2πkn/N)    ·    Δf = Fs/N`

![The guard interval repeats the final four samples of the useful block.](../figures/ofdm.svg)

*Figure 2.28 — The guard interval repeats the final four samples of the useful block.*

## Worked example

With N = 16, P = 4 and Fs = 160 kS/s, spacing is 10 kHz and the complete block lasts 125 µs. Four pilots leave twelve QPSK symbols, or 24 raw bits per block.

## Implementation and limitations

The prefix must cover channel memory with a properly placed receive window. Uncorrected frequency offset mixes subcarriers. Enable `fft` and check synchronization.

- [`Ofdm`](../../../modlib/src/digital/ofdm.rs) · [Rust tests](../../../modlib/tests/ofdm.rs) · [Layer guide](../../guide/src/modulation.md)
- [T. Schmidl and D. Cox, OFDM synchronization, 1997](https://doi.org/10.1109/26.650240)

---

[← DSSS](dsss.md) · [Contents](../README.md) · [→ Orthogonal MFSK](mfsk.md)
