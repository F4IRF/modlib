[Contents](../README.md) · 2.21 · Modulation

# Bell 202 · AFSK at 1,200 baud

Two audio tones carry binary symbols. In FM packet radio the FM discriminator first supplies audio to the AFSK detector.

## Principle

Label 1 selects 1,200 Hz and 0 selects 2,200 Hz. The receiver compares energies projected onto each tone’s sine and cosine basis to remove initial phase dependence.

> `T = 1/1200 s    ·    cycles per symbol = f T`

![Pattern 1, 0, 1, 0 alternates one full cycle with about 1.83 cycles per symbol.](../figures/bell-202.svg)

*Figure 2.21 — Pattern 1, 0, 1, 0 alternates one full cycle with about 1.83 cycles per symbol.*

## Worked example

At 48 kS/s a symbol spans 40 samples. The lower tone completes one cycle and the higher tone completes 11/6 cycles. The generator preserves phase between symbols.

## Implementation and limitations

Labels here represent line levels. For AX.25, apply NRZ-S decoding to the levels before removing HDLC stuffing bits.

- [`Afsk::BELL_202`](../../../modlib/src/digital/afsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [AFSK and Bell 202 tones](https://www.notblackmagic.com/bitsnpieces/afsk/)

---

[← GMSK](gmsk.md) · [Contents](../README.md) · [→ V.23](v23.md)
