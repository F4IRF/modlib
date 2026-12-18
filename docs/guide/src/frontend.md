# Extract a channel from an IQ recording

The [complete example](../../../modlib/examples/frontend.rs) selects a channel 24 kHz above the capture center. It reads signed 16-bit IQ pairs at 192 kS/s and writes 32-bit floating-point pairs at 32 kS/s. Both streams are raw, little-endian and headerless.

From the repository root, run the example with a file in the correct format.

```sh
cargo run --release -p modlib --features io --example frontend < capture.cs16 > channel.cf32
```

A signal at +25 kHz in the capture should appear at +1 kHz in the output. The result is still IQ. Audio demodulation belongs to layer 2.

## Adapt the chain to a capture

| Block | Example setting | Effect |
|---|---|---|
| `IqFormat::Cs16(Endian::Little)` | 4 bytes per pair | Divides each component by 32,768. |
| `DcBlocker` | 50 Hz | Reduces the DC spike before shifting the channel. |
| `Mixer` | +24,000 Hz | Subtracts 24 kHz from every frequency. |
| `FirDecimator` | 193 taps, 12 kHz cutoff, factor 4 | Limits bandwidth and converts 192 to 48 kS/s. |
| `Resampler` | 2/3 | Converts 48 to 32 kS/s. |
| `Agc` | Target 0.5, 1 ms attack, 10 ms release | Stabilizes the envelope with a maximum gain of 20. |

When changing rates, recalculate the FIR cutoff in cycles per sample as `cutoff_hz / input_rate_hz`. Allow sufficient transition width to reject frequencies that would alias into the channel after decimation. `Resampler::new(L, M)` multiplies the input rate by L/M. Supported ratios range from 1/256 to 256. Use `Resampler::fractional` for a noninteger ratio without a known fraction.

Keep blocks between reads. `Block::process` consumes the whole input slice and appends results to a `Vec`. Clear temporary vectors after use with `clear()`. Call `reset()` for a new capture to clear filter history. At end of file, `IqDecoder::finish()` reports incomplete pairs. Causal filters do not automatically extend the file. Feed zeros at the end if you need the response tail.

## Verify the result

The `raw_iq_to_32_khz_rejects_stronger_alias` test compares the filtered signal against a reference sinusoid before gain control. It compensates for FIR delay (96 samples at 192 kS/s) and resampler delay (60 samples at 48 kS/s). The example test adds DC offset and checks the final gain.

```sh
cargo test -p modlib --features io --test frontend --example frontend
cargo test --workspace --locked --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo doc -p modlib --all-features --no-deps
```

The `io` feature enables byte conversion. Feature `fft` adds `Fft`, `Spectrum` and `Channelizer`. Other DSP blocks require no features. The library declares Rust 1.85. For testing, the locked `proptest` version requires Rust 1.88 or later.
