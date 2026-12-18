[Contents](../README.md) · 3.01 · Line coding

# NRZ-L · One level per bit

The line level represents the bit directly for its entire duration. Repeated bits form a plateau without a mandatory return to zero.

## Principle

Parameter p sets polarity. XOR, denoted by ⊕, is its own inverse. The same block can encode and decode binary levels.

> `lₖ = bₖ ⊕ p    ·    bₖ = lₖ ⊕ p`

![Opposite polarities carry the same byte 10110010.](../figures/nrz-l.svg)

*Figure 3.01 — Opposite polarities carry the same byte 10110010.*

## Worked example

With p = 0 the result is 10110010. With p = 1 it is 01001101. Comparing the first stream against the known preamble 1011 gives zero or four mismatches under the two polarity hypotheses.

## Implementation and limitations

`Polarity::detect` requires an aligned reference and an unambiguous decision. A long run of constant levels provides no timing reference for clock recovery.

- [`Nrz::Normal`](../../../modlib/src/line/polarity.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [University of Southampton, EL336 · Line coding and Ethernet](https://www.southampton.ac.uk/~sqc/EL336/CNL-3.pdf)

---

[← CSS](../02-modulation/css.md) · [Contents](../README.md) · [→ NRZ-M](nrz-m.md)
