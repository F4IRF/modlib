[Contents](../README.md) · 5.02 · Framing

# Variable-length frames

A fixed-size header specifies how many bytes to extract after synchronization. This allows short and long messages in the same stream.

## Principle

The length field has a position and width set by `LengthField`. A signed bias converts the protocol’s count into payload length L. Configure the receiver limit before reading.

> `L = transmitted count + bias    ·    0 ≤ L ≤ configured maximum`

![Field 02 after marker AE announces two payload bytes AA and BB.](../figures/variable.svg)

*Figure 5.02 — Field 02 after marker AE announces two payload bytes AA and BB.*

## Worked example

With a one-byte field and zero bias, AE 02 AA BB produces a three-byte frame 02 AA BB. If the count includes this header, transmit 03 and use a bias of −1.

## Implementation and limitations

The returned frame retains its header. A length error may consume the next packet’s start. Bound the payload and check the CRC when the format provides one.

- [`LengthFramer`](../../../modlib/src/frame/variable.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [M. Lichtman, PySDR · Synchronization](https://pysdr.org/content/sync.html)

---

[← Fixed-length frames](fixe.md) · [Contents](../README.md) · [→ HDLC](hdlc.md)
