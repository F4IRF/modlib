[Contents](../README.md) · 5.04 · Framing

# CCSDS · TM telemetry frames

An attached marker enables acquisition of a fixed-length telemetry frame. The first six TM frame bytes include spacecraft and virtual channel identifiers.

## Principle

The 32-bit attached sync marker (ASM) is 0x1ACFFC1D. Optional randomization restarts after the marker. When enabled, the trailing frame error control field (FECF) adds two check bytes.

> `wire length = 32 + 8L bits, with L in bytes including FECF`

![A minimal example with FECF has four marker bytes followed by a nine-byte TM frame.](../figures/ccsds.svg)

*Figure 5.04 — A minimal example with FECF has four marker bytes followed by a nine-byte TM frame.*

## Worked example

For L = 9, six header bytes, one payload byte and two FECF bytes total 72 bits. Including the marker gives 104 bits. Removing the FECF leaves seven bytes.

## Implementation and limitations

For a Reed–Solomon block, use `Ccsds::codeblock` to acquire and derandomize before correction. Interpret TM contents only after decoding the block.

- [`Ccsds`](../../../modlib/src/frame/ccsds.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [CCSDS 132.0-B-3, TM Space Data Link Protocol](https://ccsds.org/Pubs/132x0b3.pdf) · [CCSDS 131.0-B-5, TM Synchronization and Channel Coding](https://ccsds.org/Pubs/131x0b5.pdf)

---

[← HDLC](hdlc.md) · [Contents](../README.md) · [→ RDS](rds-blocs.md)
