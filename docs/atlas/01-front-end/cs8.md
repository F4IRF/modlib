[Contents](../README.md) · 1.02 · Front end · Feature `io`

# CS8 · Signed 8-bit IQ

Read signed two’s complement samples in pairs. Preserving each sign distinguishes all four phase quadrants.

## Principle

For a raw byte u, its signed value s equals u below 128 and u − 256 at or above 128. Both components use the same divisor to set the reference level.

> `x = s(I)/128 + j s(Q)/128`

![In raw byte order the level jumps from the largest positive value to −1 between 0x7F and 0x80.](../figures/cs8.svg)

*Figure 1.02 — In raw byte order the level jumps from the largest positive value to −1 between 0x7F and 0x80.*

## Worked example

The bytes `40 C0` give +64 and −64, a phase of −45° and magnitude √0.5. The pair `00 00` gives exactly zero and `FF 00` gives −1/128.

## Implementation and limitations

Count occurrences of −128 and +127 on each channel to check for saturation. Reducing the gain after capture cannot recover clipped peaks.

- [`IqFormat::Cs8`](../../../modlib/src/io.rs) · [Rust tests](../../../modlib/tests/iq.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ files and SigMF](https://pysdr.org/content/iq_files.html)

---

[← CU8](cu8.md) · [Contents](../README.md) · [→ CS16](cs16.md)
