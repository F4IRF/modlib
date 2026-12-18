[Contents](../README.md) · 2.05 · Modulation

# CW · Keyed carrier and audio beat

In CW telegraphy, carrier on and off times convey information. After centering, a beat oscillator makes the pulses audible.

## Principle

The receiver limits the complex bandwidth with filter h, then multiplies by a reference at pitch fp. The real part gives the audio. The transmitter clamps its keying input to the range 0 to 1.

> `y(t) = Re{(h ∗ x)(t) exp(j2πfₚt)}`

![Short and long key presses produce 700 Hz tone bursts.](../figures/cw.svg)

*Figure 2.05 — Short and long key presses produce 700 Hz tone bursts.*

## Worked example

With a centered carrier and fp = 700 Hz, a 10 ms pulse spans seven cycles and a 30 ms pulse spans twenty-one. The ideal plot omits filter transients.

## Implementation and limitations

A narrow bandwidth suppresses adjacent stations but lengthens the edge response. The block delivers audio. Segmenting the elements and decoding Morse require further processing.

- [`Analog::Cw`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← LSB](lsb.md) · [Contents](../README.md) · [→ PM](pm.md)
