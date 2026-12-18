[Contents](../README.md) · 3.07 · Line coding

# Differential coding modulo M

When the phase origin is uncertain, differences between successive position indices can carry information. A fixed rotation by a whole number of positions cancels on subtraction.

## Principle

Indices p identify geometric positions on a circle of size M. A full turn equals zero in modular arithmetic. Wrap negative integers into the range 0 to M−1.

> `pₖ = (pₖ₋₁ + dₖ) mod M    ·    dₖ = (pₖ − pₖ₋₁) mod M`

![On an eight-position circle, moving from 7 to 0 advances one step and returning from 0 to 7 moves back one.](../figures/differentiel.svg)

*Figure 3.07 — On an eight-position circle, moving from 7 to 0 advances one step and returning from 0 to 7 moves back one.*

## Worked example

For M = 8 and reference 7, observations 0, 7, 2 yield 1, 7, 3. The last subtraction gives −5, equivalent to +3 modulo 8.

## Implementation and limitations

First convert Gray labels to physical positions. The library’s DPSK modems already compute increments. Applying this block again would alter the message.

- [`Differential::new`](../../../modlib/src/line/differential.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← Differential Manchester](manchester-diff.md) · [Contents](../README.md) · [→ Reflected Gray code](gray.md)
