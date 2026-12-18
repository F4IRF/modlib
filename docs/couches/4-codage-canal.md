# Layer 4 — Channel coding and decoding

The transmitter adds redundancy for forward error correction (FEC), reorders bits to disperse bursts of errors (interleaving) and whitens data to avoid long runs of zeros or ones (scrambling). The receiver reverses the operations in the order specified by the link.

**Input** consists of soft bits (LLRs) or hard bits from layer 3.
**Output** consists of corrected bits or bytes with a success indicator or correction count.

One possible receive chain is shown below.

```
LLRs → Descramble → Deinterleave → Depuncture → Inner decoder (Viterbi / LDPC)
     → Outer deinterleaver → Outer decoder (RS / BCH) → Bits
```

## Frequency of use in 263 decoders

| Block | N/263 | Priority |
|---|---|---|
| Scrambler / LFSR | 92 | P0 |
| Interleaver | 86 | P0 |
| Viterbi | 58 | P0 |
| Reed–Solomon | 39 | P0 |
| Convolutional code | 33 | P0 (paired with Viterbi) |
| LDPC | 28 | P1 |
| BCH | 23 | P1 |
| Golay | 20 | P1 |
| Hamming | 13 | P1 |
| Turbo | 12 | P2 |

Both RS and BCH depend on **GF(2^m) arithmetic**. This makes it a priority for a shared module alongside Viterbi and LDPC.

## Shared implementation targets

### P0

| Block | Configurable features | Target presets | Validation |
|---|---|---|---|
| `fec::Lfsr` | Fibonacci and Galois, configurable polynomial and initial state, up to 64 bits | — | Maximum period for primitive polynomials |
| `fec::Scrambler` | **Additive** (synchronous, XOR with a PN sequence) and **multiplicative** (self-synchronizing) | CCSDS, DVB (1+x¹⁴+x¹⁵), 802.11, G3RUH (9600 baud) | Round trip and resynchronization of multiplicative mode after an error |
| `fec::Interleaver` | **Block** (rows × columns), **convolutional** (Forney, branches × depth) and **permutation** (custom table) | DVB-T (Forney 12×17), bit interleavers | Round trip and dispersion of a burst of length L |
| `fec::ConvEncoder` | Configurable K and polynomials, rate 1/n, custom **puncturing** matrix | K = 7 (171,133) at rates 1/2, 2/3, 3/4, 5/6 and 7/8 for DVB and satellite applications, plus K = 5 and K = 9 | Standard test vectors |
| `fec::Viterbi` | Soft decisions (LLRs), quantized metrics, adjustable traceback depth, zero tail or tail-biting | Same presets | **Measured coding gain** of about 5 dB for K = 7 at rate 1/2 and BER 1e-5 |
| `fec::Gf2m` | Arithmetic in GF(2^m) for m from 3 to 16, log and antilog tables, configurable primitive polynomial | GF(256) with 0x11D and 0x187 | Field axioms (proptest) |
| `fec::ReedSolomon` | (n, k), field polynomial, first consecutive root (*fcr*), primitive element, shortened codes, erasures | CCSDS RS(255,223) with optional dual basis, DVB RS(204,188) | Correct up to t = floor((n−k)/2) errors and test behavior at t+1 |

### P1

| Block | Configurable features | Applications |
|---|---|---|
| `fec::Bch` | Binary code with configurable (n, k, t) built on `Gf2m` | DVB-S2, POCSAG (31,21), TETRA |
| `fec::Ldpc` | User-supplied parity-check matrix (sparse or quasi-cyclic), layered **normalized min-sum** decoder | DVB-S2/T2, 5G, CCSDS AR4JA |
| `fec::Golay` | (23,12) and extended (24,12), syndrome table decoding | P25, DMR, ACARS |
| `fec::Hamming` | Generic (n, k), including (7,4), (15,11) and SECDED | DMR, NXDN, sensors |
| `fec::Crc` for FEC | Single-bit correction using the CRC syndrome | ADS-B (one-bit correction using CRC-24) |

### P2

Turbo codes (CCSDS, 3G), polar codes (5G) and iterative bitwise decoding for BICM.

## Design choices

- **One LLR convention.** A positive `f32` value favors zero. Quantized `i8` inputs support faster decoders.
- **Parameter-driven codes.** A parameter structure defines the code. Preset constants such as `ConvCode::K7_R12_CCSDS` allow new modes without a new function.
- **Viterbi performance.** The K = 7 decoder is expected to be the second most expensive loop after FIR filtering. Keep the butterfly kernel separate so it can later use SIMD (NEON, AVX2).
- **Explicit outcomes.** A result such as `Result<Corrected, Uncorrectable>` carries the data and number of repairs on success and signals detected failures. Beyond the correction radius, a decoder can converge to a different valid codeword.

## Tests

- Use official vectors from the annexes of CCSDS 131.0-B, ETSI EN 300 744 (DVB-T) and EN 302 307 (DVB-S2).
- Compare coded and uncoded BER curves in a simulated channel. Measured coding gain should approach theory.
- Verify correction of t errors and test t+1 patterns for detected failures and possible miscorrections. Inputs must **never cause a panic**.
- Fuzz decoders with arbitrary inputs and inconsistent lengths.

## Protocol requirements

### Convolutional, turbo and polar codes

| Code | Protocols | Standard |
|---|---|---|
| Convolutional K = 7, rate 1/2 (171, 133 octal) with puncturing | DVB-S, DVB-T, IEEE 802.11a/g, CCSDS, Meteor-M LRPT | [EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/), [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/), [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/), [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) |
| Convolutional K = 5, rate 1/2 | GSM (voice and signaling) | [3GPP TS 45.003](https://www.3gpp.org/ftp/Specs/archive/45_series/45.003/) |
| Convolutional K = 9, rates 1/2 and 1/3 | UMTS | [3GPP TS 25.212](https://www.3gpp.org/ftp/Specs/archive/25_series/25.212/) |
| Tail-biting convolutional K = 7, rate 1/3 | LTE (control channels) | [3GPP TS 36.212](https://www.3gpp.org/ftp/Specs/archive/36_series/36.212/) |
| Other convolutional variants | DAB (punctured rate-1/4 mother code), DRM (multilevel coding), TETRA (RCPC), DMR (rate-3/4 trellis code) | [EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/), [ES 201 980](https://www.etsi.org/deliver/etsi_es/201900_201999/201980/), [EN 300 392-2](https://www.etsi.org/deliver/etsi_en/300300_300399/30039202/), [TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| Turbo | UMTS, LTE (data), CCSDS | [TS 25.212](https://www.3gpp.org/ftp/Specs/archive/25_series/25.212/), [TS 36.212](https://www.3gpp.org/ftp/Specs/archive/36_series/36.212/), [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) |
| Polar | 5G NR (control channels) | [3GPP TS 38.212](https://www.3gpp.org/ftp/Specs/archive/38_series/38.212/) |

### Block codes

| Code | Protocols | Standard |
|---|---|---|
| Reed–Solomon (204,188), t = 8 (shortened from (255,239)) | DVB-S, DVB-T, DVB-C | [EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/), [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/), [EN 300 429](https://www.etsi.org/deliver/etsi_en/300400_300499/300429/) |
| Reed–Solomon (255,223), t = 16, interleaving depth 1–8 | CCSDS, Meteor-M LRPT, many satellites | [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) |
| Reed–Solomon (207,187) | ATSC 1.0 | [ATSC A/53](https://www.atsc.org/atsc-documents/a53-atsc-digital-television-standard/) |
| Reed–Solomon (120,110) | DAB+ (audio superframes) | [ETSI TS 102 563](https://www.etsi.org/deliver/etsi_ts/102500_102599/102563/) |
| BCH (31,21) with even parity | POCSAG | [ITU-R M.584](https://www.itu.int/rec/R-REC-M.584) |
| Outer BCH and inner LDPC (64,800- and 16,200-bit frames) | DVB-S2, DVB-T2, DVB-C2 | [EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/), [EN 302 755](https://www.etsi.org/deliver/etsi_en/302700_302799/302755/) |
| BCH (82,61) and (26,12) | 406 MHz Cospas-Sarsat beacons | [C/S T.001](https://www.cospas-sarsat.int/en/documents-pro/system-documents) |
| LDPC | 5G NR (data), Wi-Fi 802.11n/ac/ax, ATSC 3.0, CCSDS AR4JA, FT8 (LDPC (174,91)) | [TS 38.212](https://www.3gpp.org/ftp/Specs/archive/38_series/38.212/), [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/), [ATSC 3.0](https://www.atsc.org/atsc-documents/type/3-0-standards/), [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf), [QEX 2020](https://wsjt.sourceforge.io/FT4_FT8_QEX.pdf) |
| Golay (23,12) and (24,12) | P25, ALE 2G | TIA-102.BAAA, MIL-STD-188-141 |
| Golay (20,8) | DMR (*slot type* field) | [TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| Hamming (7,4), (13,9), (15,11), (16,11,4) | DMR | [TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| Hamming 8/4 and 24/18 | Teletext | [ETSI EN 300 706](https://www.etsi.org/deliver/etsi_en/300700_300799/300706/) |
| Hamming (4/5 to 4/8) | LoRa | [arXiv:2002.08208](https://arxiv.org/abs/2002.08208) |

### Scramblers and interleavers

| Block | Protocols | Standard |
|---|---|---|
| Additive scrambler 1 + x¹⁴ + x¹⁵ (energy dispersal) | DVB-S, DVB-T, DVB-C | [EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/), [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/) |
| Scrambler 1 + x⁴ + x⁷ | IEEE 802.11, Bluetooth LE whitening | [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/), [Bluetooth Core](https://www.bluetooth.com/specifications/specs/core-specification/) |
| Pseudorandomizer 1 + x³ + x⁵ + x⁷ + x⁸ | CCSDS | [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf) |
| Multiplicative scrambler 1 + x¹² + x¹⁷ | G3RUH 9600 baud packet radio, CubeSats | [G3RUH, AMSAT](https://www.amsat.org/amsat/articles/g3ruh/109.html) |
| Self-synchronizing scrambler x⁴³ + 1 | PPP over SONET/SDH | [RFC 2615](https://www.rfc-editor.org/rfc/rfc2615) |
| LFSR whitening | LoRa, IEEE 802.15.4g, Wireless M-Bus | [arXiv:2002.08208](https://arxiv.org/abs/2002.08208), [IEEE 802.15.4](https://standards.ieee.org/ieee/802.15.4/7029/) |
| Forney convolutional interleaver (I = 12, M = 17) | DVB-S, DVB-T, DVB-C | [EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/) |
| Time interleaving over 16 frames | DAB | [EN 300 401](https://www.etsi.org/deliver/etsi_en/300400_300499/300401/) |
| Diagonal interleaving | GSM | [TS 45.003](https://www.3gpp.org/ftp/Specs/archive/45_series/45.003/) |
| Bit, cell and time interleavers | DVB-T2, ATSC 3.0 | [EN 302 755](https://www.etsi.org/deliver/etsi_en/302700_302799/302755/) |
| Diagonal interleaver | LoRa | [arXiv:2002.08208](https://arxiv.org/abs/2002.08208) |

### Packet-level FEC (IETF RFCs)

These codes protect whole packets. They suit links that deliver a complete packet or lose it, such as DVB-NIP file delivery, ATSC 3.0 (ROUTE) and multicast. They are P2 for `modlib`.

| RFC | Scope |
|---|---|
| [RFC 5052](https://www.rfc-editor.org/rfc/rfc5052) | FEC Building Block, the common framework |
| [RFC 5510](https://www.rfc-editor.org/rfc/rfc5510) | Reed–Solomon FEC schemes that can reuse `Gf2m` and `ReedSolomon` |
| [RFC 5170](https://www.rfc-editor.org/rfc/rfc5170) | LDPC *staircase* and *triangle* schemes |
| [RFC 5053](https://www.rfc-editor.org/rfc/rfc5053), [RFC 6330](https://www.rfc-editor.org/rfc/rfc6330) | Raptor and RaptorQ fountain codes |
| [RFC 6363](https://www.rfc-editor.org/rfc/rfc6363), [RFC 6865](https://www.rfc-editor.org/rfc/rfc6865), [RFC 8681](https://www.rfc-editor.org/rfc/rfc8681) | FECFRAME, simple Reed–Solomon and sliding-window RLC codes |
| [RFC 5109](https://www.rfc-editor.org/rfc/rfc5109) | XOR FEC for RTP |
| [RFC 5775](https://www.rfc-editor.org/rfc/rfc5775), [RFC 6726](https://www.rfc-editor.org/rfc/rfc6726) | ALC and FLUTE for file delivery with FEC in DVB-NIP and IP broadcasting |

## References

### Standards

- [CCSDS 131.0-B](https://ccsds.org/Pubs/131x0b5.pdf), *TM Synchronization and Channel Coding*, covers convolutional codes, RS, turbo codes, LDPC, the ASM and the randomizer. The Green Book [CCSDS 130.1-G](https://ccsds.org/Pubs/130x1g3e1.pdf) provides an introduction.
- [ETSI EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/) (DVB-T) gives detailed tables for the complete sequence of scrambling, RS, Forney interleaving and punctured convolutional coding.
- [ETSI EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/) (DVB-S2) covers BCH and LDPC.
- 3GPP [TS 45.003](https://www.3gpp.org/ftp/Specs/archive/45_series/45.003/), [TS 36.212](https://www.3gpp.org/ftp/Specs/archive/36_series/36.212/) and [TS 38.212](https://www.3gpp.org/ftp/Specs/archive/38_series/38.212/) specify GSM, LTE and 5G channel coding.

### Foundational papers

- I. Reed & G. Solomon, “Polynomial codes over certain finite fields,” 1960 — [doi:10.1137/0108018](https://doi.org/10.1137/0108018).
- R. Gallager, “Low-density parity-check codes,” 1962 — [doi:10.1109/TIT.1962.1057683](https://doi.org/10.1109/TIT.1962.1057683).
- A. Viterbi, “Error bounds for convolutional codes and an asymptotically optimum decoding algorithm,” 1967 — [doi:10.1109/TIT.1967.1054010](https://doi.org/10.1109/TIT.1967.1054010).
- G. D. Forney, “Burst-correcting codes for the classic bursty channel” (interleaver), 1971 — [doi:10.1109/TCOM.1971.1090719](https://doi.org/10.1109/TCOM.1971.1090719).
- G. D. Forney, “The Viterbi algorithm,” 1973 — [doi:10.1109/PROC.1973.9030](https://doi.org/10.1109/PROC.1973.9030).
- C. Berrou, A. Glavieux, P. Thitimajshima, “Near Shannon limit error-correcting coding and decoding: turbo-codes,” 1993 — [doi:10.1109/ICC.1993.397441](https://doi.org/10.1109/ICC.1993.397441).
- E. Arıkan, “Channel polarization” (polar codes), 2009 — [doi:10.1109/TIT.2009.2021379](https://doi.org/10.1109/TIT.2009.2021379).

### Books

S. Lin & D. Costello, *Error Control Coding*. T. Moon, *Error Correction Coding*.

### Existing implementations

| Project | License | Potential use |
|---|---|---|
| [libfec, Phil Karn KA9Q](http://www.ka9q.net/code/fec/) | LGPL | Historical SIMD Viterbi and CCSDS RS reference, comparison vectors |
| [liquid-dsp](https://github.com/jgaeddert/liquid-dsp) | MIT | Convolutional codes, RS, Golay, Hamming and interleavers |
