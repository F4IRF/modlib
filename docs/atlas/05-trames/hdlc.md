[Contents](../README.md) · 5.03 · Framing

# HDLC · Flags, bit stuffing and FCS

Flag 01111110 marks boundaries. To keep it from appearing inside a frame, the transmitter inserts a zero after every run of five ones in the data and frame check sequence.

## Principle

The 16-bit FCS uses CRC-16/X-25. Serialize each byte least significant bit first. The receiver locates flags, removes stuffed zeros, reconstructs bytes and checks the FCS.

> `length in bits = 16 + 8L + 16 + B`

![Payload byte 7E occupies nine bits after stuffing and can no longer be mistaken for a flag.](../figures/hdlc.svg)

*Figure 5.03 — Payload byte 7E occupies nine bits after stuffing and can no longer be mistaken for a flag.*

## Worked example

For two dedicated flags, L payload bytes and B insertions, the formula includes 16 flag bits and 16 FCS bits. Pattern 01111110 becomes 011111010 in the body. The FCS can also require insertions.

## Implementation and limitations

A closing flag may open the next frame. The block retains complete frames with a failed FCS. Inspect `check()` before passing their bytes to the protocol.

- [`Hdlc`](../../../modlib/src/frame/hdlc.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [IETF, RFC 1662, § 5 and Appendix C](https://www.rfc-editor.org/rfc/rfc1662)

---

[← Variable-length frames](variable.md) · [Contents](../README.md) · [→ CCSDS](ccsds.md)
