[Contents](../README.md) · 4.05 · Channel coding

# Reed–Solomon · Errors and erasures

A Reed–Solomon code operates on finite-field symbols. In the DVB profile each symbol is a byte. Several damaged bits within one byte count as one error.

## Principle

Minimum distance is n−k+1. An unknown error requires finding both its position and value. For an erasure, the decoder already knows the position. Let e and s denote their respective counts.

> `2e + s ≤ n−k    ·    for RS(204,188), n−k = 16`

![The correction boundary connects eight unknown errors to sixteen known erasures.](../figures/reed-solomon.svg)

*Figure 4.05 — The correction boundary connects eight unknown errors to sixteen known erasures.*

## Worked example

Five erroneous bytes and six other bytes marked erased cost 2×5+6 = 16. One extra erasure exceeds the guarantee. The 188 data bytes represent 92.16% of the transmitted word.

## Implementation and limitations

Pass distinct positions within the shortened word to `correct_erasures`. Discard the modified buffer on failure. Beyond the bound, the decoder may select another valid word.

- [`ReedSolomon::dvb`](../../../modlib/src/fec/reed_solomon.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · Reed–Solomon](https://errorcorrectionzoo.org/c/reed_solomon)

---

[← Binary BCH](bch.md) · [Contents](../README.md) · [→ LDPC](ldpc.md)
