[Contents](../README.md) · 3.05 · Line coding

# Thomas Manchester · Falling edge for one

The G. E. Thomas convention assigns a falling edge to bit 1 and a rising edge to bit 0. The central transition supplies the clock reference.

## Principle

If both levels are complementary, the first directly gives the bit. Inverting both half-cell levels interchanges Thomas and IEEE 802.3 interpretations.

> `(b = 1) → 10    ·    (b = 0) → 01    ·    b = first valid level`

![The first four cells give pairs 10, 01, 10 and 10.](../figures/manchester-thomas.svg)

*Figure 3.05 — The first four cells give pairs 10, 01, 10 and 10.*

## Worked example

Word 1011 occupies eight half-cells. IEEE decoding of the same signal gives 0100. Both interpretations pass the mid-cell transition check.

## Implementation and limitations

Counting violations therefore cannot distinguish conventions. Use an unambiguous sync word to identify polarity and retain the last half-cell across fragmented reads.

- [`Manchester::Thomas`](../../../modlib/src/line/manchester.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [University of Southampton, EL336 · Line coding and Ethernet](https://www.southampton.ac.uk/~sqc/EL336/CNL-3.pdf)

---

[← IEEE 802.3 Manchester](manchester-ieee.md) · [Contents](../README.md) · [→ Differential Manchester](manchester-diff.md)
