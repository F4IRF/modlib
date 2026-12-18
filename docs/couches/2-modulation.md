# Layer 2 — Modulation and demodulation

A demodulator recovers information from the amplitude, frequency or phase of a waveform, or a combination of these. Digital receivers also recover the carrier frequency and phase and determine when to sample each symbol.

**Input** is clean `Complex32` IQ from layer 1 at N samples per symbol.
**Output** is `f32` audio for analog modes or symbol indices or **soft bits (LLRs)** for digital modes.

## Frequency of use in 263 decoders

| Modulation | N/263 | Modulation | N/263 |
|---|---|---|---|
| AM (envelope) | 68 | 4FSK / C4FM | 24 |
| QPSK | 62 | π/4-DQPSK | 21 |
| FM (discriminator) | 58 | MSK | 19 |
| BPSK | 55 | DSSS | 18 |
| FSK | 49 | SSB | 17 |
| GMSK / GFSK | 40 | AFSK | 16 |
| QAM | 38 | OQPSK | 14 |
| OFDM | 38 | MFSK | 13 |
| 8PSK | 31 | OOK | 11 |
| LoRa / CSS | 30 | APSK | 10 |
| | | PPM | 6 (including ADS-B) |

The survey found 38 mentions of equalizers, 19 of Gardner timing recovery, 14 of PLLs and 12 of Costas loops.

## Four general-purpose engines

About twenty modulation types share **four engines**. Each mode selects a **preset** for the relevant engine.

### Engine A — Linear constellations

BPSK, QPSK, 8PSK, OQPSK, π/4-DQPSK, 16/64/256-QAM and 16/32-APSK form the largest family, accounting for about half of the digital modulation mentions.

```
IQ → Matched filter (RRC) → Timing recovery (Gardner / M&M) → Carrier recovery (Costas / decision-directed)
   → Optional equalizer → Demapping → LLRs
```

Presets specify the **constellation table** (points and Gray labels), roll-off α and carrier loop phase detector (Mth power for M-PSK, decision-directed for QAM). Two variants add a half-symbol delay for OQPSK or a π/4 rotation per symbol.

| Preset | Constellation | Special features |
|---|---|---|
| BPSK | 2 points | Order-2 Costas loop |
| QPSK | 4 points, Gray | Order-4 Costas loop |
| OQPSK | 4 points | Q delayed by T/2 |
| π/4-DQPSK | 8 alternating points | Differential detection, no absolute phase recovery required |
| 8PSK | 8 points, Gray | |
| M-QAM | Square grid of M points | Decision-directed loop, equalizer recommended |
| APSK | Rings (DVB-S2) | Configurable radii |

### Engine B — Continuous phase (CPFSK family)

FSK, 4FSK/C4FM, MFSK, MSK, GMSK, GFSK and AFSK account for about **one third** of mentions. Key parameters include **M** (tone count), **h** (modulation index) and **BT** (bandwidth–time product for optional Gaussian filtering).

| Preset | M | h | Pulse shaping | Applications |
|---|---|---|---|---|
| 2-FSK | 2 | Adjustable | None | POCSAG, RTTY |
| MSK | 2 | 0.5 | None | |
| GMSK | 2 | 0.5 | Gaussian BT 0.3 | GSM, AIS (BT 0.4) |
| GFSK | 2 | Adjustable | Gaussian | Bluetooth, sensors |
| 4FSK / C4FM | 4 | | RRC / sinc | DMR, P25, dPMR |
| AFSK | 2 | | None | Bell 202 uses FM demodulation followed by FSK on the audio |
| MFSK | 8–64 | | None | Olivia, JT/FT8 (FFT per symbol) |

A generic receiver uses an FM discriminator (phase derivative), matched filter, timing recovery and an M-level decision. Noncoherent reception uses a filter bank or FFT for MFSK and weak signals. Coherent reception can treat MSK and GMSK as forms of OQPSK.

### Engine C — Analog waveforms

| Preset | Demodulator |
|---|---|
| AM | Envelope `abs(z)` followed by a DC blocker, or synchronous detection with a PLL |
| DSB-SC | Costas PLL followed by real-part extraction |
| SSB (USB/LSB) | Frequency translation followed by real-part extraction, optional Hilbert transform |
| CW | Beat frequency oscillator (BFO) followed by a narrow filter |
| NBFM / WBFM | Discriminator `arg(z[n]·z*[n−1])` followed by 50/75 µs de-emphasis |
| PM | Unwrapped phase |

Engines B and C share the **FM discriminator**, the most widely reused modulation block.

### Engine D — Pulses and on-off keying

OOK, ASK, PPM (ADS-B) and Manchester over OOK (433 MHz sensors) use an envelope detector, an adaptive threshold and pulse width measurements. This simple engine covers many consumer devices.

### Specialized engines (P1)

| Engine | Processing | Reason for separate development |
|---|---|---|
| OFDM | Schmidl–Cox or cyclic prefix synchronization, FFT, pilot-based channel estimation, then engine A demapping | DVB-T, DAB and Wi-Fi each specify their own pilots and frame layout. Provide a generic structure. |
| CSS (LoRa) | Dechirp and FFT, SF 7–12 and configurable bandwidth | A single family with substantial demand (30/263) |
| DSSS | Correlate with a PN code, then use engine A | Shares its PN generator with layer 4 (LFSR) |

## Shared implementation targets

### P0 — Common loops and utilities

| Block | Purpose | Used by |
|---|---|---|
| `sync::TimingRecovery` | Gardner, Mueller–Müller and early-late timing, Farrow interpolation | A, B, D |
| `sync::CarrierRecovery` | Costas (orders 2 and 4), decision-directed PLL, Mth-power estimation | A, C |
| `sync::Pll` | Generic second-order loop with bandwidth and damping controls | All loops above |
| `digital::Constellation` | Points, labels, hard decisions and **LLR computation** (max-log) | A, OFDM |
| `analog::FmDiscriminator` | Phase derivative | B, C |
| `digital::Slicer` | M-level decisions with adaptive thresholds | B, D |

### P0 — Engines and presets

`LinearDemod` (A), `CpfskDemod` (B), `AnalogDemod` (C) and `PulseDemod` (D) use the presets above. Each needs a **matching modulator** for loopback tests.

### P1

`Equalizer` (LMS, CMA, decision-directed), `OfdmDemod`, `CssDemod`, `DsssDespreader` and noncoherent FFT demodulation for MFSK.

## Proposed API example

```rust
let mut demod = LinearDemod::builder()
    .preset(Linear::Qpsk)
    .symbol_rate(Hz(18_000.0))
    .sample_rate(SampleRate(72_000.0))
    .rolloff(0.35)
    .build()?;

let mut llr = Vec::new();
demod.process(&iq, &mut llr);       // Soft bits ready for a layer 4 Viterbi decoder
println!("locked = {}, EVM = {:.1} dB", demod.locked(), demod.evm_db());
```

## Layer-specific tests

- **BER curves.** The modulator → AWGN → demodulator loop should match theory within ±1 dB. Use `Q(√(2Eb/N0))` for BPSK and QPSK and the formulas in Proakis for M-PSK, M-QAM and noncoherent FSK.
- **Acquisition.** Apply a frequency offset of ±x% of the symbol rate, random phase and ±100 ppm clock error. Measure time to lock and check that lock holds over 10⁶ symbols.
- **Indicators.** Estimated EVM and SNR should agree with the injected noise.

## Protocol requirements

Each entry gives a potential preset and functional test, grouped by engine.

### Engine A — Linear modulation

| Protocol | Modulation and parameters | Standard |
|---|---|---|
| GPS L1 C/A | Spread BPSK (DSSS), 1.023 Mchip/s, 50 bit/s | IS-GPS-200 (US Coast Guard NAVCEN) |
| Galileo E1 OS | BOC(1,1) / CBOC, 1.023 Mchip/s | [Galileo OS SIS ICD](https://www.gsc-europa.eu/electronic-library/programme-reference-documents) |
| RDS / RBDS | Biphase BPSK at 1187.5 bit/s on a subcarrier at 57 kHz | IEC 62106 (paid), [NRSC-4 (RBDS)](https://www.nrscstandards.org/) |
| PSK31 | BPSK at 31.25 baud, cosine shaping | [ARRL PSK31 specification](https://www.arrl.org/psk31-spec) |
| 406 MHz Cospas-Sarsat beacons | Biphase-L BPSK at 400 bit/s | [C/S T.001](https://www.cospas-sarsat.int/en/documents-pro/system-documents) |
| DVB-S | QPSK, RRC α = 0.35 | [ETSI EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/) |
| DVB-S2 / S2X | QPSK, 8PSK, 16APSK, 32APSK (up to 256APSK in S2X) | [ETSI EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/) |
| Meteor-M LRPT | QPSK or OQPSK at 72 ksym/s | No public standard |
| Iridium | DE-QPSK at 25 ksym/s | Proprietary |
| IEEE 802.15.4 at 2.4 GHz (Zigbee, Thread) | O-QPSK with half-sine pulses, 2 Mchip/s | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| TETRA | π/4-DQPSK at 18 ksym/s | [ETSI EN 300 392-2](https://www.etsi.org/deliver/etsi_en/300300_300399/30039202/) |
| Bluetooth EDR | π/4-DQPSK (2 Mbit/s) and 8DPSK (3 Mbit/s) | [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification/) |
| VDL Mode 2 | D8PSK at 10.5 ksym/s (31.5 kbit/s) | [ETSI EN 301 841-1](https://www.etsi.org/deliver/etsi_en/301800_301899/30184101/), ICAO Doc 9776 |
| HFDL | BPSK, QPSK and 8PSK at 1800 sym/s | ARINC 635 (paid) |
| GSM EDGE | 8PSK | [3GPP TS 45.004](https://www.3gpp.org/ftp/Specs/archive/45_series/45.004/) |
| DVB-C | 16- to 256-QAM | [ETSI EN 300 429](https://www.etsi.org/deliver/etsi_en/300400_300499/300429/), [ITU-T J.83](https://www.itu.int/rec/T-REC-J.83) |
| ATSC 1.0 | 8-VSB (real-valued linear vestigial sideband modulation) | [ATSC A/53](https://www.atsc.org/atsc-documents/a53-atsc-digital-television-standard/) |
| LTE / 5G NR | QPSK through 256-QAM (1024-QAM in NR) on subcarriers | [3GPP TS 36.211](https://www.3gpp.org/ftp/Specs/archive/36_series/36.211/), [TS 38.211](https://www.3gpp.org/ftp/Specs/archive/38_series/38.211/) |
| Telephone modems (teaching examples) | V.22 DPSK at 1200 bit/s, V.26 4-DPSK, V.27 8-DPSK, V.29 QAM at 9600 bit/s, V.32 QAM with TCM | [V.22](https://www.itu.int/rec/T-REC-V.22), [V.26](https://www.itu.int/rec/T-REC-V.26), [V.27](https://www.itu.int/rec/T-REC-V.27), [V.29](https://www.itu.int/rec/T-REC-V.29), [V.32](https://www.itu.int/rec/T-REC-V.32) |

### Engine B — Continuous phase (CPFSK)

| Protocol | Modulation and parameters | Standard |
|---|---|---|
| POCSAG | 2-FSK, ±4.5 kHz, 512, 1200 or 2400 bit/s | [ITU-R M.584](https://www.itu.int/rec/R-REC-M.584) |
| RTTY | 2-FSK, 45.45 baud, 170 Hz shift | [ITU-T S.1](https://www.itu.int/rec/T-REC-S.1) (code) |
| NAVTEX / SITOR-B | 2-FSK, 100 baud, 170 Hz shift | [ITU-R M.540](https://www.itu.int/rec/R-REC-M.540), [M.476](https://www.itu.int/rec/R-REC-M.476), [M.625](https://www.itu.int/rec/R-REC-M.625) |
| Digital selective calling (DSC) | 2-FSK at 100 baud on HF/MF, AFSK at 1200 baud (1300/2100 Hz) on VHF | [ITU-R M.493](https://www.itu.int/rec/R-REC-M.493) |
| V.21 / V.23 modems | 2-FSK at 300 bit/s, 2-FSK at 1200 bit/s (1300/2100 Hz) | [ITU-T V.21](https://www.itu.int/rec/T-REC-V.21), [V.23](https://www.itu.int/rec/T-REC-V.23) |
| APRS / AX.25 on VHF | Bell 202 AFSK, 1200 bit/s, 1200 and 2200 Hz tones on an NBFM carrier | [AX.25 v2.2](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf), [APRS](https://github.com/wb2osz/aprsspec) |
| SAME (NOAA and EAS alerts) | AFSK at 520.83 bit/s, 2083.3 and 1562.5 Hz tones | [47 CFR §11.31](https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-11/subpart-B/section-11.31) |
| ACARS VHF | MSK at 2400 bit/s (1200 and 2400 Hz tones) on an AM carrier | ARINC 618 (paid) |
| GSM | GMSK BT = 0.3 | [3GPP TS 45.004](https://www.3gpp.org/ftp/Specs/archive/45_series/45.004/) |
| AIS | GMSK BT = 0.4, 9600 bit/s | [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371) |
| 9600 baud packet radio and many CubeSats | G3RUH-compatible FSK/GMSK at 9600 bit/s | [G3RUH, AMSAT](https://www.amsat.org/amsat/articles/g3ruh/109.html) |
| Bluetooth LE | GFSK BT = 0.5, h ≈ 0.5 | [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification/) |
| DECT | GFSK BT = 0.5 | [ETSI EN 300 175-2](https://www.etsi.org/deliver/etsi_en/300100_300199/30017502/) |
| Z-Wave | FSK at 9.6 and 40 kbit/s, GFSK at 100 kbit/s | [ITU-T G.9959](https://www.itu.int/rec/T-REC-G.9959) |
| Wi-SUN (802.15.4g SUN-FSK) | 2-FSK and 4-FSK, GFSK | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| Wireless M-Bus (meters) | 2-FSK / GFSK (modes S, T, C) | EN 13757-4 (paid), [OMS](https://www.oms-group.org/) |
| UAT 978 MHz | Binary CPFSK at 1.041667 Mbit/s | RTCA DO-282B (paid) |
| DMR | 4FSK at 4800 sym/s, deviations of ±648 and ±1944 Hz | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| dPMR | 4FSK at 2400 sym/s, 6.25 kHz channel | [ETSI TS 102 658](https://www.etsi.org/deliver/etsi_ts/102600_102699/102658/) |
| NXDN | 4FSK at 2400 or 4800 sym/s | [NXDN Forum](https://www.nxdn-forum.com/) |
| P25 Phase 1 / Yaesu Fusion | C4FM at 4800 sym/s | TIA-102.BAAA (paid) |
| M17 (open amateur radio) | 4FSK at 4800 sym/s, RRC α = 0.5 | [M17 specification](https://spec.m17project.org/) |
| FT8 / FT4 | 8-GFSK at 6.25 baud / 4-GFSK at 20.8 baud | [Franke, Somerville, Taylor, QEX 2020](https://wsjt.sourceforge.io/FT4_FT8_QEX.pdf), [WSJT-X](https://wsjt.sourceforge.io/wsjtx.html) |
| WSPR, JT65, Olivia | 4-FSK, 65-FSK, 32-MFSK | [WSJT-X](https://wsjt.sourceforge.io/wsjtx.html) |
| ALE 2G (military and civilian HF) | 8-FSK at 125 baud | MIL-STD-188-141 |

### Engine C — Analog modulation

| Usage | Emission class (RR, Appendix 1) | Standard |
|---|---|---|
| AM broadcasting (MW, SW) and airband (8.33 and 25 kHz channels) | A3E | [ITU Radio Regulations](https://www.itu.int/pub/R-REG-RR) |
| FM broadcasting (stereo with a 19 kHz pilot and RDS at 57 kHz) | F8E | [ITU-R BS.450](https://www.itu.int/rec/R-REC-BS.450) |
| Marine VHF, mobile radio, PMR446 | F3E (NBFM) | [ITU-R M.1084](https://www.itu.int/rec/R-REC-M.1084) |
| HF SSB (amateur and marine) | J3E (USB/LSB) | [ITU Radio Regulations](https://www.itu.int/pub/R-REG-RR) |
| Morse telegraphy | A1A | [ITU-R M.1677](https://www.itu.int/rec/R-REC-M.1677) |
| Analog television (PAL, SECAM, NTSC) | C3F | [ITU-R BT.1700](https://www.itu.int/rec/R-REC-BT.1700) |
| NOAA APT | 2400 Hz AM subcarrier on an FM carrier | NOAA KLM User's Guide |

### Engine D — Pulses and OOK

| Protocol | Modulation | Standard |
|---|---|---|
| ADS-B / Mode S (1090 MHz) | PPM at 1 Mbit/s, 8 µs preamble | [mode-s.org](https://mode-s.org/decode/), RTCA DO-260B, ICAO Doc 9871 |
| Mode A/C (transponders) | Pulse trains | ICAO Annex 10, vol. IV |
| 433 and 868 MHz sensors and remote controls | OOK, PWM, PPM, Manchester | [rtl_433](https://github.com/merbanan/rtl_433) (catalog of over 200 protocols, GPL) |
| HF RFID | ASK (ISO/IEC 14443 and 15693) | ISO/IEC 14443-2 (paid) |
| Morse (CW) | OOK | [ITU-R M.1677](https://www.itu.int/rec/R-REC-M.1677) |

### Specialized engines

| Protocol | Modulation | Standard |
|---|---|---|
| DAB / DAB+ | OFDM with π/4-DQPSK per carrier (1536 carriers in mode I) | [ETSI EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/) |
| DVB-T | OFDM 2k/8k, QPSK through 64-QAM | [ETSI EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/) |
| DVB-T2 | OFDM 1k to 32k, up to rotated 256-QAM | [ETSI EN 302 755](https://www.etsi.org/deliver/etsi_en/302700_302799/302755/) |
| DRM / DRM+ | OFDM, 4-QAM through 64-QAM | [ETSI ES 201 980](https://www.etsi.org/deliver/etsi_es/201900_201999/201980/) |
| ISDB-T | OFDM with band segmentation (BST-OFDM) | [ARIB STD-B31](https://www.arib.or.jp/english/std_tr/broadcasting/std-b31.html) |
| ATSC 3.0 | OFDM, 8K/16K/32K | [ATSC 3.0 (A/321, A/322)](https://www.atsc.org/atsc-documents/type/3-0-standards/) |
| HD Radio | Hybrid OFDM | NRSC-5 ([NRSC](https://www.nrscstandards.org/)) |
| Wi-Fi 802.11a/g/n/ac | OFDM, BPSK through 256-QAM | [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/) |
| LoRa / LoRaWAN / Meshtastic | CSS, SF 7 to 12, BW of 125, 250 or 500 kHz | [Vangelista 2017](https://doi.org/10.1109/LSP.2017.2762960), [Semtech](https://www.semtech.com/design-support/faq/faq-lora), [LoRa Alliance](https://resources.lora-alliance.org/technical-specifications), [Meshtastic](https://meshtastic.org/docs/) |
| Wi-Fi 802.11b | DSSS with an 11-chip Barker code, and CCK | [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/) |
| IEEE 802.15.4 | DSSS with 32 chips per 4 bits | [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |

## References

### Modulation standards

- [ITU Radio Regulations](https://www.itu.int/pub/R-REG-RR), Appendix 1, covers emission classes.
- [ITU-R SM.1600](https://www.itu.int/rec/R-REC-SM.1600) covers technical identification of digital signals.
- The ITU-T V series ([V.21](https://www.itu.int/rec/T-REC-V.21), [V.22](https://www.itu.int/rec/T-REC-V.22),
  [V.23](https://www.itu.int/rec/T-REC-V.23), [V.26](https://www.itu.int/rec/T-REC-V.26),
  [V.27](https://www.itu.int/rec/T-REC-V.27), [V.29](https://www.itu.int/rec/T-REC-V.29),
  [V.32](https://www.itu.int/rec/T-REC-V.32)) describes simple, well-documented modulations suitable for initial test vectors.
- [CCSDS 401.0-B](https://public.ccsds.org/Pubs/401x0b32.pdf) covers RF modulations for space links (BPSK,
  QPSK, OQPSK, GMSK).

### Foundational papers

- J. P. Costas, “Synchronous communications”, 1956 — [doi:10.1109/JRPROC.1956.275157](https://doi.org/10.1109/JRPROC.1956.275157) (Costas loop).
- K. Mueller & M. Müller, “Timing recovery in digital synchronous data receivers”, 1976 — [doi:10.1109/TCOM.1976.1093326](https://doi.org/10.1109/TCOM.1976.1093326).
- F. Gardner, “A BPSK/QPSK timing-error detector for sampled receivers”, 1986 — [doi:10.1109/TCOM.1986.1096561](https://doi.org/10.1109/TCOM.1986.1096561).
- K. Murota & K. Hirade, “GMSK modulation for digital mobile radio telephony”, 1981 — [doi:10.1109/TCOM.1981.1094985](https://doi.org/10.1109/TCOM.1981.1094985).
- D. Godard, “Self-recovering equalization…” (CMA), 1980 — [doi:10.1109/TCOM.1980.1094608](https://doi.org/10.1109/TCOM.1980.1094608).
- T. Schmidl & D. Cox, “Robust frequency and timing synchronization for OFDM”, 1997 — [doi:10.1109/26.650240](https://doi.org/10.1109/26.650240).
- G. Ungerboeck, “Channel coding with multilevel/phase signals” (TCM), 1982 — [doi:10.1109/TIT.1982.1056454](https://doi.org/10.1109/TIT.1982.1056454).
- L. Vangelista, “Frequency shift chirp modulation: the LoRa modulation”, 2017 — [doi:10.1109/LSP.2017.2762960](https://doi.org/10.1109/LSP.2017.2762960).
- J. Tapparel et al., “An open-source LoRa physical layer prototype on GNU Radio”, 2020 — [arXiv:2002.08208](https://arxiv.org/abs/2002.08208).
- C. W. Farrow, “A continuously variable digital delay element” (Farrow interpolator), ISCAS 1988.

### Books

M. Rice, *Digital Communications: A Discrete-Time Approach* (carrier and timing recovery, chapters 7–8).
J. Proakis, *Digital Communications* (BER curves). Mengali & D'Andrea, *Synchronization Techniques for
Digital Receivers*.

### Existing implementations and catalogs

| Project | License | Potential use |
|---|---|---|
| [liquid-dsp](https://github.com/jgaeddert/liquid-dsp) | MIT | Modems, synchronization and clear documentation |
| [GNU Radio](https://www.gnuradio.org/) | GPL-3 | Independent test vector generation. Do not copy code. |
| [rtl_433](https://github.com/merbanan/rtl_433) | GPL-2 | Catalog of OOK/FSK protocols. Do not copy code. |
| [Signal Identification Wiki](https://www.sigidwiki.com/wiki/Signal_Identification_Guide) | — | Catalog of real signals with audio and IQ recordings |
