# Choosing and configuring a modem

Layer 2 receives complex samples `I + jQ`. Positive frequency rotates counterclockwise in the complex plane. Use the rate **after** the final resampling step as `SampleRate`. For example, the [channel extractor](frontend.md) outputs 32 kS/s.

Try the chain without a capture or hardware from the repository root.

```sh
cargo run --locked -p modlib --example qpsk
```

The [complete example](../../../modlib/examples/qpsk.rs) transmits eight QPSK symbols at 18 kbaud with four samples per symbol, then processes IQ in groups of 37. The recovered symbols are `[0, 1, 3, 2, 0, 3, 1, 2]`.

## Processing a stream or burst

- Keep blocks between calls and use `Block::process` for each read. Each call appends results to the output vector. Use `clear()` once you have consumed them.
- For a locally generated burst, call `LinearMod::drain` or `CpfskMod::drain` once after the last symbol to transmit the filter tail.
- Timing recovery interpolates with an additional half-symbol plus two samples of delay. The linear modulator accounts for this when both ends use the same builder. With clock tracking enabled in CPFSK and ASK, allow extra samples after the payload.
- Call `reset()` at the start of an independent capture. Changing block size needs no reset.

## PSK, QAM and APSK

```rust
use modlib::{Block, Hz, SampleRate, digital::{Linear, LinearDemod}};

let link = LinearDemod::builder()
    .preset(Linear::Qpsk)
    .sample_rate(SampleRate::new(72_000)?)
    .symbol_rate(Hz(18_000.0))
    .rolloff(0.35);
let mut rx = link.build()?;
let mut llr = Vec::new();
rx.process(&iq, &mut llr);
```

The IQ rate must be an integer multiple of the symbol rate. At one sample per symbol, supply constellation points directly. From 2 to 256 samples per symbol, transmitter and receiver use matched root-raised-cosine (RRC) filters. Set excess bandwidth and filter length to match the transmitter. OQPSK requires an even number of samples per symbol.

Labels are `u16` values. LLRs arrive most significant bit first. Negative values favor 1, positive values favor 0 and zero means undecided. To preserve confidence for each bit, retain LLRs and set `noise_variance` to the complex noise variance at the decision point. For APSK, `Constellation::apsk` numbers points by ring. For a specific mapping, pass points in label order to `Constellation::new`.

### Carrier and timing recovery

Without additional settings, the receiver expects aligned timing and carrier. For QPSK close to center frequency, try `.timing(TimingDetector::Gardner, 0.008)` and `.carrier(0.03, 0.0, 0.0)` before `build()`. Import `modlib::sync::TimingDetector`. The last two `carrier` arguments give initial phase in radians and offset in radians per symbol, or `2π × frequency_offset_hz / symbol_rate`.

A known preamble resolves rotational ambiguity. `locked()` indicates EVM below −10 dB after at least 128 decisions. A quarter turn in QPSK can preserve excellent EVM while changing the bits. Check the preamble before interpreting data. For echoes, add an `Equalizer`. Decision-directed operation assumes the first decisions are already reliable enough.

## FSK and pulses

| Signal | Starting point | Check |
|---|---|---|
| 4FSK at 4,800 baud | `Cpfsk::new(4, 0.25).link(fs, 10)` at 48 kS/s | Tones span −1,800 to +1,800 Hz in 1,200 Hz steps. |
| MSK and GMSK | `Cpfsk::msk()` with optional `.gaussian(0.3)` | The coherent path `coherent_msk` assumes carrier correction. For GMSK it approximates the dominant pulse. |
| AFSK at 1,200 baud | `Afsk::BELL_202.link(fs, 40)` or `Afsk::V23.link(fs, 40)` at 48 kS/s | The demodulator takes real audio, for example from an FM receiver. |
| OOK and ASK | `Pulse::Ook` or `Pulse::Ask(4)` | `adaptive` tracks peaks if both extreme levels recur regularly. |
| PPM and PWM | `Pulse::Ppm(2)` or `Pulse::Pwm { short: 2, long: 5 }` | Align symbols first. In PPM the first slot has label 0. PWM widths are in samples. |

The CPFSK modulation index is the adjacent tone spacing divided by the symbol rate. Center tones before the discriminator. To track slow drift, `timing(0.01)` enables Gardner timing on CPFSK frequency levels or OOK and ASK envelopes.

## Analog audio

`Analog::nbfm().link(fs)` creates a mono FM pair with 2,500 Hz deviation. `Analog::wbfm(50e-6)` uses 75 kHz deviation and a 50 µs time constant. Match the constant to the transmitter and choose a sufficient rate such as 240 kS/s. Allow headroom for pre-emphasis.

For conventional AM, retain the carrier during signal conditioning. `Analog::Am` supports envelope or synchronous detection. `Analog::Dsb` handles double sideband with suppressed carrier. For `Usb` and `Lsb`, specify carrier offset in Hz. In CW, set beat pitch and filter cutoff in Hz. For PM, keep phase changes below π radians per sample to avoid ambiguous unwrapping.

## Spreading and OFDM

DSSS expects a user-supplied sequence of −1 or +1 chips and input aligned to the code start. `DsssDespreader` returns one IQ point per period. The following three modes require `fft`.

- **MFSK** — Pair `MfskDemod` with rectangular CPFSK of index 1. Supply at least as many samples per symbol as tones.
- **CSS** — Set IQ rate equal to bandwidth. One symbol contains `2^SF` samples for SF from 7 to 12. Correct carrier and symbol boundaries before demodulation.
- **OFDM** — Set FFT length, prefix and pilot indices. For bursts, `synchronize` looks for the cyclic prefix. `training_sync` looks for identical half-symbols. Convert the estimated offset to Hz using `ω × Fs / (2π)`, correct it with `Mixer`, then supply complete symbols starting at the prefix. See the [acquisition test](../../../modlib/tests/ofdm.rs).

These blocks produce waveforms and decisions. Preambles, frame layout and error correction depend on the protocol.

## Reproducing the measurements

```sh
cargo test --locked --release -p modlib --all-features --test channel -- --nocapture
cargo test --locked -p modlib --features io --test frequency independent_four_tone_cs16_capture
cargo bench --locked -p modlib --all-features --bench modems -- --quick
```

The first test compares error rates in white Gaussian noise against reference curves over 15 points. It uses the nearest-neighbor approximation for 8-PSK and 16-QAM. The QPSK drift test increases from 12,000 to 1,002,000 symbols in optimized builds. The [4FSK capture](../../../modlib/tests/fixtures/generate_4fsk.py) comes from a Python generator independent of the Rust library.
