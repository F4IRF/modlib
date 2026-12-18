[Contents](../README.md) · 2.11 · Modulation

# OQPSK · Offset quadrature

Delaying Q by half a symbol prevents both components from switching simultaneously in the rectangular pulse model. This reduces envelope excursions after filtering.

## Principle

The Iₖ and Qₖ components take values ±1/√2. With pulse p and symbol period T, the receiver must realign the streams before reconstructing pairs.

> `z(t) = Σₖ [Iₖ p(t−kT) + j Qₖ p(t−kT−T/2)]`

![In the rectangular waveforms, Q transitions fall halfway between I boundaries.](../figures/oqpsk.svg)

*Figure 2.11 — In the rectangular waveforms, Q transitions fall halfway between I boundaries.*

## Worked example

At 12 kbaud and 96 kS/s, T spans eight samples. Q is delayed by four samples or about 41.67 µs. The raw rate remains 24 kbit/s.

## Implementation and limitations

The constructor requires even oversampling. Reading both channels simultaneously without delay compensation can pair components from neighboring symbols.

- [`Linear::Oqpsk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← QPSK](qpsk.md) · [Contents](../README.md) · [→ M-PSK](m-psk.md)
