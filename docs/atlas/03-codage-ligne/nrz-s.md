[Contents](../README.md) · 3.03 · Line coding

# NRZ-S · Transition on zero

NRZ-S, the NRZI variant used here for AX.25, maps zero to a transition. One preserves the previous level.

## Principle

The output is one if the levels match. Complementing XOR implements this convention. Apply the rule in transmission order.

> `bₖ = 1 ⊕ lₖ ⊕ lₖ₋₁    ·    lₖ = lₖ₋₁ ⊕ (1−bₖ)`

![The initial low level stays unchanged for the first 1 and flips on the following zero.](../figures/nrz-s.svg)

*Figure 3.03 — The initial low level stays unchanged for the first 1 and flips on the following zero.*

## Worked example

From level zero, 10110010 in transmission order gives 01110110. For HDLC flag 01111110 the two zeros flip the signal at the ends, yielding 11111110.

## Implementation and limitations

Remove stuffing bits after line decoding. Equipment may use different NRZI terminology. Verify the rule with the known flag.

- [`Nrzi::space`](../../../modlib/src/line/nrzi.rs) · [Rust tests](../../../modlib/tests/line_links.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [TAPR, AX.25 v2.2, Chapter 3](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf)

---

[← NRZ-M](nrz-m.md) · [Contents](../README.md) · [→ IEEE 802.3 Manchester](manchester-ieee.md)
