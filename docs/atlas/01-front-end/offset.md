[Contents](../README.md) · 1.07 · Front end

# Offset tuning and LO leakage rejection

Receiver local oscillator leakage can obscure a signal at the capture center. Tuning the hardware off center separates the two before digital filtering.

## Principle

Place the desired RF signal at offset Δ in the IQ bandwidth. After mixing, the channel is centered and leakage lies at −Δ. Low-pass filtering precedes rate reduction.

> `Δ = f_radio − f_LO    ·    f_leak = −Δ`

![The channel moves from +288 kHz to DC and the leakage falls outside the ±24 kHz passband.](../figures/offset.svg)

*Figure 1.07 — The channel moves from +288 kHz to DC and the leakage falls outside the ±24 kHz passband.*

## Worked example

For a 100 MHz signal, 4,607,999 S/s input and 48 kS/s output, `pluto` proposes a 99,712,000 Hz LO. Calculating the plan leaves the hardware settings unchanged.

## Implementation and limitations

Allow room for the filter transition and adjacent channels. At the end of a capture, `finish` pads the filter and returns the last time-aligned samples.

- [`OffsetChannel`](../../../modlib/src/dsp/offset.rs) · [Rust tests](../../../modlib/tests/offset_channel.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← Complex mixing and frequency translation](mixer.md) · [Contents](../README.md) · [→ DC rejection](dc.md)
