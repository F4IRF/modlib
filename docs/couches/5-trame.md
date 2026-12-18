# Layer 5 — Framing and deframing

Framing turns a continuous bitstream into packets. The receiver finds each **frame boundary** and checks the integrity of the contents.

**Input** is a bitstream from layer 4 or directly from layer 3 for modes without FEC.
**Output** is a `Frame { bytes, crc_ok, meta }`. Metadata can include stream position, polarity, level and SNR from layer 2 and the number of corrected errors.

```
Bits → Sync detection → Extraction (fixed length or flags) → Optional unstuffing → CRC check → Frame
```

**Layer ordering matters.** Synchronization often comes *before* FEC. The receiver locates a sync word and then decodes the block. The design must allow layers 4 and 5 to operate in either order.

## Frequency of use in 263 decoders

| Block | N/263 | Priority |
|---|---|---|
| CRC | 132 | P0 (most frequently mentioned block in layers 3–6) |
| Sync word / preamble | 114 | P0 |
| Bit stuffing | 26 | P1 |
| HDLC | 19 | P1 |
| CCSDS (ASM) | 16 | P1 |

Mature libraries use **one configurable CRC and a catalog**. Width, polynomial, initial value, reflections and final XOR define named profiles such as `CRC16_X25` and `CRC32_MPEG2`.

## Shared implementation targets

### P0

| Block | Configurable features | Validation |
|---|---|---|
| `frame::Crc` | **Rocksoft model** with `width` (1–64), `poly`, `init`, `refin`, `refout` and `xorout`. Table-based byte processing and bitwise processing for partial bytes | RevEng check value for `"123456789"` |
| `frame::crc::catalog` | Constants for CRC-16/X-25 (AX.25), CRC-16/CCITT-FALSE, CRC-16/XMODEM, Mode S CRC-24 (ADS-B), CRC-32, CRC-32/MPEG-2, CRC-8 variants and DECT CRC-CCITT | Same check for each variant |
| `frame::SyncDetector` | Search for N-bit words up to 64 bits, tolerate **k bit errors** by Hamming distance, detect **inverted polarity** and track multiple words in parallel (DMR voice or data, BS or MS) | Find the word with up to k errors and check for false positives in 10⁷ random bits at the chosen threshold |
| `frame::SoftSyncDetector` | Correlate soft decisions using their reliability | Measure gain over hard decisions at low SNR |
| `frame::FixedFramer` | Extract L bits after sync, handle overlap and resume searching | Extract all consecutive frames |
| `bits::BitReader` / `BitWriter` | Read and write n-bit fields at arbitrary positions in MSB or LSB order | Round trip (proptest) |

### P1

| Block | Purpose | Applications |
|---|---|---|
| `frame::Hdlc` | Detect 0x7E flags, remove the stuffed zero after five ones, detect aborts (seven ones), check CRC-16/X-25 FCS and enforce length limits | AX.25/APRS, ACARS (partial), VDL2 |
| `frame::Ccsds` | Detect ASM 0x1ACFFC1D and handle TM frames with CCSDS descrambling | Weather satellites and CubeSats (16/263) |
| `frame::LengthFramer` | Read frame length from a header field | LoRa packets, Wi-SUN and many ISM protocols |
| `frame::BlockSync` | Search for valid **syndromes** one bit at a time or detect a recurring marker | RDS (26-bit blocks), MPEG-TS (0x47 every 188 bytes) |

## Design choices

- **Explicit state machine.** `Searching → Locked → Lost` uses configurable counters for the number of missed frames before repeating the search. Expose the state for display and diagnostics.
- **Preserve failed frames.** Return complete frames with a bad CRC and set `crc_ok = false`. The caller can use them for statistics, layer 4 CRC correction or debugging.
- **Carry metadata forward.** Attach the layer 2 SNR and frequency at synchronization to the frame for layer 6 and user applications.

## Tests

- Check each CRC variant against the full RevEng catalog.
- Plot detection and false-alarm probabilities against threshold and SNR and compare them with the theoretical binomial model.
- Test HDLC frames containing 0x7E and runs of five ones, aborted frames and back-to-back frames sharing a flag.
- Fuzz arbitrary bitstreams and check for panics.

## Protocol requirements

### CRC profiles

The [RevEng catalog](https://reveng.sourceforge.io/crc-catalogue/all.htm) supplies the profile names and the check value for `"123456789"`.

| CRC (RevEng name) | Parameters | Protocols | Standard |
|---|---|---|---|
| CRC-16/IBM-SDLC (X-25, HDLC) | poly 0x1021, init 0xFFFF, reflected, xorout 0xFFFF | AX.25 / APRS, AIS, PPP (FCS-16), HDLC | [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662) (Appendix C, table-based calculation), [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf), [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371) |
| CRC-16/IBM-3740 (CCITT-FALSE) | poly 0x1021, init 0xFFFF, unreflected | CCSDS transfer frames (FECF) | [CCSDS 132.0-B](https://ccsds.org/Pubs/132x0b3.pdf) |
| CRC-16/GENIBUS (DARC, EPC) | poly 0x1021, init 0xFFFF, unreflected, xorout 0xFFFF | DAB (FIB), DARC, RFID EPC Gen2 | [EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/) |
| CRC-16/XMODEM | poly 0x1021, init 0 | XMODEM, many ISM protocols | RevEng catalog |
| Mode S CRC-24 | poly 0xFFF409 | ADS-B / Mode S (parity and address overlay in Mode S) | [mode-s.org](https://mode-s.org/decode/), ICAO Doc 9871 |
| CRC-24/BLE | poly 0x00065B, init 0x555555 (advertising), reflected | Bluetooth LE | [Bluetooth Core](https://www.bluetooth.com/specifications/specs/core-specification/) |
| CRC-32/ISO-HDLC | poly 0x04C11DB7, reflected | Ethernet, PPP (FCS-32), gzip, PNG | [IEEE 802.3](https://standards.ieee.org/ieee/802.3/10422/), [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662), [RFC 1952](https://www.rfc-editor.org/rfc/rfc1952) |
| CRC-32/MPEG-2 | poly 0x04C11DB7, unreflected, no final XOR | MPEG-TS and DVB PSI/SI sections | [ITU-T H.222.0](https://www.itu.int/rec/T-REC-H.222.0), [EN 300 468](https://www.etsi.org/deliver/etsi_en/300400_300499/300468/) |
| CRC-32C (Castagnoli) | poly 0x1EDC6F41 | iSCSI, SCTP | [RFC 7143](https://www.rfc-editor.org/rfc/rfc7143), [RFC 4960](https://www.rfc-editor.org/rfc/rfc4960) (Appendix B), [RFC 3385](https://www.rfc-editor.org/rfc/rfc3385) |
| CRC-16/ITU-T (802.15.4) | poly 0x1021, reflected, init 0 (KERMIT) | IEEE 802.15.4, Zigbee | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| CRC-8 | poly 0xD5 | DVB-S2 BBHEADER | [EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/) |
| Multiple CRCs | 5, 7, 8, 9, 16 and 32 bits | DMR | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| Shortened cyclic code (26,16) | Offset words | RDS (blocks A, B, C, C' and D) | IEC 62106, [NRSC-4](https://www.nrscstandards.org/) |

### Synchronization words, preambles and flags

| Protocol | Mechanism | Standard |
|---|---|---|
| POCSAG | 576-bit alternating preamble (1010…) followed by sync word 0x7CD215D8 at the start of each batch | [ITU-R M.584](https://www.itu.int/rec/R-REC-M.584) |
| CCSDS (satellites) | ASM 0x1ACFFC1D at the start of each encoded frame | [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) |
| DMR | 48-bit patterns in the middle of the burst, including BS voice 0x755FD7DF75F7 and BS data 0xDFF57D75DF5D | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| ADS-B / Mode S | 8 µs preamble with pulses at 0, 1, 3.5 and 4.5 µs | [mode-s.org](https://mode-s.org/decode/) |
| Bluetooth LE | 0xAA or 0x55 preamble followed by the *access address* (0x8E89BED6 for advertising) | [Bluetooth Core](https://www.bluetooth.com/specifications/specs/core-specification/) |
| IEEE 802.15.4 | Four zero bytes followed by SFD 0xA7 | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| LoRa | Upchirps, sync word (0x34 for public LoRaWAN, 0x12 for private networks), then 2.25 downchirps | [arXiv:2002.08208](https://arxiv.org/abs/2002.08208), [LoRa Alliance](https://resources.lora-alliance.org/technical-specifications) |
| DAB | Null symbol (no signal) followed by a phase reference symbol | [ETSI EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/) |
| MPEG-TS | Byte 0x47 every 188 bytes (periodic synchronization) | [ITU-T H.222.0](https://www.itu.int/rec/T-REC-H.222.0) |
| RDS | Syndrome synchronization over 26-bit blocks (offset words A, B, C, C' and D) | IEC 62106 |
| AX.25, AIS, VDL2 (AVLC), X.25 (LAPB), ISDN (LAPD) | HDLC flag 0x7E, bit stuffing after five ones | [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf), [ITU-T X.25](https://www.itu.int/rec/T-REC-X.25), [Q.921](https://www.itu.int/rec/T-REC-Q.921), ISO/IEC 13239 |
| 802.11b, radar | Barker codes of length 11 or 13 | [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/), R. H. Barker, 1953 |

### Frame boundaries

| Method | Protocols | Standard |
|---|---|---|
| Flags and bit stuffing (HDLC) | AX.25, AIS, VDL2, LAPB, LAPD | ISO/IEC 13239, [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf) |
| Flags and *byte* stuffing (escape 0x7D) | PPP | [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662) |
| END/ESC bytes (0xC0 and 0xDB) | SLIP, KISS (TNC to computer link) | [RFC 1055](https://www.rfc-editor.org/rfc/rfc1055), [KISS](http://www.ax25.net/kiss.aspx) |
| Length in header | LoRa (explicit header), Bluetooth LE, IEEE 802.15.4 (PHR), Wireless M-Bus (L field) | See standards above |
| Fixed length after sync | POCSAG (one sync word and eight two-word frames per batch), DMR burst (264 bits), CCSDS frames | [M.584](https://www.itu.int/rec/R-REC-M.584), [TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/), [CCSDS 132.0-B](https://ccsds.org/Pubs/132x0b3.pdf) |
| Bit stuffing for clock recovery | USB (after six ones), CAN (after five identical bits) | [USB 2.0](https://www.usb.org/document-library/usb-20-specification), ISO 11898-1 |
| IP packets in a broadcast stream | ULE over MPEG-TS, GSE over DVB-S2 | [RFC 4326](https://www.rfc-editor.org/rfc/rfc4326), [RFC 7280](https://www.rfc-editor.org/rfc/rfc7280), [RFC 4259](https://www.rfc-editor.org/rfc/rfc4259) |
| Space packets | TM transfer frames followed by Space Packets | [CCSDS 132.0-B](https://ccsds.org/Pubs/132x0b3.pdf), [CCSDS 133.0-B](https://public.ccsds.org/Pubs/133x0b2e2.pdf) |

## References

### Standards and RFCs

- [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662), *PPP in HDLC-like Framing*, explains flags, escaping and FCS-16/32 with table-based example code.
- [RFC 1055](https://www.rfc-editor.org/rfc/rfc1055) (SLIP) and [KISS](http://www.ax25.net/kiss.aspx) describe special-byte delimiters.
- [RFC 3385](https://www.rfc-editor.org/rfc/rfc3385) analyzes error detection for CRC selection.
- [RFC 4326](https://www.rfc-editor.org/rfc/rfc4326), [RFC 7280](https://www.rfc-editor.org/rfc/rfc7280) and [RFC 4259](https://www.rfc-editor.org/rfc/rfc4259) cover IP over MPEG-2 TS and DVB-S2.
- [ITU-T X.25](https://www.itu.int/rec/T-REC-X.25) (LAPB) and [Q.921](https://www.itu.int/rec/T-REC-Q.921) (LAPD) describe ITU variants of HDLC. See also ISO/IEC 13239 (HDLC, paid).
- [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) covers the ASM, [132.0-B](https://ccsds.org/Pubs/132x0b3.pdf) covers TM frames and [133.0-B](https://public.ccsds.org/Pubs/133x0b2e2.pdf) covers Space Packets.

### CRC papers and catalogs

- R. Williams, [*A Painless Guide to CRC Error Detection Algorithms*](http://www.ross.net/crc/download/crc_v3.txt), describes the Rocksoft parameter model used by `frame::Crc`.
- The [RevEng catalog](https://reveng.sourceforge.io/crc-catalogue/all.htm) lists parameters and check values for over 100 CRCs and supplies the test vectors.
- P. Koopman, [CRC Polynomial Zoo](https://users.ece.cmu.edu/~koopman/crc/), and Koopman & Chakravarty, “Cyclic redundancy code (CRC) polynomial selection for embedded networks,” 2004 — [doi:10.1109/DSN.2004.1311885](https://doi.org/10.1109/DSN.2004.1311885).
