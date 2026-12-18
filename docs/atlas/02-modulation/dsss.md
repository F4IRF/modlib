[Contents](../README.md) · 2.27 · Modulation

# DSSS · Direct-sequence spread spectrum

A known sequence of N bipolar elements called chips multiplies each complex point. The receiver correlates the signal with an aligned copy of the sequence.

## Principle

Each coefficient cᵢ is +1 or −1. Since cᵢ² = 1, normalized correlation recovers symbol s exactly in the absence of interference. An orthogonal code yields zero.

> `xᵢ = s cᵢ    ·    ŝ = (1/N) Σᵢ cᵢ xᵢ`

![The normalized self-product accumulates to one while the product with an orthogonal code returns to zero.](../figures/dsss.svg)

*Figure 2.27 — The normalized self-product accumulates to one while the product with an orthogonal code returns to zero.*

## Worked example

For c = [1, 1, −1, −1] and d = [1, −1, 1, −1], the dot product is 0. At 4 Mchip/s the four chips occupy 1 µs. Interference following d cancels at the ideal decision instant.

## Implementation and limitations

`DsssDespreader` expects one sample per chip and a known sequence start. Timing offsets or rotation over the symbol degrade correlation.

- [`DsssSpreader`](../../../modlib/src/digital/dsss.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [Carnegie Mellon University, Direct Sequence Spread Spectrum](https://www.cs.cmu.edu/~prs/wirelessS24/handouts/L6-Phy.pdf#page=5)

---

[← PWM](pwm.md) · [Contents](../README.md) · [→ OFDM](ofdm.md)
