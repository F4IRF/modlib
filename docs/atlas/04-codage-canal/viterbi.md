[Contents](../README.md) · 4.01 · Channel coding

# Convolutional coding and Viterbi decoding

A convolutional encoder combines the current bit with K−1 memory bits. A trellis represents all allowed paths. Viterbi selects a consistent sequence by accumulating transition costs.

## Principle

For each state s retain the lowest cost from a predecessor p. For hard decisions, branch cost d is the Hamming distance between received bits and branch output. LLRs allow weighted mismatches.

> `Cₖ(s) = minₚ [Cₖ₋₁(p) + d(rₖ, output(p,s))]    ·    states = 2^(K−1)`

![A two-state trellis shows the path for 1, 0, 1, 0 starting from state zero.](../figures/viterbi.svg)

*Figure 4.01 — A two-state trellis shows the path for 1, 0, 1, 0 starting from state zero.*

## Worked example

With K = 2 and binary masks 11 and 10 in `ConvCode::new`, output is (bit ⊕ previous bit, bit). Pairs 11, 10, 11, 10 describe the illustrated path. Replacing the third with 01 costs one mismatch on this path.

## Implementation and limitations

The DVB profile uses K = 7 and 64 states. Set traceback depth according to acceptable latency. Use `finish_terminated` for zero termination if the transmitter flushed its memory.

- [`Viterbi`](../../../modlib/src/fec/viterbi.rs) · [Rust tests](../../../modlib/tests/fec.rs) · [Layer guide](../../guide/src/codage-canal.md)
- [Error Correction Zoo · Convolutional codes](https://errorcorrectionzoo.org/c/convolutional) · [G. D. Forney, the Viterbi algorithm, 1973](https://doi.org/10.1109/PROC.1973.9030)

---

[← PSK31 Varicode](../03-codage-ligne/varicode.md) · [Contents](../README.md) · [→ Hamming codes and SECDED parity](hamming.md)
