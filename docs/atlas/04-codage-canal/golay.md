[Contents](../README.md) · 4.03 · Channel coding

# Binary Golay code and 24-bit extension

The binary Golay code carries twelve bits in a 23-bit word. Minimum distance seven allows unambiguous correction of every error of weight at most three.

## Principle

Each eleven-bit syndrome corresponds to a unique pattern of weight 0 to 3. Polynomial division by generator 0xAE3 gives the correction table index.

> `Σᵢ₌₀…₃ C(23,i) = 1 + 23 + 253 + 1771 = 2048 = 2¹¹`

![Triple errors occupy 1,771 of the 2,048 syndrome table entries.](../figures/golay.svg)

*Figure 4.03 — Triple errors occupy 1,771 of the 2,048 syndrome table entries.*

## Worked example

Data word `000000000000` produces an all-zero codeword. Flipping three positions gives a syndrome identifying exactly those three positions. The base code rate is 12/23 ≈ 52.2%.

## Implementation and limitations

In the 23-bit version every syndrome is assigned, so a four-bit error leads to miscorrection. `Golay::new(true)` adds overall parity to detect four-bit errors.

- [`Golay`](../../../modlib/src/fec/golay.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · Golay](https://errorcorrectionzoo.org/c/golay)

---

[← Hamming codes and SECDED parity](hamming.md) · [Contents](../README.md) · [→ Binary BCH](bch.md)
