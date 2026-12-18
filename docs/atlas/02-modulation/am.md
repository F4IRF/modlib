[Contents](../README.md) · 2.01 · Modulation

# AM · Amplitude modulation with carrier

Carrier amplitude follows a real audio message m(t) bounded between −1 and +1. A constant component preserves the reference needed for envelope detection.

## Principle

With modulation depth μ between 0 and 1, the envelope stays nonnegative. At complex baseband, read the magnitude directly. The plot restores a carrier to show the oscillations.

> `s(t) = [1 + μ m(t)] cos(2πf₀t)`

![At μ = 0.6 the carrier peaks trace two symmetric envelopes.](../figures/am.svg)

*Figure 2.01 — At μ = 0.6 the carrier peaks trace two symmetric envelopes.*

## Worked example

A 1 kHz sinusoid modulates an illustrative 12 kHz carrier. The envelope extremes are 1.6 and 0.4. The ratio (1.6−0.4)/(1.6+0.4) recovers the depth of 0.6.

## Implementation and limitations

The receiver can track the carrier with a phase-locked loop or measure magnitude. It then blocks DC with a 10 Hz cutoff. Under overmodulation, an envelope detector loses sign changes.

- [`Analog::Am`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Complex envelope](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L25-27prelim.pdf#page=6)

---

[← Polyphase filter bank](../01-front-end/channelizer.md) · [Contents](../README.md) · [→ DSB-SC](dsb-sc.md)
