[Contents](../README.md) · 5.05 · Framing

# RDS · Block syndrome synchronization

An RDS group contains four 26-bit blocks. Each combines sixteen information bits with ten check bits. A known offset added to the checkword identifies its position.

## Principle

Using full generator 0x5B9, the receiver computes the checkword from the data and XORs it with the received checkword. Expected offsets are A, B, C or C′, then D.

> `syndrome = received checkword ⊕ computed checkword    ·    group = 4 × (16+10) bits`

![A, B, C and D each occupy 26 bits. C′ may take the third position.](../figures/rds-blocs.svg)

*Figure 5.05 — A, B, C and D each occupy 26 bits. C′ may take the third position.*

## Worked example

Hex offsets are 0FC, 198, 168 or 350, then 1B4. A group has 104 bits including 64 information bits. At 1,187.5 bit/s it lasts about 87.58 ms.

## Implementation and limitations

Acquisition requires two consecutive syndromes in the expected order. The receiver also releases the first buffered block. Station name assembly belongs to the protocol layer.

- [`BlockSync::rds`](../../../modlib/src/frame/syndrome.rs) · [Rust tests](../../../modlib/tests/frame.rs) · [Layer guide](../../guide/src/trames.md)
- [M. Lichtman, PySDR · RDS decoding](https://pysdr.org/content/rds.html) · [ITU-R BS.643, Radio Data System](https://www.itu.int/rec/R-REC-BS.643/en)

---

[← CCSDS](ccsds.md) · [Contents](../README.md) · [→ MPEG-TS](mpeg-ts.md)
