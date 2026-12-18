[Contents](../README.md) · 3.06 · Line coding

# Differential Manchester · Start-of-cell transition

Each cell has a mandatory midpoint transition. An additional transition at the start means zero. Continuity with the preceding cell means one.

## Principle

Let p be the last level of the previous cell. The first level u depends on the bit and the second v is its complement. The decoder keeps v as the next reference.

> `u = p ⊕ (1−b)    ·    v = 1−u    ·    b = v ⊕ p`

![Boundary changes carry data while midpoint edges provide timing.](../figures/manchester-diff.svg)

*Figure 3.06 — Boundary changes carry data while midpoint edges provide timing.*

## Worked example

From reference 0, sequence 1011 gives 01 01 10 01. The first two identical pairs represent different bits because their preceding levels differ.

## Implementation and limitations

Inverting the stream and its reference preserves the bits. Even after an invalid pair, the receiver stores the final observed level. An error in this level may affect the next cell.

- [`Manchester::Differential`](../../../modlib/src/line/manchester.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [University of Southampton, EL336 · Line coding and Ethernet](https://www.southampton.ac.uk/~sqc/EL336/CNL-3.pdf)

---

[← Thomas Manchester](manchester-thomas.md) · [Contents](../README.md) · [→ Differential coding modulo M](differentiel.md)
