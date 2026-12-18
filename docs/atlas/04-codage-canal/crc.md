[Contents](../README.md) · 4.07 · Channel coding

# Single-bit correction by CRC syndrome

A fixed-length linear CRC can identify an isolated inversion when each position has a distinct syndrome. The receiver compares the observed remainder with precomputed single-error remainders.

## Principle

Read word y most significant bit first. For zero-based position i, the error is the monomial of degree n−1−i. Use zero initialization and no final XOR.

> `s = y(x) mod g(x)    ·    sᵢ = x^(n−1−i) mod g(x)`

![With g = x³+x+1, the seven single errors of a seven-bit word have distinct syndromes.](../figures/crc.svg)

*Figure 4.07 — With g = x³+x+1, the seven single errors of a seven-bit word have distinct syndromes.*

## Worked example

For the illustrative `Crc::new(7, 0b1011)`, syndromes for positions 0 through 6 are 101, 111, 110, 011, 100, 010 and 001. Syndrome 011 identifies index 3 under the single-error assumption.

## Implementation and limitations

The ADS-B profile uses 112 bits and full generator 0x1FFF409. Parity must be direct. Multiple errors can mimic a single error. The decoder rejects unmatched or ambiguous syndromes.

- [`fec::Crc`](../../../modlib/src/fec/crc.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · CRC](https://errorcorrectionzoo.org/c/crc) · [J. Sun, The 1090 Megahertz Riddle · ADS-B Basics](https://mode-s.org/1090mhz/content/ads-b/1-basics.html)

---

[← LDPC](ldpc.md) · [Contents](../README.md) · [→ Fixed-length frames](../05-trames/fixe.md)
