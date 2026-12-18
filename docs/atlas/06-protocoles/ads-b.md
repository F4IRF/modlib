[Contents](../README.md) · 6.03 · Protocols

# ADS-B 1090ES · DF17 messages

A DF17 transmission carries a 24-bit ICAO address and a 56-bit ME field. The ME type determines how to read identification or airborne position.

## Principle

After an 8 µs preamble, PPM carries one bit per microsecond. The first byte contains format DF and capability CA. The final 24 check bits use direct parity here.

> `5 + 3 + 24 + 56 + 24 = 112 bits    ·    total duration = 8 + 112 = 120 µs`

![The reference DF17 vector contains address 40621D, a position message and check value 2863A7.](../figures/ads-b.svg)

*Figure 6.03 — The reference DF17 vector contains address 40621D, a position message and check value 2863A7.*

## Worked example

In `8D40621D58C382D690C8AC2863A7`, 8D gives DF = 17 and CA = 5. The five high bits of 58 give type 11. The test decodes 38,000 feet and even CPR indices 93,000 and 51,372.

## Implementation and limitations

`parse` validates all fourteen bytes. For a global CPR position, pair even and odd reports with the same address no more than ten seconds apart. Uninterpreted types remain available as seven bytes.

- [`AdsbMessage`](../../../modlib-protocols/src/adsb/mod.rs) · [Rust tests](../../../modlib-protocols/tests/adsb.rs) · [Layer guide](../../guide/src/protocoles.md)
- [J. Sun, The 1090 Megahertz Riddle · ADS-B Basics](https://mode-s.org/1090mhz/content/ads-b/1-basics.html)

---

[← APRS](aprs.md) · [Contents](../README.md) · [→ AIS](ais.md)
