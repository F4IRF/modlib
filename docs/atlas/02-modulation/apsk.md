[Contents](../README.md) · 2.16 · Modulation

# APSK · Multiple constellation rings

APSK combines phase and radius by arranging symbols on concentric rings. The radius ratio determines separation between rings.

## Principle

Ring i contains Nᵢ points at radius rᵢ with initial angle θᵢ. Global normalization preserves radius ratios and sets mean energy to one.

> `E = Σᵢ Nᵢ rᵢ² / Σᵢ Nᵢ    ·    sᵢₖ = rᵢ exp[j(θᵢ + 2πk/Nᵢ)] / √E`

![Four inner and twelve outer points form an example 16-APSK constellation.](../figures/apsk.svg)

*Figure 2.16 — Four inner and twelve outer points form an example 16-APSK constellation.*

## Worked example

For radii 1 and 3 and starting phases π/4 and π/12, E = 7. The normalized radii are 0.378 and 1.134. Each point carries four bits.

## Implementation and limitations

Pass the resulting table to `Linear::Custom`. Labels follow ring order and then counterclockwise angle. A standard with a different mapping requires an explicit permutation of points.

- [`Constellation::apsk`](../../../modlib/src/digital/constellation.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [ETSI EN 302 307, § 5.4.3, 16-APSK example](https://www.etsi.org/deliver/etsi_en/302300_302399/302307/01.02.01_60/en_302307v010201p.pdf#page=27)

---

[← Square QAM](qam.md) · [Contents](../README.md) · [→ Continuous-phase FSK](fsk.md)
