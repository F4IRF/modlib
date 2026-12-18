[Contents](../README.md) · 2.14 · Modulation

# π/4-DQPSK · Offset differential quadrature

The four phase increments are odd multiples of π/4. Absolute symbols alternate between two QPSK sets offset by 45°.

## Principle

Bit pairs select rotations of +45°, +135°, −135° and −45° in Gray order 00, 01, 11, 10. Positions represent accumulated rotations.

> `φₖ = (φₖ₋₁ + Δφₖ) mod 2π    ·    Δφₖ ∈ {±π/4, ±3π/4}`

![Four 45° increments move from +1 to −1, alternating between the two sets.](../figures/pi4-dqpsk.svg)

*Figure 2.14 — Four 45° increments move from +1 to −1, alternating between the two sets.*

## Worked example

Starting at unity, 00, 00, 00, 00 gives phases 45°, 90°, 135° and 180°. At 18 kbaud the uncoded bit rate is 36 kbit/s.

## Implementation and limitations

Eight positions appear when superimposed over time, but only four transitions are possible per step. Carrier drift biases each increment.

- [`Linear::Pi4Dqpsk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← DPSK](dpsk.md) · [Contents](../README.md) · [→ Square QAM](qam.md)
