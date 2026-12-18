[Contents](../README.md) · 2.17 · Modulation

# Continuous-phase FSK · Discrete tones

Each label selects one of M frequencies centered around zero. An accumulator integrates the frequency command and preserves phase between symbols.

## Principle

Index h sets adjacent tone spacing in multiples of the symbol rate Rs. A discriminator estimates frequency and chooses the nearest level.

> `fₖ = (2k − M + 1) h Rs/2    ·    0 ≤ k < M`

![At 4,800 baud, 4-FSK visits four levels spaced 1,200 Hz apart.](../figures/fsk.svg)

*Figure 2.17 — At 4,800 baud, 4-FSK visits four levels spaced 1,200 Hz apart.*

## Worked example

With M = 4 and h = 0.25, the tones are −1,800, −600, +600 and +1,800 Hz. At 48 kS/s each rectangular command lasts ten samples.

## Implementation and limitations

The block accepts 2 to 256 levels. With root-raised-cosine shaping, leave room for transient overshoot. Labels increase with frequency.

- [`Cpfsk::new`](../../../modlib/src/digital/cpfsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← APSK](apsk.md) · [Contents](../README.md) · [→ MSK](msk.md)
