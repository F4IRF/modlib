# Changelog

## 0.1.0 (unreleased)

### Documentation

- English user guides, design references and an illustrated atlas with 84 articles and reproducible SVG figures.

### Layer 6 — Protocols

- Signed and unsigned binary fields, BCD, six-bit alphabets, checksums and the `Message` trait in `modlib::proto`.
- The `modlib-protocols` crate for AX.25 UI frames, APRS positions and status, ADS-B DF17 messages, AIS reports 1–3, 5 and 18, and RDS groups.
- Optional export of messages, GeoJSON points, UTC timestamps and SigMF annotations.
- APRS and ADS-B examples, simulated radio links, an independent synthetic CU8 file, property tests, fuzzing and throughput measurements.

### Layer 5 — Framing

- Binary field readers and writers, 1–64-bit CRCs and verification against 112 RevEng catalog vectors.
- Multiword search using Hamming distance or correlation of soft decisions.
- Fixed and variable frames, reception metadata, synchronization tracking and retention of frames that fail integrity checks.
- HDLC transmission and reception, CCSDS telemetry, cyclic RDS and periodic MPEG-TS synchronization.
- Bell 202 over FM example, noisy-channel tests, parser fuzzing and benchmarks.

### Layer 4 — Channel coding

- Sequence generation, scrambling and interleaving of bits, bytes and soft decisions.
- Convolutional encoder with configurable puncturing and Viterbi decoder for streams and tail-biting blocks.
- Binary extension fields, shortened Reed–Solomon with erasures and CCSDS dual basis, BCH, Hamming, Golay and CRC syndrome correction.
- Generic LDPC with a user-supplied sparse or quasi-cyclic matrix.
- Burst correction example, coding gain measurements in Gaussian noise, capacity tests, benchmarks and fuzzing.

### Layer 3 — Line coding and character sets

- Conversion between bits, bytes and 1–16-bit symbols in either transmission order.
- NRZ, NRZI, Manchester, differential and Gray encoding and decoding with soft decisions and polarity correction.
- DMR and DVB-S2 tables, Manchester violation detection and incomplete word reporting.
- Streaming ITA2 and PSK31 Varicode, text over BPSK example, tests with noise and polarity reversal, AFSK and 4FSK link tests, benchmarks and fuzzing.

### Layer 2 — Modulation and synchronization

- Analog, linear, continuous-phase and pulse modulators and demodulators.
- Audio AFSK, DSSS and, with `fft`, MFSK reception and OFDM and CSS modems.
- Clock and carrier recovery, adaptive equalization, soft decisions, EVM and SNR measurements.
- QPSK example, reference 4FSK capture, noise and clock drift tests, Criterion benchmarks and a fuzz target.

### Layer 1 — Signal conditioning

- Raw IQ stream readers and writers, DSP blocks and a channel extraction example.
