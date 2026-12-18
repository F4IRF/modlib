[Contents](../README.md) · 3.04 · Line coding

# IEEE 802.3 Manchester · Rising edge for one

Manchester coding requires a transition halfway through each bit. Under IEEE 802.3 a rising edge means 1 and a falling edge means 0.

## Principle

Each cell contains two complementary half-cell levels. Every complete word therefore has equal high and low durations regardless of its bit distribution.

> `(b = 1) → 01    ·    (b = 0) → 10    ·    half-cell duration = T/2`

![The direction of each mid-cell edge recovers the bit shown above it.](../figures/manchester-ieee.svg)

*Figure 3.04 — The direction of each mid-cell edge recovers the bit shown above it.*

## Worked example

Bits 1011 produce 01 10 01 01. At 10 Mbit/s each cell lasts 100 ns and each half-cell 50 ns. The eight bits shown require sixteen level decisions.

## Implementation and limitations

Pairs 00 and 11 violate the rule. The receiver emits `None` to preserve bit position and increments `violations()`. A trailing unpaired half-bit is reported by `finish()`.

- [`Manchester::Ieee8023`](../../../modlib/src/line/manchester.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [University of Southampton, EL336 · Line coding and Ethernet](https://www.southampton.ac.uk/~sqc/EL336/CNL-3.pdf)

---

[← NRZ-S](nrz-s.md) · [Contents](../README.md) · [→ Thomas Manchester](manchester-thomas.md)
