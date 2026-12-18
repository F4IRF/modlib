[Contents](../README.md) · 6.04 · Protocols

# AIS · Navigation and voyage reports

The maritime Automatic Identification System carries binary reports. The first six bits give the type, the next two the repeat indicator and the next thirty the MMSI.

## Principle

Position reports 1, 2, 3 and 18 encode longitude and latitude as signed 28-bit and 27-bit integers in ten-thousandths of an arcminute. A minute is 1/60 of a degree.

> `degrees = signed integer / 600000    ·    common prefix = 6+2+30 = 38 bits`

![A type 1 report starts with a common prefix followed by navigation fields including signed coordinates.](../figures/ais.svg)

*Figure 6.04 — A type 1 report starts with a common prefix followed by navigation fields including signed coordinates.*

## Worked example

At longitude −2° and latitude +49° the integers are −1,200,000 and 29,400,000. For type 1, coordinates start at zero-based indices 61 and 89. The complete message contains 168 bits.

## Implementation and limitations

Codes representing 181° and 91° indicate unavailable coordinates. Type 5 describes the vessel and voyage. Distinguish the radio HDLC FCS from the XOR checksum on an AIVDM or AIVDO sentence.

- [`AisMessage`](../../../modlib-protocols/src/ais/mod.rs) · [Rust tests](../../../modlib-protocols/tests/ais.rs) · [Layer guide](../../guide/src/protocoles.md)
- [ITU-R M.1371, AIS specification](https://www.itu.int/rec/R-REC-M.1371/en) · [GPSD, AIVDM and AIVDO decoding](https://gpsd.gitlab.io/gpsd/AIVDM.html)

---

[← ADS-B 1090ES](ads-b.md) · [Contents](../README.md) · [→ RDS](rds.md)
