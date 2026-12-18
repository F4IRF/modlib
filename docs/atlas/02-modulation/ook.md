[Contents](../README.md) · 2.23 · Modulation

# OOK · Carrier on or off

Carrier absence represents zero and presence represents one. With known timing, IQ magnitude suffices for noncoherent reception.

## Principle

The receiver averages the envelope over N samples. For ideal levels 0 and 1, the midpoint separates the two classes. A constant phase does not affect the average.

> `Aₖ = (1/N) Σᵣ |x[kN+r]|    ·    nominal threshold = 0.5`

![Cell averages follow 1, 0, 1, 1, 0, 0, 1 on either side of the threshold.](../figures/ook.svg)

*Figure 2.23 — Cell averages follow 1, 0, 1, 1, 0, 0, 1 on either side of the threshold.*

## Worked example

At 2 kbaud and 32 kS/s each cell contains 16 samples. If the first eight have magnitude 0.8 and the next eight 0.6, the mean is 0.7 and the receiver selects 1.

## Implementation and limitations

Noise raises the envelope even during silence. Adaptive estimation requires regular returns to the high level. Avoid normalizing the gain separately for each symbol.

- [`Pulse::Ook`](../../../modlib/src/digital/pulse.rs) · [Rust tests](../../../modlib/tests/pulses.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← V.23](v23.md) · [Contents](../README.md) · [→ ASK](ask.md)
