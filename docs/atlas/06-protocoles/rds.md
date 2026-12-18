[Contents](../README.md) · 6.05 · Protocols

# RDS · Groups and station name

Once all four RDS blocks pass validation, the group contains four 16-bit words. The first holds the program identifier PI. The second indicates type, version and service information.

## Principle

In group 0A or 0B, the two low bits of word B select the name segment. Word D supplies two characters, high byte first. In version B the third word repeats PI.

> `i = B mod 4    ·    name[2i] = D >> 8    ·    name[2i+1] = D mod 256`

![Segments RA, DI, O followed by a space, and FM reconstruct RADIO FM.](../figures/rds.svg)

*Figure 6.05 — Segments RA, DI, O followed by a space, and FM reconstruct RADIO FM.*

## Worked example

With PI = 0x1234, a 0B group with B = 0x0801 indicates segment 1. D = 0x4449 supplies D and I at indices 2 and 3. Four distinct segments complete the eight characters.

## Implementation and limitations

`StationText` accepts out-of-order segments and clears buffers on a PI change. RadioText uses groups 2A or 2B and a text change flag.

- [`StationText`](../../../modlib-protocols/src/rds/text.rs) · [Rust tests](../../../modlib-protocols/tests/rds.rs) · [Layer guide](../../guide/src/protocoles.md)
- [M. Lichtman, PySDR · RDS decoding](https://pysdr.org/content/rds.html) · [ITU-R BS.643, Radio Data System](https://www.itu.int/rec/R-REC-BS.643/en)

---

[← AIS](ais.md) · [Contents](../README.md)
