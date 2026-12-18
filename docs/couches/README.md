# Common building blocks of a radio receiver

A digital receiver processes its input in **layers**. Each layer gives the output of the previous one a higher-level interpretation.

```
Raw IQ ─► 1. Front end ─► 2. Modulation ─► 3. Line coding ─► 4. Channel coding ─► 5. Framing ─► 6. Protocol
          Clean samples   Soft symbols     Raw bits          Corrected bits       Frames        Messages
```

| Layer | Design notes | Input → output |
|---|---|---|
| 1 | [Front end](1-frontend.md) | Raw IQ → filtered IQ centered at the required sample rate |
| 2 | [Modulation](2-modulation.md) | Clean IQ → symbols, soft bits (LLRs) or analog audio |
| 3 | [Line coding](3-codage-ligne.md) | Symbols → raw bits (NRZI, Manchester, differential, Gray) |
| 4 | [Channel coding](4-codage-canal.md) | Raw bits → corrected bits (descrambling, deinterleaving, FEC) |
| 5 | [Framing](5-trame.md) | Corrected bits → delimited and checked frames (synchronization, HDLC, CRC) |
| 6 | [Protocol](6-protocole.md) | Frames → readable messages (AX.25, ADS-B, POCSAG and others) |

These are design targets. For implemented features see the [project overview](../../README.md) and [illustrated atlas](../atlas/README.md).

## Identifying reusable components

Hundreds of decoders share a small set of algorithms. We use three criteria, in order, to decide which ones to implement as generic blocks.

1. **Measured frequency of use.** `tools/mesure_corpus.sh` counts how many of 263 SDR decoders covering over 400 modes mention each block in their source code. Keyword matches provide an approximate ranking. The N/263 counts in these notes come from the survey of 2026-12-13.
2. **Dependencies.** A rarely mentioned block takes priority when other blocks depend on it. For instance, Reed–Solomon and BCH both need GF(2^m) arithmetic.
3. **Generalization.** Several modulations often share **one algorithm with different parameters**. FSK, MSK, GFSK, GMSK, AFSK and C4FM can share a continuous-phase engine. Once the family is implemented, presets select parameters such as M, h and BT.

| Priority | Criterion | Development plan |
|---|---|---|
| **P0 (core)** | Appears in ≥ 15% of decoders or is essential to another P0 block | Implement first, generalize and test thoroughly |
| **P1 (common)** | 5–15% or required for a major modulation family | Second round |
| **P2 (specialized)** | < 5% | Defer or leave to users |

## Shared components at a glance

| Layer | P0 (core) | P1 |
|---|---|---|
| 1. Front end | IQ formats, NCO/mixer, FIR design (windowed, RRC, Gaussian), FIR filtering and decimation, resampling, FFT and spectrum, power/SNR, correlator | AGC, squelch, DC blocker, coarse AFC, IQ correction, CIC |
| 2. Modulation | **Four shared engines** covering linear constellations (PSK, QAM, APSK), continuous phase (FSK, MSK, GMSK, C4FM, AFSK), analog (AM, FM, SSB) and common recovery functions (Gardner/M&M timing, Costas/PLL carrier recovery, LLR output) | OFDM, CSS (LoRa), LMS/CMA equalizer, OOK/PPM |
| 3. Line coding | Binary and M-ary differential coding, Gray, NRZ/NRZI, Manchester, MSB/LSB bit packing | Baudot/ITA2, Varicode |
| 4. Channel coding | Generic LFSR (scramblers, PN), block and convolutional interleavers, convolutional code and soft Viterbi with puncturing, GF(2^m), Reed–Solomon | BCH, LDPC (min-sum), Golay, Hamming |
| 5. Framing | Configurable CRC (Rocksoft model) and catalog, tolerant sync word detector (Hamming distance, polarity), bit reader/writer | HDLC deframer (flags, bit stuffing, FCS), fixed-length frame extractor, CCSDS ASM |
| 6. Protocol | Each protocol needs its own parser. Shared helpers include bit fields, BCD, six-bit ASCII and checksums | A separate crate with demonstration protocols |

About 50 blocks across layers 1–5 cover most physical-layer processing for several hundred modes. Layer 6 accounts for much of the remaining variation.

## Interfaces between layers

The proposed interfaces use a few common types so that blocks can be connected directly.

| Boundary | Data type |
|---|---|
| 1 → 2 | `Complex32` (IQ) or `f32` (real audio) |
| 2 → 3 | `Symbol` (`u8`/`u16` index) or `SoftBit` (`f32` or `i8` LLR) |
| 3 → 4 | `SoftBit` or `Bit` |
| 4 → 5 | `Bit` (a `u8` equal to 0 or 1) or packed bytes |
| 5 → 6 | `Frame { bytes: Vec<u8>, crc_ok: bool, meta: FrameMeta }` |

The `Block` trait in section 3.2 of [the design plan](../../PLAN.md) specifies streaming operation, `reset()` and identical results for any division of the input into chunks.

Preserve **soft bits (LLRs)** from layer 2 to the layer 4 decoder. For Viterbi or LDPC, soft decisions can yield about 2 dB of gain over early hard decisions.

## Reading the design notes

Each chapter covers five topics.

1. The role of the layer and its inputs and outputs.
2. How many decoders mention each component and how that affects priority.
3. P0, P1 and P2 implementation targets, parameters and validation tests.
4. Protocol-specific parameters and standards that provide **presets** and **test vectors** for `modlib`.
5. Standards (ITU, ETSI, 3GPP, IEEE, CCSDS), IETF RFCs, foundational papers with DOIs, books and existing implementations with their licenses.

Links were checked on 2026-12-13. Standards behind paywalls (RTCA, ARINC, TIA, ISO/IEC, IEC) are cited by identifier.

## General references on layering

- [ITU-T X.200](https://www.itu.int/rec/T-REC-X.200) (ISO/IEC 7498-1) defines the OSI model. Layers 1–5 here correspond to its physical layer and the lower part of its data link layer.
- [RFC 1122](https://www.rfc-editor.org/rfc/rfc1122) describes the Internet layers, relevant to layer 6 when a radio link carries IP.
- [ITU-R SM.1600](https://www.itu.int/rec/R-REC-SM.1600) concerns technical identification of digital signals. The same approach underlies these notes. Measure signals, then classify them by modulation, coding and frame structure.
- The [Signal Identification Wiki](https://www.sigidwiki.com/wiki/Signal_Identification_Guide) is a community catalog of real signals.
