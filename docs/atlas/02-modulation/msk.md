[Contents](../README.md) · 2.18 · Modulation

# MSK · Minimum shift keying

MSK is binary continuous-phase modulation with index 1/2. Over one symbol the centered signal advances or retreats by a quarter turn.

## Principle

The tones lie at ±Rs/4. With rectangular frequency commands, phase changes linearly within each symbol and stays continuous at bit transitions.

> `Δφ = 2π f T = ±π/2    ·    T = 1/Rs`

![Phase slope changes sign with the bits while the trajectory stays continuous.](../figures/msk.svg)

*Figure 2.18 — Phase slope changes sign with the bits while the trajectory stays continuous.*

## Worked example

At 9,600 baud the tones are at ±2,400 Hz. From zero phase, bits 1, 1, 0, 1, 0, 0 yield π/2, π, π/2, π, π/2 and zero.

## Implementation and limitations

The discriminator expects centered IQ. The alternative `coherent_msk` receiver combines staggered half-sines and assumes carrier phase has already been corrected.

- [`Cpfsk::msk`](../../../modlib/src/digital/cpfsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← Continuous-phase FSK](fsk.md) · [Contents](../README.md) · [→ GFSK](gfsk.md)
