[Contents](../README.md) · 2.30 · Modulation · Feature `fft`

# CSS · Chirp spread spectrum

A symbol selects a cyclic shift of a linear frequency sweep called a chirp. Multiplication by the conjugate reference chirp converts this shift into a tone.

## Principle

With N = 2^SF and one complex sample per chip, the reference is c[n] = exp(jπn(n/N−1)). The transmitter compensates shift k for phase at the origin. The tone appears in FFT bin k.

> `xₖ[n] conj(c[n]) = exp(j2πkn/N)    ·    T = N/B`

![A chirp shifted by 37 chips produces a single line at bin 37 after multiplication and FFT.](../figures/css.svg)

*Figure 2.30 — A chirp shifted by 37 chips produces a single line at bin 37 after multiplication and FFT.*

## Worked example

For SF = 7 and B = 125 kHz, N is 128 and T is 1.024 ms. Resolution is 976.5625 Hz per bin. The tone for k = 37 is at about 36.13 kHz.

## Implementation and limitations

The block requires `fft`, SF from 7 to 12, a sample rate equal to B and aligned boundaries. Packet synchronization and field coding are separate tasks.

- [`CssDemod`](../../../modlib/src/digital/css.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [L. Vangelista, frequency shift chirp modulation, 2017](https://doi.org/10.1109/LSP.2017.2762960)

---

[← Orthogonal MFSK](mfsk.md) · [Contents](../README.md) · [→ NRZ-L](../03-codage-ligne/nrz-l.md)
