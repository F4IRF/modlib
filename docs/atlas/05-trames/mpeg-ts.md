[Contents](../README.md) · 5.06 · Framing

# MPEG-TS · Periodic synchronization

A transport packet spans 188 bytes and starts with 0x47. Repetition at a fixed interval helps distinguish a packet start from an identical payload byte.

## Principle

The synchronizer tests each bit phase and looks for five occurrences at the expected positions. Successive marker starts are 1,504 bits apart.

> `position(i) = position(0) + 1504 i    ·    i = 0 … 4`

![Five markers spaced 188 bytes apart enclose four complete packets.](../figures/mpeg-ts.svg)

*Figure 5.06 — Five markers spaced 188 bytes apart enclose four complete packets.*

## Worked example

From an initial marker at byte zero, the next ones start at 188, 376, 564 and 752. Reading the fifth therefore requires 753 bytes. The receiver then releases the four preceding packets.

## Implementation and limitations

By default two consecutive bad markers cause loss of lock. Each output includes byte 47. The check establishes alignment and leaves payload integrity unknown.

- [`BlockSync::mpeg_ts`](../../../modlib/src/frame/transport.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [ETSI TR 101 290, § 5.2, MPEG-TS measurements](https://www.etsi.org/deliver/etsi_tr/101200_101299/101290/01.03.01_60/tr_101290v010301p.pdf)

---

[← RDS](rds-blocs.md) · [Contents](../README.md) · [→ AX.25](../06-protocoles/ax25.md)
