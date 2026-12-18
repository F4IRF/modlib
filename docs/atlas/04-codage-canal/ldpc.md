[Contents](../README.md) · 4.06 · Channel coding

# LDPC · Parity constraints and iterative decoding

A sparse parity-check matrix H defines an LDPC code. Columns represent bits and each row imposes even parity on a small group of bits.

## Principle

Normalized min-sum decoding exchanges messages between variables and checks. For a given variable, the sign comes from multiplying the other signs and the magnitude from the minimum of the other reliabilities scaled by α.

> `H xᵀ = 0 mod 2    ·    |message to i| = α minⱼ≠ᵢ |LLRⱼ|`

![Each row of this small example requires the marked columns to XOR to zero.](../figures/ldpc.svg)

*Figure 4.06 — Each row of this small example requires the marked columns to XOR to zero.*

## Worked example

The first row covers indices 0, 1 and 3. With LLRs +4 and −2 for the first two variables and α = 0.8, the message to 3 is −1.6. It favors bit 1. The test matrix has four independent checks for seven bits.

## Implementation and limitations

The constructor takes the matrix and iteration limit. This small matrix illustrates the exchanges. A large code’s error rate depends on its structure, cycles and channel.

- [`Ldpc`](../../../modlib/src/fec/ldpc.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · LDPC](https://errorcorrectionzoo.org/c/ldpc)

---

[← Reed–Solomon](reed-solomon.md) · [Contents](../README.md) · [→ Single-bit correction by CRC syndrome](crc.md)
