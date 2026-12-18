[Contents](../README.md) · 1.01 · Front end · Feature `io`

# CU8 · Unsigned 8-bit IQ

An unsigned converter puts the idle level at midscale. Recenter both components before computing magnitude to recover the trajectory in the complex plane.

## Principle

Read I first, then Q. Convert each byte to a type that can represent negative values before subtracting 128. One step equals 1/128 of full scale.

> `x = (I − 128)/128 + j (Q − 128)/128`

![Codes 0, 128 and 255 map to −1, 0 and 0.9921875.](../figures/cu8.svg)

*Figure 1.01 — Codes 0, 128 and 255 map to −1, 0 and 0.9921875.*

## Worked example

The hex pair `C0 40` represents 0.5 − 0.5j and has power 0.5. At 2 MS/s one second takes 4 MB. A file filled with `80 80` represents silence.

## Implementation and limitations

Reading the bytes as signed introduces a discontinuity near the idle level. Check the mean of each channel on a recording without a carrier before attributing a DC spike to the radio.

- [`IqFormat::Cu8`](../../../modlib/src/io.rs) · [Rust tests](../../../modlib/tests/iq.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ files and SigMF](https://pysdr.org/content/iq_files.html)

---

[Contents](../README.md) · [→ CS8](cs8.md)
