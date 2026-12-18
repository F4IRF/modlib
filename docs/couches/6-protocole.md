# Layer 6 — Protocols

The protocol layer interprets the bytes of a valid frame. It extracts fields, addresses and message types and converts units to produce readable information such as an aircraft position, a pager message or an amateur radio call sign.

**Input** is a layer 5 `Frame`.
**Output** is a typed message such as `AdsbMessage`, `Ax25Frame` or `PocsagMessage` in the proposed design, with optional serialization through Serde.

## Frequency of use in 263 decoders

| Protocol or format | N/263 |
|---|---|
| ACARS | 23 |
| NMEA | 21 |
| MPEG-TS | 20 |
| AX.25 | 12 |
| BCD fields | 9 |

No protocol appears in more than 9% of decoders. The roughly 400 modes span hundreds of protocols with little common structure. In a full SDR receiver this layer often accounts for the most code, with individual modules for ADS-B, ACARS, pagers, DMR, P25 and others.

A single protocol can use **several physical links**. ACARS runs over VHF, VDL2, HFDL and satellite links. AX.25 runs on 1200 baud VHF, 9600 baud links and HF. This independence from the modulation motivates the separation into layers.

## Protocol inventory by domain

The tables survey SDR use cases and potential demonstration protocols. Each stack summarizes **modulation → line coding → FEC → framing** and, where useful, the message format.

For version 0.1.0, the [protocol guide](../guide/src/protocoles.md) describes the supported subsets of **AX.25, APRS, ADS-B, AIS and RDS**. The wider inventory below provides design references.

### Aviation

| Protocol | Stack | Standard |
|---|---|---|
| ADS-B 1090ES / Mode S | PPM → Manchester-like bit pairs → optional CRC correction → CRC-24 | ICAO Annex 10 vol. IV, ICAO Doc 9871, RTCA DO-260B (paid), [mode-s.org](https://mode-s.org/decode/) (free guide) |
| UAT 978 MHz | CPFSK → RS → fixed frames | RTCA DO-282B (paid) |
| ACARS VHF | AM-MSK → odd parity → CRC-16 | ARINC 618 / 620 (paid) |
| VDL Mode 2 | D8PSK → scrambler → RS → HDLC (AVLC) → ACARS / ATN | [ETSI EN 301 841-1](https://www.etsi.org/deliver/etsi_en/301800_301899/30184101/), ICAO Doc 9776 |
| HFDL | PSK → convolutional coding and interleaving → frames → ACARS | ARINC 635 (paid), ICAO Doc 9741 |
| ASTERIX | Radar data over IP (no radio layer) | [EUROCONTROL ASTERIX](https://www.eurocontrol.int/asterix) |

### Maritime

| Protocol | Stack | Standard |
|---|---|---|
| AIS | GMSK → NRZI → HDLC → CRC-16, then six-bit ASCII → NMEA | [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371), [AIVDM (gpsd)](https://gpsd.gitlab.io/gpsd/AIVDM.html) |
| Digital selective calling (DSC) | FSK → 10-bit code with repetition | [ITU-R M.493](https://www.itu.int/rec/R-REC-M.493) |
| NAVTEX | FSK → SITOR-B (4B/3Y code, repetition) | [ITU-R M.540](https://www.itu.int/rec/R-REC-M.540), [M.476](https://www.itu.int/rec/R-REC-M.476), [M.625](https://www.itu.int/rec/R-REC-M.625) |
| NMEA 0183 | Text sentences with an XOR checksum (output format) | NMEA 0183 / IEC 61162-1 (paid), [gpsd documentation](https://gpsd.gitlab.io/gpsd/NMEA.html) |

### Amateur radio

| Protocol | Stack | Standard |
|---|---|---|
| AX.25 / APRS | AFSK 1200 → NRZI → HDLC → CRC-16/X-25 → AX.25 → APRS | [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf), [APRS](https://github.com/wb2osz/aprsspec) |
| IP over AX.25 | AX.25 with the IP protocol identifier | [RFC 1226](https://www.rfc-editor.org/rfc/rfc1226) |
| KISS (TNC ↔ PC) | SLIP framing | [KISS](http://www.ax25.net/kiss.aspx) |
| FT8 / FT4 | 8-GFSK / 4-GFSK → Gray → LDPC (174,91) + CRC-14 → 77-bit message | [QEX 2020](https://wsjt.sourceforge.io/FT4_FT8_QEX.pdf) |
| WSPR, JT65 | MFSK → convolutional coding / RS | [WSJT-X](https://wsjt.sourceforge.io/wsjtx.html) |
| PSK31 | BPSK → Varicode | [ARRL](https://www.arrl.org/psk31-spec) |
| RTTY | FSK → ITA2 | [ITU-T S.1](https://www.itu.int/rec/T-REC-S.1) |
| CW | OOK → Morse | [ITU-R M.1677](https://www.itu.int/rec/R-REC-M.1677) |
| M17 | 4FSK → convolutional and Golay codes → frames | [M17 specification](https://spec.m17project.org/) (open) |
| D-STAR | GMSK → scrambler → frames | [JARL](https://www.jarl.com/d-star/) |

### Paging and alerts

| Protocol | Stack | Standard |
|---|---|---|
| POCSAG | 2-FSK → sync → BCH (31,21) → text or numeric data | [ITU-R M.584](https://www.itu.int/rec/R-REC-M.584) |
| FLEX | 2/4-FSK → BCH → frames | Proprietary (Motorola) |
| SAME / EAS | AFSK → ASCII header sent three times | [47 CFR §11.31](https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-11/subpart-B/section-11.31) |
| RDS / RBDS | BPSK → differential coding → 26-bit blocks → groups (station name, text, TMC) | IEC 62106, [NRSC-4](https://www.nrscstandards.org/) |

### Professional radio

| Protocol | Stack | Standard |
|---|---|---|
| DMR | 4FSK → dibits → BPTC, Golay, Hamming, rate-3/4 trellis → 264-bit bursts | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/), [-2](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236102/) |
| dPMR | 4FSK → FEC → frames | [ETSI TS 102 658](https://www.etsi.org/deliver/etsi_ts/102600_102699/102658/) |
| TETRA | π/4-DQPSK → RCPC, interleaver, scrambler → bursts | [ETSI EN 300 392-2](https://www.etsi.org/deliver/etsi_en/300300_300399/30039202/) |
| P25 | C4FM → Golay, Hamming, RS → frames | TIA-102 (paid) |
| NXDN | 4FSK → convolutional coding → frames | [NXDN Forum](https://www.nxdn-forum.com/) |

### Radio and television broadcasting

| Protocol | Stack | Standard |
|---|---|---|
| DAB / DAB+ | OFDM / DQPSK → convolutional coding → RS (DAB+) → FIC and MSC | [EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/), [TS 102 563](https://www.etsi.org/deliver/etsi_ts/102500_102599/102563/) |
| DRM | OFDM / QAM → multilevel coding → frames | [ES 201 980](https://www.etsi.org/deliver/etsi_es/201900_201999/201980/) |
| HD Radio | OFDM → FEC → frames | NRSC-5 ([NRSC](https://www.nrscstandards.org/)) |
| DVB-T / T2 / S / S2 / C | OFDM or PSK/APSK/QAM → RS and convolutional coding or BCH and LDPC → MPEG-TS | [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/), [EN 302 755](https://www.etsi.org/deliver/etsi_en/302700_302799/302755/), [EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/), [EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/), [EN 300 429](https://www.etsi.org/deliver/etsi_en/300400_300499/300429/), [DVB index](https://dvb.org/specifications/) |
| MPEG-TS and DVB tables | 188-byte packets → PSI / SI (CRC-32/MPEG-2) | [ITU-T H.222.0](https://www.itu.int/rec/T-REC-H.222.0), [EN 300 468](https://www.etsi.org/deliver/etsi_en/300400_300499/300468/) |
| IP over MPEG-2 and DVB-S2 | ULE, GSE and RTP for video | [RFC 4259](https://www.rfc-editor.org/rfc/rfc4259), [RFC 4326](https://www.rfc-editor.org/rfc/rfc4326), [RFC 7280](https://www.rfc-editor.org/rfc/rfc7280), [RFC 2250](https://www.rfc-editor.org/rfc/rfc2250) |
| File broadcasting (DVB-NIP, ATSC 3.0) | FLUTE / ALC / ROUTE with packet-level FEC | [RFC 6726](https://www.rfc-editor.org/rfc/rfc6726), [RFC 5775](https://www.rfc-editor.org/rfc/rfc5775), [RFC 6330](https://www.rfc-editor.org/rfc/rfc6330) |
| ATSC 1.0 / 3.0 | 8-VSB → RS and trellis coding for 1.0, OFDM → LDPC → ALP / IP for 3.0 | [A/53](https://www.atsc.org/atsc-documents/a53-atsc-digital-television-standard/), [ATSC 3.0](https://www.atsc.org/atsc-documents/type/3-0-standards/) |
| ISDB-T | BST-OFDM → convolutional coding and RS → TS | [ARIB STD-B31](https://www.arib.or.jp/english/std_tr/broadcasting/std-b31.html) |
| Teletext | NRZ in the video signal → Hamming 8/4 → pages | [ETSI EN 300 706](https://www.etsi.org/deliver/etsi_en/300700_300799/300706/) |

### Cellular networks

| Protocol | Stack | Standard |
|---|---|---|
| GSM | GMSK → K = 5 convolutional coding and interleaving → bursts | 3GPP [TS 45.004](https://www.3gpp.org/ftp/Specs/archive/45_series/45.004/), [TS 45.003](https://www.3gpp.org/ftp/Specs/archive/45_series/45.003/) |
| UMTS | QPSK / DSSS → turbo or K = 9 convolutional coding | [3GPP TS 25.212](https://www.3gpp.org/ftp/Specs/archive/25_series/25.212/) |
| LTE | OFDM → turbo / TBCC | 3GPP [TS 36.211](https://www.3gpp.org/ftp/Specs/archive/36_series/36.211/), [TS 36.212](https://www.3gpp.org/ftp/Specs/archive/36_series/36.212/) |
| 5G NR | OFDM → LDPC / polar codes | 3GPP [TS 38.211](https://www.3gpp.org/ftp/Specs/archive/38_series/38.211/), [TS 38.212](https://www.3gpp.org/ftp/Specs/archive/38_series/38.212/) |

### Satellites and navigation

| Protocol | Stack | Standard |
|---|---|---|
| CCSDS telemetry (weather satellites, CubeSats) | PSK → randomizer → convolutional coding and RS / LDPC → ASM → TM frames → Space Packets | [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf), [132.0-B](https://ccsds.org/Pubs/132x0b3.pdf), [133.0-B](https://public.ccsds.org/Pubs/133x0b2e2.pdf) |
| GPS L1 C/A | BPSK and DSSS (Gold codes) → navigation subframes (Hamming parity) | IS-GPS-200 (NAVCEN) |
| Galileo | CBOC → convolutional coding → I/NAV and F/NAV pages | [Galileo OS SIS ICD](https://www.gsc-europa.eu/electronic-library/programme-reference-documents) |
| Cospas-Sarsat 406 MHz | Biphase BPSK → BCH (82,61) and (26,12) → beacon message | [C/S T.001](https://www.cospas-sarsat.int/en/documents-pro/system-documents) |
| Inmarsat, Iridium, Orbcomm | Various | Proprietary (reverse-engineered) |

### Connected devices and wireless networks

| Protocol | Stack | Standard |
|---|---|---|
| LoRa / LoRaWAN | CSS → Gray → whitening, Hamming, diagonal interleaver → header and CRC → LoRaWAN MAC | [LoRa Alliance](https://resources.lora-alliance.org/technical-specifications), [arXiv:2002.08208](https://arxiv.org/abs/2002.08208) |
| Meshtastic | LoRa → protobuf packets | [Meshtastic](https://meshtastic.org/docs/) |
| Bluetooth LE | GFSK → whitening → *access address* → CRC-24 | [Bluetooth Core](https://www.bluetooth.com/specifications/specs/core-specification/) |
| IEEE 802.15.4 / Zigbee / Thread | O-QPSK and DSSS → SFD → PHR → FCS CRC-16 | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| Z-Wave | FSK / GFSK → frames | [ITU-T G.9959](https://www.itu.int/rec/T-REC-G.9959) |
| DECT | GFSK → bursts | [ETSI EN 300 175-2](https://www.etsi.org/deliver/etsi_en/300100_300199/30017502/) |
| Wireless M-Bus (meters) | FSK → 3-of-6 or Manchester coding → blocks with CRC | EN 13757-4 (paid), [OMS](https://www.oms-group.org/) |
| Wi-SUN | SUN-FSK (802.15.4g) → optional FEC → frames | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| 433 and 868 MHz sensors | OOK / FSK → PWM, Manchester → proprietary protocols | [rtl_433](https://github.com/merbanan/rtl_433) (catalog, GPL) |
| Wi-Fi | OFDM / DSSS → scrambler and convolutional coding / LDPC → MAC frames | [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/) |

### IP transport over radio networks

These RFCs cover layer 6 network output when the radio protocol carries IP.

| RFC | Scope |
|---|---|
| [RFC 4944](https://www.rfc-editor.org/rfc/rfc4944), [RFC 6282](https://www.rfc-editor.org/rfc/rfc6282) | 6LoWPAN, IPv6 over IEEE 802.15.4 with header compression |
| [RFC 7668](https://www.rfc-editor.org/rfc/rfc7668) | IPv6 over Bluetooth LE |
| [RFC 7428](https://www.rfc-editor.org/rfc/rfc7428) | IPv6 over ITU-T G.9959 (Z-Wave) |
| [RFC 8105](https://www.rfc-editor.org/rfc/rfc8105) | IPv6 over DECT ULE |
| [RFC 8376](https://www.rfc-editor.org/rfc/rfc8376) | Overview of LoRaWAN, Sigfox, NB-IoT and Wi-SUN low-power wide-area networks (LPWANs) |
| [RFC 8724](https://www.rfc-editor.org/rfc/rfc8724), [RFC 9011](https://www.rfc-editor.org/rfc/rfc9011) | SCHC (compression and fragmentation for LPWANs) and its LoRaWAN profile |
| [RFC 1226](https://www.rfc-editor.org/rfc/rfc1226) | IP over AX.25 |

### Standard output formats

- [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259) describes JSON for message types with optional `serde` support.
- [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946) defines GeoJSON for aircraft, ship and APRS station positions.
- [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) specifies the format for message timestamps.
- [SigMF](https://github.com/sigmf/SigMF) supports annotations locating decoded frames in an IQ recording.

## Protocol support in modlib

### P1 — Shared helpers in the core crate

| Helper | Purpose | Applications |
|---|---|---|
| `proto::fields` | Extract named bit fields using the layer 5 `BitReader` | All protocols |
| `proto::bcd` | Binary-coded decimal | Pagers, timestamps, squawk codes |
| `proto::sixbit` | Six-bit ASCII (AIS) and ADS-B call sign encoding | AIS, ADS-B |
| `proto::checksum` | Simple checksums (NMEA XOR, sum modulo 256, Fletcher) | NMEA, sensors |
| `proto::Message` trait | Proposed common interface with `fn decode(frame: &Frame) -> Result<Self, ProtoError>` and `fn summary(&self) -> String` | All protocols |

### P2 — Reference protocols in a separate `modlib-protocols` crate

The original plan proposed five reference chains to test how layers 1–5 work together on recordings. POCSAG remains a design example outside the 0.1.0 implementation.

| Protocol | Full stack (layers 2–5) | Reason for selection |
|---|---|---|
| **APRS / AX.25** | FM → AFSK 1200 (engine B) → NRZI → HDLC → CRC-16/X-25 | Widely used stack with readily available open recordings |
| **POCSAG** | 2-FSK (engine B) → sync 0x7CD215D8 → BCH(31,21) → parity | Exercises BCH and codeword synchronization |
| **ADS-B** | PPM (engine D) → preamble → Mode S CRC-24 with single-bit correction | Exercises engine D and CRC correction |
| **AIS** | GMSK (engine B) → NRZI → HDLC → six-bit ASCII | Exercises GMSK and reuses HDLC |
| **RDS** | WBFM → 1187.5 baud BPSK on 57 kHz (engine A) → differential decoding → syndrome synchronization | Exercises two nested modulations |

Together the five proposed end-to-end tests target all four modulation engines and the P0 components of layers 3 and 5.

## Reasons for a separate protocol crate

- **API stability.** New message types can evolve without requiring major releases of the DSP library.
- **Build size.** A user demodulating QPSK can avoid compiling hundreds of decoders.
- **Scope.** Protocols involving sensitive content such as telephony or encrypted traffic stay outside the core.

## Tests

- Use standard example frames from DO-260B for ADS-B, ITU-R M.1371 for AIS and ITU-R M.584 for POCSAG.
- When licensed public IQ recordings are available, compare end-to-end decoding with a reference file of expected messages.
- Fuzz arbitrary frames and check for panics. Even a frame with a valid CRC can contain inconsistent fields.

## References

The inventory lists standards and RFCs for each protocol. Two free guides are especially useful for implementing demonstration decoders.

- Junzi Sun, [*The 1090 MHz Riddle*](https://mode-s.org/decode/), explains ADS-B and Mode S decoding with sample frames for testing.
- Eric S. Raymond, [*AIVDM/AIVDO protocol decoding*](https://gpsd.gitlab.io/gpsd/AIVDM.html), describes AIS decoding and provides field tables.
