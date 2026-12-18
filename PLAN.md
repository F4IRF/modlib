# Design plan for `modlib`, a Rust demodulation library

> This document records the approved design for development in a private repository. The scope decision of 2026-12-17 in section 8 supersedes earlier plans for restricted components. See the [README](README.md) and [changelog](CHANGELOG.md) for the actual 0.1.0 workspace and implemented features.

## 1. Objective

Build a reusable Rust library for common analog and digital modulations. It accepts IQ samples or real audio and outputs demodulated audio, bits or symbols.

- **Scope.** Cover [layers 1–6](docs/couches/README.md) in both receive (RX) and transmit (TX) directions for each selected modulation and protocol. Include DSP primitives, modulators and demodulators, carrier and clock recovery, line and channel coding, framing, protocols and a channel simulator.
- **Exclusions.** Radio drivers (RTL-SDR, HackRF and others), graphical interfaces and attacks on encryption (TETRA TEA, GSM A5 and similar systems) are outside the library. Standard cryptography with a known key remains possible.
- **Original crate boundary.** Use `modlib` for publishable components and reserve `modlib-restricted` for techniques subject to active patents, proprietary codecs and private correspondence protocols. See section 8.

### Required quality criteria

| Requirement | Verification |
|---|---|
| Code quality | `cargo fmt`, Clippy with `-D warnings` and selected pedantic lints, `#![forbid(unsafe_code)]` |
| No panics from input | Return `Result` or `Option` on failure. Fuzz parsers and demodulators with `cargo-fuzz`. |
| Unit tests | Cover each DSP block and demodulator. Target ≥ 90% line coverage with `cargo-llvm-cov`. |
| Robust functional tests | Modulator → noisy channel → demodulator loop with numerical BER thresholds (section 5) |
| Documentation | `#![deny(missing_docs)]`, one executable doctest per public type and an mdBook guide |
| Clean history | One Conventional Commit per feature or modulation, each passing CI |

## 2. Design principles

- **Pair each demodulator with a generator.** Test each mode without a radio using a synthetic generator → channel → receiver chain. For example, generate a noisy stereo FM broadcast with RDS and verify audio, stereo separation and decoded RDS text.
- **Golden vectors.** Record a digest from a fixed-seed run and compare subsequent outputs against it to detect regressions.
- **Reproducible fuzzing.** Use a fixed seed for mutation-based tests so failures can be reproduced.
- **Input handling.** Code that reads over-the-air data accepts slices, reports failures with `Option` or `Result` and avoids panics.
- **Modularity.** Give each mode its own module and share common functions in the library.
- **Licensing and provenance.** Implement algorithms from standards and the literature, including Proakis, Rice, Lyons, ITU and ETSI. Do not copy or translate GPL code. The project selected the **MIT license** on 2026-12-13 (section 8).

## 3. Architecture

### 3.1 Original two-crate workspace design

The initial Cargo workspace design separated two roles.

- **`modlib`** is the publishable library, organized by module and feature as shown below.
- **`modlib-restricted`** is a private crate following the same layout (`src/<layer>/…`). It may depend on `modlib`. CI should reject the reverse dependency.

The current workspace also includes `modlib-protocols` for public protocol implementations. The tree below records the original proposal.

```text
Cargo.toml                  # [workspace] members = ["modlib", "modlib-restricted"]
modlib-restricted/          # Remove before publication (phase 10)
modlib/
├── Cargo.toml
├── src/
│   ├── lib.rs              # Re-exports, prelude, #![forbid(unsafe_code)], #![deny(missing_docs)]
│   ├── types.rs            # Complex32, SampleRate, Hz (newtypes), Bit, Symbol
│   ├── error.rs            # Error, ConfigError (enums without opaque strings)
│   ├── traits.rs           # Block, Demodulator, Modulator
│   ├── io/                 # IQ readers and writers for cu8, cs8, cs16, cf32, WAV (feature "io")
│   ├── dsp/                # nco, mixer, fir, firdes, iir, agc, dc_block, resample,
│   │                       # hilbert, fft, goertzel, pll, costas, timing (gardner, mm), slicer, correlator
│   ├── analog/             # am, fm, pm, ssb, dsb, cw
│   ├── digital/
│   │   ├── ask.rs  fsk.rs  afsk.rs  msk.rs  gmsk.rs  ppm.rs
│   │   ├── psk.rs  dpsk.rs  qam.rs  oqpsk.rs
│   │   ├── ofdm.rs  css.rs (chirp/LoRa)  dsss.rs
│   │   └── constellation.rs
│   ├── coding/             # nrz, nrzi, Manchester, differential, scramblers, crc, hdlc, viterbi, rs
│   └── sim/                # AWGN, CFO, phase noise, clock offset, multipath (feature "sim")
├── tests/                  # Functional tests for loopback, chunking and golden vectors
│   ├── common/mod.rs       # BER, SNR, seeded RNG, comparators
│   └── data/               # Small reference IQ recordings with verified licenses
├── benches/                # Criterion
├── fuzz/                   # cargo-fuzz
├── examples/               # fm_to_wav.rs, afsk1200_aprs.rs, bpsk_loopback.rs …
└── docs/guide/             # mdBook user guide
```

### 3.2 Proposed core API

```rust
/// A streaming processing block that retains state between calls.
pub trait Block {
    type In: Copy;
    type Out;
    /// Consume all of `input` and append results to `out` without hidden allocations.
    fn process(&mut self, input: &[Self::In], out: &mut Vec<Self::Out>);
    /// Reset internal state, including filters, loops and clocks.
    fn reset(&mut self);
}

/// Convert IQ to `Self::Out`, such as f32 audio, bits or symbols.
pub trait Demodulator: Block<In = Complex32> {
    fn sample_rate(&self) -> SampleRate;
}

/// Matching modulator for tests and signal generation.
pub trait Modulator: Block<Out = Complex32> {}
```

- **Validated builders.** An expression such as `FmDemod::builder().sample_rate(..).deviation(..).build()?` validates the configuration once at construction so `process` can be infallible.
- **Chunk invariance.** Processing a signal in one call or N randomly sized chunks must produce identical output. Test this property for each block.
- **Allocation control.** The caller supplies the output buffer. Once it has sufficient capacity, `process` should allocate nothing.
- **Composition.** Assemble demodulators from `dsp/` primitives and share the implementation.
- **Minimal dependencies.** The original choices were `num-complex` and optional `rustfft` (feature `fft`), with `proptest`, `approx`, `rand` and `rand_chacha` (fixed seeds), `criterion` and `hound` (WAV) for development.
- Declare the minimum supported Rust version (MSRV) and test it in CI. The initial example was Rust 1.75. The current workspace declares 1.85.

## 4. Target modulations

| Family | Modulations | Phase |
|---|---|---|
| Analog | AM (envelope and synchronous), DSB-SC, SSB USB/LSB, CW, NBFM, WBFM with 50/75 µs de-emphasis, PM | 4 |
| Amplitude / pulse | OOK, ASK-n, PPM (ADS-B 1090) | 5 |
| Frequency | 2-FSK, 4-FSK, AFSK (Bell 202, V.23), MSK, GFSK, GMSK | 5 |
| Phase | BPSK, DBPSK, QPSK, DQPSK, π/4-DQPSK, OQPSK, 8-PSK | 6 |
| Amplitude and phase | 16/32/64/256-QAM, 16/32-APSK | 7 |
| Multicarrier / spreading | Generic OFDM (cyclic prefix, Schmidl–Cox synchronization), CSS (LoRa-like), DSSS | 8 |

## 5. Test strategy

1. **Unit tests** in each module under `#[cfg(test)]` should measure FIR frequency response (stopband attenuation ≥ X dB), NCO accuracy (< 1e-6 Hz drift over 10⁶ samples), PLL lock time and steady-state AGC gain. Include empty input, NaNs and extreme values.
2. **Property tests** with `proptest` should check chunk invariance, equivalence of `reset()` and a fresh instance, panic-free processing of arbitrary input and `decode(encode(x)) == x`.
3. **Functional loopback tests** in `tests/` should run each modulation through `seeded random bits → Modulator → simulated channel → Demodulator → BER`.
   - Without noise, require exactly zero BER.
   - With AWGN, compare BER with theory at several Eb/N0 points, for example BPSK at 4, 6 and 8 dB. Target agreement **within ±1 dB**.
   - For robustness, introduce frequency offset (±x% of symbol rate), random phase, clock error (±100 ppm) and mild multipath. Require acquisition and a specified BER threshold.
   - For analog modes, measure the demodulated audio SINAD or SNR against a threshold using a test tone.
4. **Golden vectors** should pair small IQ files with expected output. Use appropriately licensed captures or signals from an **independent** implementation such as GNU Radio to catch errors shared by our own transmitter and receiver.
5. **Fuzzing** with `cargo-fuzz` should cover frame decoders, IQ file readers and demodulators processing noise.
6. **Benchmarks** with `criterion` should track throughput in MS/s per demodulator to detect regressions.
7. **Determinism** requires a fixed seed for each randomized test and a seed report on failure.

## 6. Documentation and open-source project

- **Rustdoc.** Include module theory, equations, ASCII block diagrams, references and an executable example per public type. Build in CI with `RUSTDOCFLAGS="-D warnings"`.
- **GitHub README.** Include CI, crates.io, docs.rs, coverage and license badges, a one-sentence overview, modulation status table, installation, ten-line quick start, guide links, MSRV, contribution instructions and license.
- **User guide.** Plan an mdBook in `docs/guide/` suitable for GitHub Pages with the following chapters.
  1. Read an IQ file and demodulate FM to WAV.
  2. Understand IQ samples, sample rates, blocks and streaming.
  3. Configure and tune each modulation family.
  4. Build a custom chain with DSP primitives.
  5. Test a demodulator with the channel simulator.
  6. Diagnose acquisition failure, clipped audio and high BER.
- **Repository files.** Plan `LICENSE` (MIT), `CHANGELOG.md` (Keep a Changelog), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` and `.github/` issue templates, pull request templates and workflows.
- **GitHub Actions.** Plan formatting, Clippy, tests on Linux, macOS and Windows with stable Rust and the MSRV, documentation, coverage, `cargo-deny` license and vulnerability checks, mdBook and scheduled short fuzz runs on nightly Rust.

## 7. Roadmap

Each phase calls for one or more self-contained commits with code, tests and documentation, passing CI independently. Examples include `feat(dsp): add windowed-sinc FIR designer`, `feat(digital): add GMSK demodulator`, `test(psk): BER loopback against theory` and `docs(guide): FSK chapter`.

| Phase | Scope | Verifiable outcome |
|---|---|---|
| 0. Foundation | `git init`, `cargo new --lib`, lints, CI, LICENSE, CHANGELOG, README and guide outlines | CI passes on the empty project |
| 1. Core | `types`, `error`, `traits`, `io` (cu8/cs8/cs16/cf32/WAV) | IQ file round trips tested |
| 2. DSP primitives | NCO, mixer, FIR design (windowed, RRC, Gaussian), FIR and decimating FIR, biquad, DC blocker, AGC, rational resampler, Hilbert, FFT, Goertzel, PLL, Costas, Gardner, Mueller–Müller, slicer, correlator and sync word detector, power estimator and squelch | One commit per primitive with unit and property tests |
| 3. Channel simulator | AWGN calibrated in Eb/N0, CFO, phase noise, clock offset, multipath, BER/SNR helpers | Reproduce theoretical BPSK BER |
| 4. Analog | AM, DSB, SSB, CW, NBFM, WBFM and PM transmitters and receivers | SINAD tests and `fm_to_wav` example |
| 5. ASK / FSK / pulse | OOK, ASK, 2/4-FSK, AFSK, MSK, GFSK, GMSK, PPM | Loopback BER and robustness tests |
| 6. PSK | BPSK through 8-PSK, differential variants, π/4-DQPSK, OQPSK | BER within ±1 dB of theory and acquisition with CFO |
| 7. QAM / APSK | Constellations, LMS and CMA equalizers | EVM and BER tests |
| 8. Advanced modulation | OFDM, CSS, DSSS | Loopback tests |
| 9. Coding and demonstrations | NRZI, Manchester, scramblers, CRC, HDLC, Viterbi, Reed–Solomon and proposed AX.25/APRS (AFSK1200), POCSAG (FSK) and ADS-B (PPM) examples using recordings subject to section 8 | End-to-end decoding of golden vectors |
| 10. Pre-publication audit | Review each module for patents, trademarks and private correspondence. Remove `modlib-restricted`, add a legal notice to the README and prepare a clean Git history in a new repository or with `git filter-repo`. | The public repository’s `git log --all` contains no files from `modlib-restricted` |
| 11. Release 0.1 | API review, `cargo semver-checks`, public repository, crates.io publication and online guide | `cargo publish` |

### Completion criteria for a modulation

- [ ] Modulator and demodulator with validated builders
- [ ] Unit and property tests covering chunking, reset and absence of panics
- [ ] Functional loopback with numerical BER or SINAD thresholds and robustness tests
- [ ] Rustdoc with theory, references and an executable example
- [ ] Guide page, README table row and CHANGELOG entry
- [ ] Criterion benchmark
- [ ] Atomic commits passing CI

## 8. Decisions and open questions

### Decision log

| Date | Topic | Decision | Implications |
|---|---|---|---|
| 2026-12-13 | Name | **`modlib`** | Recorded as available on GitHub (`F4IRF/modlib`) and crates.io when checked on 2026-12-14. |
| 2026-12-13 | License | **MIT** | Set `license = "MIT"` in `Cargo.toml`, include a root `LICENSE` file and add a License section to the README. Do not copy or translate GPL or LGPL code. Use these projects only as algorithm references or test vector generators. Check dependencies for MIT-compatible licenses (MIT, Apache-2.0, BSD, Zlib, ISC and similar licenses) with `cargo-deny` in CI. The project’s policy reserves actively patented techniques for `modlib-restricted` because MIT has no explicit patent grant. |
| 2026-12-14 | Scope | **Develop every mode in RX and TX** | The initial plan covered all modulations and protocols in the layer notes, pairing each demodulator with a matching modulator. |
| 2026-12-14 | Visibility | **Private GitHub repository** (`F4IRF/modlib`) until publication | Development is private and noncommercial. Keep the original repository private because its history may include removed code. Publish a clean history after phase 10. |
| 2026-12-14 | Isolation | **Separate `modlib-restricted` workspace crate** | Originally reserved for 5G NR polar and LDPC codes, proprietary codecs (AMBE, IMBE, HDC, xHE-AAC), HD Radio and private correspondence decoders (GSM, LTE, TETRA, DMR, P25, pager content). Basic modulations such as FSK, GMSK and π/4-DQPSK remain in `modlib`. CI should ensure that **`modlib` never depends on `modlib-restricted`**. Keep uncertain modules outside the public crate. |
| 2026-12-14 | Testing | **Loopback only** for nonpublic signals | Generate GSM, TETRA, DMR and similar signals with test modulators. Limit real recordings to public signals such as broadcasting, ADS-B, AIS, APRS, amateur radio and weather satellites. |
| 2026-12-14 | Transmission | **Limit over-the-air transmission to amateur radio** under license F4IRF | Use other systems’ modulators only to produce IQ test files. |
| 2026-12-14 | Encryption | **No attacks on encryption** | Exclude code that attacks TETRA TEA, GSM A5 or other ciphers. Decryption with a known or public key remains possible, for example Meshtastic AES. |
| 2026-12-17 | Current scope | **Develop open components only for now.** | Defer patented, proprietary and uncertain modes and protocols. Keep all restricted work local and outside commits, bundles and releases, including related tests, vectors and documentation. Retain the two already tracked `modlib-restricted` files without private code. |

### Open questions

1. Should the library support embedded `no_std` builds or require `std`? Using `no_std` with `alloc` constrains FFT and I/O choices.
2. Should optimization start with portable scalar Rust or include SIMD from the outset?
3. Which modulation families should come first if a specific need arises, such as LoRa or FM?
