# modlib

modlib is a streaming radio signal processing library for Rust. Extract an IQ channel, generate test signals and demodulate waveforms into audio, symbols or soft bits. Decode line and channel codes, locate frames and interpret radio messages.

The [illustrated scientific atlas](docs/atlas/README.md) covers all six receiver layers in 84 articles, from IQ formats to radio protocols.

## Quick start

From the repository root, try an in-memory QPSK transmission and run the test suite.

```sh
cargo run --locked -p modlib --example qpsk
cargo test --locked --workspace --all-features
```

In a neighboring project, add the local dependency to Cargo.toml. The `io` and `fft` features are independent and disabled by default.

```toml
[dependencies]
modlib = { path = "../modlib/modlib", features = ["io", "fft"] }
```

For mono audio from a centered narrowband FM channel sampled at 32 kS/s, keep the receiver between calls.

```rust
use modlib::{Block, SampleRate, analog::Analog};

let (_, mut rx) = Analog::nbfm().link(SampleRate::new(32_000)?)?;
let mut audio = Vec::new();
for chunk in iq.chunks(1024) {
    rx.process(chunk, &mut audio);
}
```

## Available modulations

| Family | Implemented modes | Receiver output |
|---|---|---|
| Analog | AM, DSB-SC, USB, LSB, CW, PM, narrowband and wideband mono FM | `f32` audio |
| Linear | BPSK, QPSK, OQPSK, M-PSK, DPSK, π/4-DQPSK, square QAM, configurable APSK | Soft bits |
| Continuous phase | 2–256-level FSK, MSK, GMSK, GFSK, RRC shaping | Symbols |
| Audio FSK | Bell 202 and V.23 forward channels | Symbols |
| Pulses | OOK, ASK, PPM, PWM | Symbols |
| Direct sequence | DSSS with a supplied bipolar code | IQ points |
| Multicarrier and spreading, `fft` feature | Pilot-assisted OFDM, orthogonal MFSK, CSS from SF7 to SF12 | OFDM soft bits, MFSK and CSS symbols |

Modems process the waveform. Frame alignment and decoding depend on the protocol.

## Line coding

| Module | Functions |
|---|---|
| `bits` | Pack and unpack bytes MSB or LSB first, invert polarity |
| `line` | NRZ-L, NRZ-M, NRZ-S, IEEE 802.3, Thomas and differential Manchester, polarity detection |
| `line` | Modulo-M differential coding, reflected or custom Gray mapping, DMR and DVB-S2 tables, symbol-to-bit and LLR conversion |
| `charset` | ITA2 with shifts and PSK31 Varicode for all 128 ASCII characters |

Run `cargo run --locked -p modlib --example varicode` for in-memory text transmission. The [line coding guide](docs/guide/src/codage-ligne.md) explains when to apply differential coding and remap labels.

## Channel coding

The `fec` module provides the following transforms and codes without additional Cargo features.

| Application | Blocks |
|---|---|
| Whitening and error dispersion | Fibonacci and Galois LFSRs, additive and self-synchronizing scramblers, block, permutation and Forney interleavers |
| Convolutional coding | Configurable encoder, puncturing, hard, soft or quantized Viterbi inputs, zero termination and tail-biting |
| Block correction | Hamming, SECDED, Golay, BCH, Reed–Solomon with erasures and single-bit CRC syndrome correction |
| Sparse parity checks | LDPC with a supplied matrix, quasi-cyclic representation and normalized min-sum decoding |

The [channel coding guide](docs/guide/src/codage-canal.md) describes parameters and correction limits. Run `cargo run --locked -p modlib --example fec` to recover from a burst of 32 corrupted bytes.

## Framing

The `frame` module finds frame boundaries and checks integrity. It retains data from complete frames that fail their CRC.

| Task | Blocks |
|---|---|
| Read and write binary fields | `bits::BitReader` and `bits::BitWriter` |
| Search hard or soft bits for markers | `SyncDetector` and `SoftSyncDetector` |
| Extract a frame and check its CRC | `FixedFramer`, `LengthFramer` and `Crc` |
| Handle flags, bit stuffing and FCS | `Hdlc` |
| Delimit telemetry frames | `Ccsds` and `TmHeader` |
| Synchronize successive blocks | `BlockSync`, RDS offsets and MPEG-TS packets |

The [framing guide](docs/guide/src/trames.md) covers thresholds, integrity checks and processing order with channel coding. Try `cargo run --locked -p modlib --example hdlc` to send two HDLC frames over a simulated FM link.

## Protocols

The `modlib::proto` module supplies binary fields, BCD, six-bit alphabets, checksums and the `Message` trait. The `modlib-protocols` crate encodes and decodes AX.25/APRS, ADS-B DF17, AIS and RDS messages. Feature `serde` adds JSON, GeoJSON and SigMF metadata export.

```sh
cargo run --locked -p modlib-protocols --example aprs
cargo run --locked -p modlib-protocols --features io --example adsb_iq -- modlib-protocols/tests/fixtures/df17.cu8
```

For a Pluto, [calculate the RX LO offset](docs/guide/src/protocoles.md#receiving-with-a-pluto) before capture. The `pluto_rx` example centers and filters the channel. The following command plans RDS reception at 100 MHz without accessing hardware.

```sh
cargo run --locked --release -p modlib-protocols --features io --example pluto_rx -- --plan rds 4607999 100000000
```

The [protocol guide](docs/guide/src/protocoles.md) lists supported message types, integrity checks and limitations of synthetic signal tests.

## Guides and contributing

- [Extract a channel from an IQ capture](docs/guide/src/frontend.md)
- [Choose and configure a modem](docs/guide/src/modulation.md)
- [Convert symbols to bits and text](docs/guide/src/codage-ligne.md)
- [Correct channel errors](docs/guide/src/codage-canal.md)
- [Find frames in a bitstream](docs/guide/src/trames.md)
- [Interpret radio messages](docs/guide/src/protocoles.md)
- [Complete QPSK example](modlib/examples/qpsk.rs)
- [Layer design and references](docs/couches/README.md)
- [Design plan and decision log](PLAN.md)
- [Changelog](CHANGELOG.md)

The workspace declares Rust 1.85 and edition 2024. Use a recent stable release for tests and benchmarks because some development dependencies require newer Rust. Include tests with changes and check formatting, lints, tests and Rustdoc examples before submitting.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo test --locked --workspace --all-features
cargo doc --locked --workspace --all-features --no-deps
```

## License

[MIT](LICENSE)
