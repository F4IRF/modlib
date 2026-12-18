[Contents](../README.md) · 3.02 · Line coding

# NRZ-M · Transition on one

A mark, or bit 1, triggers a transition. A zero leaves the line unchanged. The receiver compares successive levels.

## Principle

Addition modulo two measures the level change. The initial parameter gives the state immediately before the first observed symbol.

> `lₖ = lₖ₋₁ ⊕ bₖ    ·    bₖ = lₖ ⊕ lₖ₋₁`

![The four ones in 10110010 cause four transitions including the one from the initial reference.](../figures/nrz-m.svg)

*Figure 3.02 — The four ones in 10110010 cause four transitions including the one from the initial reference.*

## Worked example

Starting low, the encoder produces 11011100. The first two levels match because the second bit is zero. Inverting both levels in a comparison preserves the decision.

## Implementation and limitations

One isolated level error corrupts two successive comparisons. Keep the final level between input blocks and reset only when starting an independent stream.

- [`Nrzi::mark`](../../../modlib/src/line/nrzi.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [University of Southampton, EL336 · Line coding and Ethernet](https://www.southampton.ac.uk/~sqc/EL336/CNL-3.pdf)

---

[← NRZ-L](nrz-l.md) · [Contents](../README.md) · [→ NRZ-S](nrz-s.md)
