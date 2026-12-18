# Layer 3 — Line coding and decoding

Line decoding converts symbols into raw bits. Line codes help maintain timing through regular transitions, resolve polarity reversals or phase ambiguity and map M-ary symbols to bit groups. Error correction belongs to layer 4.

**Input** consists of symbol indices or soft bits from layer 2.
**Output** consists of `Bit` or `SoftBit` values.

## Frequency of use in 263 decoders

| Block | N/263 | Priority |
|---|---|---|
| Differential coding | 56 | P0 |
| Gray | 25 | P0 |
| Manchester | 23 | P0 |
| NRZI | 16 | P0 |
| Baudot / ITA2 | 9 | P1 |
| Varicode | 4 | P2 |

Mature SDR receivers share Gray mapping, NRZI, Manchester, bit manipulation and parity routines across many modes.

## Shared implementation targets

### P0 — Core line codes

| Block | Purpose | Variants | Examples |
|---|---|---|---|
| `line::Differential` | Encode information in the *change* of state to resolve PSK phase ambiguity | Binary (XOR with the previous bit) and **M-ary** (modulo-M differences for DQPSK and π/4-DQPSK) | DBPSK, π/4-DQPSK (TETRA, P25 Phase 2), RDS |
| `line::Gray` | Map symbols to bit labels so that adjacent labels differ by one bit | Binary reflected Gray code, custom tables | M-PSK, QAM, 4FSK (DMR dibits) |
| `line::Nrz` / `Nrzi` | In NRZI a transition represents 0 and no transition represents 1, or vice versa | NRZ-L, NRZ-M (mark), NRZ-S (space) | AX.25/APRS, USB, CCSDS (NRZ-M) |
| `line::Manchester` | Represent each bit with two half-symbols and a transition in the middle | IEEE 802.3 and G.E. Thomas (opposite senses), **differential** coding, code violation detection | 433 MHz sensors, ADS-B (related PPM waveform), RFID |
| `line::SymbolToBits` | Split an M-ary symbol into log2(M) bits with one LLR per bit | MSB or LSB first | M-ary modulation |
| `bits::Pack` / `Unpack` | Convert bits to bytes and back | MSB or LSB first, polarity inversion | All layers handling packed bits |
| `line::Polarity` | Detect and correct reversed polarity, often using the layer 5 sync word | | FSK with unknown tone assignment |

### P1 — Character sets

| Block | Purpose | Examples |
|---|---|---|
| `charset::Ita2` | Five-bit Baudot code with letters and figures shifts | RTTY, NAVTEX, SITOR |
| `charset::Varicode` | Variable-length code with a `00` separator | PSK31 |

Character sets also concern layer 6. These two belong here because they depend directly on bitstream structure. Varicode, for instance, has no separate frame.

## Design choices

- **Preserve soft decisions.** Differential and Gray decoding should pass LLRs on to the layer 4 FEC decoder. With `L = ln(P(0)/P(1))` and consecutive level LLRs a and b, the NRZ-M min-sum estimate is `sign(a)·sign(b)·min(|a|,|b|)`. NRZ-S uses the negative of that estimate because a transition represents 0.
- **Minimal state.** A differential block retains only the previous symbol or bit. `reset()` restores a configurable initial value.
- **Pure functions and streams.** Use functions such as `gray::encode(u32) -> u32` for simple mappings and streaming `Block` implementations for stateful operations.

## Tests

- Check `decode(encode(x)) == x` for every variant with proptest.
- Use known vectors from the AX.25 NRZI example, DMR dibit table (ETSI TS 102 361-1) and DVB-S2 Gray-coded 8PSK.
- Check that the sign of each nonzero output LLR yields the same decision as hard decoding.

## Protocol requirements

| Coding | Protocol | Details | Standard |
|---|---|---|---|
| NRZI | AX.25 / APRS | 0 means transition and 1 means no transition, combined with HDLC bit stuffing | [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf) |
| NRZI | AIS | Same convention as HDLC | [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371) |
| NRZI | 9600 baud packet radio (G3RUH) | Scrambling followed by NRZI | [G3RUH, AMSAT](https://www.amsat.org/amsat/articles/g3ruh/109.html) |
| NRZI | USB 1.x / 2.0 | NRZI with a stuffed bit after six ones | [USB 2.0](https://www.usb.org/document-library/usb-20-specification) |
| NRZI | Generic HDLC, LAPB, LAPD | Optional NRZI | ISO/IEC 13239 (paid), [ITU-T X.25](https://www.itu.int/rec/T-REC-X.25), [Q.921](https://www.itu.int/rec/T-REC-Q.921) |
| NRZ-M | CCSDS space telemetry | NRZ-M or NRZ-L before modulation | [CCSDS 401.0-B](https://public.ccsds.org/Pubs/401x0b32.pdf) |
| Manchester / biphase | Ethernet 10BASE-T | IEEE Manchester (rising edge = 1) | [IEEE 802.3](https://standards.ieee.org/ieee/802.3/10422/) |
| Manchester / biphase | 406 MHz Cospas-Sarsat beacons | Biphase-L | [C/S T.001](https://www.cospas-sarsat.int/en/documents-pro/system-documents) |
| Manchester / biphase | NOAA HRPT | Split-phase (Manchester) at 665.4 kbit/s | NOAA KLM User's Guide |
| Manchester / biphase | Z-Wave R1 (9.6 kbit/s) | Manchester over FSK | [ITU-T G.9959](https://www.itu.int/rec/T-REC-G.9959) |
| Manchester / biphase | RFID ISO 14443 (type A), ISO 15693, EM4100 | Manchester on a subcarrier | ISO/IEC 14443-2 (paid) |
| Manchester / biphase | 433 MHz sensors (weather, tire pressure) | Manchester or differential Manchester | [rtl_433](https://github.com/merbanan/rtl_433) (catalog) |
| Manchester / biphase | Mode S / ADS-B | A 1 µs PPM bit resembles Manchester, with a pulse in the first or second half | [mode-s.org](https://mode-s.org/decode/) |
| Differential | RDS | Differential coding followed by biphase | IEC 62106, [NRSC-4](https://www.nrscstandards.org/) |
| Differential | DAB | π/4-DQPSK with differences taken over time on each carrier | [ETSI EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/) |
| Differential | TETRA, Bluetooth EDR | π/4-DQPSK, 8DPSK | [EN 300 392-2](https://www.etsi.org/deliver/etsi_en/300300_300399/30039202/), [Bluetooth Core](https://www.bluetooth.com/specifications/specs/core-specification/) |
| Differential | VDL Mode 2 | D8PSK | [ETSI EN 301 841-1](https://www.etsi.org/deliver/etsi_en/301800_301899/30184101/) |
| Differential | V.22, V.26, V.27 modems | DPSK with 2, 4 or 8 phases | [V.22](https://www.itu.int/rec/T-REC-V.22), [V.26](https://www.itu.int/rec/T-REC-V.26), [V.27](https://www.itu.int/rec/T-REC-V.27) |
| Differential | Iridium | DE-QPSK | Proprietary |
| Gray / mapping | DMR, P25 | Dibit to 4FSK level, 01 → +3, 00 → +1, 10 → −1, 11 → −3 | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| Gray / mapping | DVB-S2 | Gray labeling for 8PSK, custom APSK labeling | [ETSI EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/) |
| Gray / mapping | DVB-T, DVB-C, LTE, 802.11 | Gray-labeled QAM | [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/), [J.83](https://www.itu.int/rec/T-REC-J.83), [TS 36.211](https://www.3gpp.org/ftp/Specs/archive/36_series/36.211/) |
| Gray / mapping | FT8, LoRa | Gray mapping of MFSK tones and CSS symbols | [QEX 2020](https://wsjt.sourceforge.io/FT4_FT8_QEX.pdf), [arXiv:2002.08208](https://arxiv.org/abs/2002.08208) |
| Character codes | RTTY, telex | Five-bit ITA2 (Baudot) with letters and figures shifts | [ITU-T S.1](https://www.itu.int/rec/T-REC-S.1) |
| Character codes | NAVTEX, SITOR | Seven-bit 4B/3Y code (4 marks and 3 spaces) based on ITA2 | [ITU-R M.476](https://www.itu.int/rec/R-REC-M.476), [M.625](https://www.itu.int/rec/R-REC-M.625), [M.540](https://www.itu.int/rec/R-REC-M.540) |
| Character codes | PSK31 | Varicode | [ARRL PSK31 specification](https://www.arrl.org/psk31-spec) |
| Character codes | CW | Morse code | [ITU-R M.1677](https://www.itu.int/rec/R-REC-M.1677) |
| Character codes | AIS | Six-bit ASCII (armored NMEA payload) | [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371), [AIVDM (gpsd)](https://gpsd.gitlab.io/gpsd/AIVDM.html) |
| Block codes (P2) | Ethernet 1000BASE-X, USB 3, PCIe 1–2 | 8b/10b | [Widmer & Franaszek 1983](https://doi.org/10.1147/rd.275.0440) |
| Block codes (P2) | UHF RFID EPC Gen2 | FM0 and Miller | GS1 EPC UHF Gen2 / ISO/IEC 18000-63 |

## References

### Standards

The tables in the following specifications are particularly useful for tests. See [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) for DMR dibits, [ITU-T S.1](https://www.itu.int/rec/T-REC-S.1) for ITA2, [ITU-R M.476](https://www.itu.int/rec/R-REC-M.476) for SITOR, [ITU-R M.1677](https://www.itu.int/rec/R-REC-M.1677) for Morse and the [PSK31 specification](https://www.arrl.org/psk31-spec) for Varicode.

### Papers and books

- F. Gray, *Pulse code communication*, US patent 2 632 058 (1953), describes Gray code.
- A. Widmer & P. Franaszek, “A DC-balanced, partitioned-block, 8B/10B transmission code,” 1983 — [doi:10.1147/rd.275.0440](https://doi.org/10.1147/rd.275.0440).
- B. Sklar, *Digital Communications*, chapter 2 (NRZ, biphase and Miller line codes).
