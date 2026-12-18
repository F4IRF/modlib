[Contents](../README.md) · 2.13 · Modulation

# DPSK · Information in phase differences

Each symbol commands a rotation relative to the preceding state. A rotation shared by two successive observations cancels from the differential product.

## Principle

The transmitter starts at s₋₁ = 1 and multiplies its reference by PSK point aₖ. At the receiver, the conjugate of the preceding point supplies a local reference.

> `sₖ = sₖ₋₁ aₖ    ·    dₖ = rₖ conj(rₖ₋₁)`

![Two absolute phase sequences offset by 60° produce identical increments between neighbors.](../figures/dpsk.svg)

*Figure 2.13 — Two absolute phase sequences offset by 60° produce identical increments between neighbors.*

## Worked example

For rotations of +90°, 0°, −90° and +180°, cumulative phase moves from 0° through 90°, 90°, 0° and 180°. With a 60° origin it ends at 240°.

## Implementation and limitations

Include a reference symbol at startup if initial phase is unknown. One observation error affects two consecutive differences. The modem already computes the phase difference.

- [`Linear::Dpsk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← M-PSK](m-psk.md) · [Contents](../README.md) · [→ π/4-DQPSK](pi4-dqpsk.md)
