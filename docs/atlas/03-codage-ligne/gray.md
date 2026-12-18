[Contents](../README.md) · 3.08 · Line coding

# Reflected Gray code

Gray code arranges binary labels so adjacent positions differ by one bit. This limits the bit cost of a nearest-neighbor error.

## Principle

Combine each natural number k with a copy shifted one place to the right. Invert the mapping by cumulative XOR starting at the most significant bit.

> `g(k) = k ⊕ (k >> 1)    ·    Hamming distance(g(k),g(k+1)) = 1`

![Going from position 3 to 4 changes three natural binary bits and only one Gray bit.](../figures/gray.svg)

*Figure 3.08 — Going from position 3 to 4 changes three natural binary bits and only one Gray bit.*

## Worked example

For k = 3, 011 ⊕ 001 gives 010. For k = 4, 100 ⊕ 010 gives 110. Only the high bit changes. The first and last words in this table are also neighbors.

## Implementation and limitations

The code provides no error correction. Check the protocol’s mapping. The module’s DMR and DVB-S2 permutations use specific orders.

- [`Gray`](../../../modlib/src/line/gray.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← Differential coding modulo M](differentiel.md) · [Contents](../README.md) · [→ ITA2](ita2.md)
