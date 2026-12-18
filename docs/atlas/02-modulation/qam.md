[Contents](../README.md) · 2.15 · Modulation

# Square QAM · Two amplitude axes

Quadrature amplitude modulation combines two independent real alphabets. The high bits select I and the remaining bits select Q.

## Principle

For 16-QAM each axis uses −3, −1, +1 and +3 with Gray labels 00, 01, 11 and 10. For equiprobable symbols, each axis has mean energy 5 before normalization.

> `s = (I+jQ)/√10    ·    d_min = 2/√10`

![The sixteen points form a regular grid normalized to unit mean energy.](../figures/qam.svg)

*Figure 2.15 — The sixteen points form a regular grid normalized to unit mean energy.*

## Worked example

Label 0011 pairs I = −3 with Q = +1. The normalized point is about −0.949 + 0.316j. The raw rate reaches 40 kbit/s at 10 kbaud.

## Implementation and limitations

The corners have power 1.8 and the four central points have power 0.2. Compression at high amplitude or an inaccurate gain estimate shifts the effective decision boundaries.

- [`Constellation::qam`](../../../modlib/src/digital/constellation.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← π/4-DQPSK](pi4-dqpsk.md) · [Contents](../README.md) · [→ APSK](apsk.md)
