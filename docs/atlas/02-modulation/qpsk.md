[Contents](../README.md) · 2.10 · Modulation

# QPSK · Four quadrature phases

Two bits select a quadrant in the IQ plane. An initial π/4 offset places the points equally far from both decision axes.

## Principle

Number the four geometric positions k counterclockwise. Gray coding assigns 00, 01, 11 and 10 in sequence so that neighbors differ by one bit.

> `sₖ = exp[j(π/4 + kπ/2)]    ·    Rb = 2 Rs`

![Each coordinate has magnitude 1/√2 and adjacent labels differ by just one bit.](../figures/qpsk.svg)

*Figure 2.10 — Each coordinate has magnitude 1/√2 and adjacent labels differ by just one bit.*

## Worked example

At 18 kbaud the raw rate is 36 kbit/s. A 72 kS/s stream gives four samples per symbol. Label 11 selects (−0.707, −0.707).

## Implementation and limitations

Align the matched root-raised-cosine filters. A 90° rotation preserves the point cloud but changes the labels. Check the preamble.

- [`Linear::Qpsk`](../../../modlib/src/digital/linear.rs) · [Rust tests](../../../modlib/tests/linear.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← BPSK](bpsk.md) · [Contents](../README.md) · [→ OQPSK](oqpsk.md)
