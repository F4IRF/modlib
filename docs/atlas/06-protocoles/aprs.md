[Contents](../README.md) · 6.02 · Protocols

# APRS · Uncompressed position and status

In an AX.25 UI frame with PID F0, the first information character selects the report type. This profile covers uncompressed positions and text status reports.

## Principle

For positions, degrees are followed by minutes to two decimal places and a hemisphere letter. South and west take a negative sign. A table character and symbol complete the position.

> `coordinate = sign × (degrees + minutes/60)`

![The string !4903.50N/07201.75W> separates latitude, table, longitude and symbol.](../figures/aprs.svg)

*Figure 6.02 — The string !4903.50N/07201.75W> separates latitude, table, longitude and symbol.*

## Worked example

Latitude is 49 + 3.50/60 = 49.058333°. Longitude is −(72 + 1.75/60) = −72.029167°. The final > is a symbol here. At the start of `>OK`, it introduces a status report.

## Implementation and limitations

Indicators ! and = denote positions without time. Variants / and @ add seven timestamp characters. Check coordinate bounds and keep the comment separate.

- [`AprsMessage`](../../../modlib-protocols/src/aprs.rs) · [Rust tests](../../../modlib-protocols/tests/ax25.rs) · [Layer guide](../../guide/src/protocoles.md)
- [APRS Working Group, APRS Protocol Reference 1.0.1](https://www.aprs.org/doc/APRS101.PDF)

---

[← AX.25](ax25.md) · [Contents](../README.md) · [→ ADS-B 1090ES](ads-b.md)
