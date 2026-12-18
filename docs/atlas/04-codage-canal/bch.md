[Contents](../README.md) · 4.04 · Channel coding

# Binary BCH · Roots and double-error correction

A BCH code chooses consecutive roots of its generator polynomial in a finite field. To correct t errors, the narrow-sense primitive profile includes roots α through α^(2t).

## Principle

With binary coefficients, squaring a root gives another root. In GF(32), doubling exponents modulo 31 produces two distinct families for the four required roots at t = 2.

> `Sᵢ = y(αⁱ), i = 1 … 4    ·    minimum distance ≥ 2t+1 = 5`

![Exponents 1 and 3 generate two five-root cycles by doubling modulo 31.](../figures/bch.svg)

*Figure 4.04 — Exponents 1 and 3 generate two five-root cycles by doubling modulo 31.*

## Worked example

Cycles {1, 2, 4, 8, 16} and {3, 6, 12, 24, 17} give a degree-ten generator, 0x769. Of 31 bits, 21 carry data. Syndromes locate up to two errors.

## Implementation and limitations

The profile uses field polynomial 0x25. Calling `extended()` increases length to 32 to detect three errors. Distinguish the polynomial defining the field from the code generator.

- [`Bch::bch_31_21`](../../../modlib/src/fec/bch.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · BCH](https://errorcorrectionzoo.org/c/bch)

---

[← Binary Golay code and 24-bit extension](golay.md) · [Contents](../README.md) · [→ Reed–Solomon](reed-solomon.md)
