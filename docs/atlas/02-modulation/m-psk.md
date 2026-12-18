[Contents](../README.md) · 2.12 · Modulation

# M-PSK · Uniform phase alphabet

Dividing the unit circle into M sectors increases bits per symbol. The radius stays fixed while angular margin decreases as M grows.

## Principle

The first point has zero phase. Labels follow Gray order around the circle. Neighbor distance is the chord length for angle 2π/M.

> `sₖ = exp(j2πk/M)    ·    d_min = 2 sin(π/M)`

![Eight 8-PSK points lie 45° apart and each carries three bits.](../figures/m-psk.svg)

*Figure 2.12 — Eight 8-PSK points lie 45° apart and each carries three bits.*

## Worked example

For M = 8 the minimum distance is 0.7654 and the boundary lies 22.5° from the ideal point. At 10 kbaud the raw rate reaches 30 kbit/s.

## Implementation and limitations

The constructor accepts powers of two from 2 through 1,024. The initial phase of `Psk(4)` differs from the QPSK preset. Align the reference before comparing decisions.

- [`Linear::Psk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← OQPSK](oqpsk.md) · [Contents](../README.md) · [→ DPSK](dpsk.md)
