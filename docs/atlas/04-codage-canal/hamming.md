[Contents](../README.md) · 4.02 · Channel coding

# Hamming codes and SECDED parity

A Hamming code assigns each bit a distinct nonzero check column. When one bit changes, its column matches the syndrome exactly.

## Principle

Matrix H has r rows. Check received word y over the binary field. For the full code n = 2ʳ−1 and k = n−r. The library places data before check bits.

> `s = H yᵀ mod 2    ·    one error at i gives s = H[:,i]`

![The seven columns represent 3, 5, 6, 7, 1, 2 and 4 with the low bit at the top.](../figures/hamming.svg)

*Figure 4.02 — The seven columns represent 3, 5, 6, 7, 1, 2 and 4 with the low bit at the top.*

## Worked example

For data 1011, XOR of active columns gives 3 ⊕ 6 ⊕ 7 = 2, hence parity 010. Flipping the second bit of 1011010 yields 1111010 with syndrome 5. The column of value 5 identifies the second position.

## Implementation and limitations

With `Hamming::new(8, 4, true)`, overall parity adds double-error detection to single-error correction. A triple error may mimic a single error.

- [`Hamming`](../../../modlib/src/fec/hamming.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · Hamming](https://errorcorrectionzoo.org/c/hamming)

---

[← Convolutional coding and Viterbi decoding](viterbi.md) · [Contents](../README.md) · [→ Binary Golay code and 24-bit extension](golay.md)
