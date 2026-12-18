[Contents](../README.md) · 5.01 · Framing

# Fixed-length frames

A sync word marks the start of a block of known payload size. The receiver can predict the next start without interpreting the frame contents.

## Principle

For a marker of m bits, payload of L bits and CRC of c bits, the period below assumes contiguous frames. Accept a marker when its Hamming distance from the reference does not exceed the configured threshold.

> `P = m + L + c    ·    distance = number of differing bits`

![An eight-bit B8 marker precedes eleven payload bits stored in two bytes on reception.](../figures/fixe.svg)

*Figure 5.01 — An eight-bit B8 marker precedes eleven payload bits stored in two bytes on reception.*

## Worked example

With m = 8, L = 11 and c = 0, transmission takes 19 bits. Data 10001100001 becomes bytes 8C 20. The five zero padding bits are outside the payload length.

## Implementation and limitations

Use `bit_len` to recover the eleven bits. An internal marker normally counts as data. Enable `overlapping()` only to track several possible starts. Without a CRC, integrity remains unknown.

- [`FixedFramer`](../../../modlib/src/frame/fixed.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [M. Lichtman, PySDR · Synchronization](https://pysdr.org/content/sync.html)

---

[← Single-bit correction by CRC syndrome](../04-codage-canal/crc.md) · [Contents](../README.md) · [→ Variable-length frames](variable.md)
