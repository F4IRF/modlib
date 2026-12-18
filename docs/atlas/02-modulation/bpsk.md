[Contents](../README.md) · 2.09 · Modulation

# BPSK · Two antipodal phases

One bit selects one of two opposite points on the real axis. With known carrier phase, the real component suffices for a decision.

## Principle

At unit symbol energy, 0 maps to +1 and 1 to −1. In complex Gaussian noise with total variance N₀ and equally likely bits, the log-likelihood ratio also measures confidence.

> `s(b) = 1−2b    ·    L = ln[P(0|r)/P(1|r)] = 4 Re(r)/N₀`

![The I = 0 boundary separates the symbols. The received point lies on the bit-zero side.](../figures/bpsk.svg)

*Figure 2.09 — The I = 0 boundary separates the symbols. The received point lies on the bit-zero side.*

## Worked example

For r = 0.6 + 0.2j and N₀ = 0.4, the LLR is +6. The imaginary component adds the same squared distance to both hypotheses and cancels in their difference.

## Implementation and limitations

A rotation by π swaps all labels. Resolve this ambiguity with a known sequence before sending soft bits to the channel decoder.

- [`Linear::Bpsk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← WBFM](wbfm.md) · [Contents](../README.md) · [→ QPSK](qpsk.md)
