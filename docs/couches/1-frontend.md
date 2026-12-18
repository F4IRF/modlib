# Layer 1 — Front end

The front end conditions raw IQ for the demodulator. It translates the desired channel to 0 Hz, filters out other signals, adjusts the sample rate to a few samples per symbol and stabilizes the level.

**Input** is interleaved `u8`, `i8`, `i16` or `f32` IQ at the radio sample rate (250 kS/s to 20 MS/s).
**Output** is a stream of filtered, centered `Complex32` samples at a chosen rate, typically 4–8 samples per symbol.

```
Raw IQ ─► Conversion ─► DC blocker ─► Mixer (NCO) ─► Channel filter + decimation ─► Resampling ─► AGC ─► Layer 2
                                           ▲                                                      │
                                           └──────────── AFC (frequency correction) ◄──────────────┘
          Parallel measurements include the FFT and spectrum, power and SNR, squelch and a detection correlator.
```

## Frequency of use in 263 decoders

| Block | N/263 | Priority |
|---|---|---|
| FIR filter | 153 | P0 |
| Power / SNR estimation | 148 | P0 |
| FFT | 144 | P0 |
| Correlator | 98 | P0 |
| Decimation | 93 | P0 |
| NCO / mixer | 81 | P0 |
| Resampler | 80 | P0 |
| Gaussian filter | 60 | P0 (FIR design) |
| RRC filter | 55 | P0 (FIR design) |
| Squelch | 27 | P1 |
| AFC | 25 | P1 |
| AGC | 23 | P1 |
| DC blocker | 20 | P1 |
| Hilbert | 9 | P2 |
| Goertzel | 8 | P2 |

Mature SDR receivers group these components in a common DSP library. Recurring examples include RRC filters, resamplers, CIC filters, decimators, FIR dot products, DC rejection, AFC, IQ correction, noise blanking and fast sine and cosine functions.

## Shared implementation targets

### P0

| Block | Purpose | Key parameters | Validation |
|---|---|---|---|
| `io::IqFormat` | Convert cu8 (RTL-SDR), cs8 (HackRF), cs16 and cf32 to `Complex32` | Format, byte order | Exact round trip, extreme values |
| `dsp::Nco` | Phase accumulator oscillator | Frequency (Hz), sample rate | Drift < 1e-6 Hz over 10⁶ samples, spectral purity |
| `dsp::Mixer` | Translate frequency using the NCO | Offset (Hz) | A tone at f moves to f − offset |
| `dsp::firdes` | Design windowed low-pass (Hamming, Blackman, Kaiser), RRC, Gaussian and band-pass filters | Cutoff, transition, attenuation, roll-off α, BT | Meet ripple and rejection targets, check RRC ⊗ RRC for zero ISI |
| `dsp::Fir<T>` | Streaming real or complex FIR | Coefficients | Impulse response, chunk invariance |
| `dsp::FirDecimator` | Polyphase filtering and integer decimation | Factor, coefficients | Match FIR followed by downsampling, check alias rejection |
| `dsp::Resampler` | Rational L/M (polyphase) and fractional resampling | Ratio | Preserve tone frequency, error < −60 dB |
| `dsp::Fft` / `Spectrum` | FFT via `rustfft` and Welch averaged power spectral density | Size, window, averaging | Correct tone bin, Parseval’s theorem |
| `dsp::PowerMeter` / `SnrEstimator` | Average power (dBFS) and SNR (M2M4 and spectral estimators) | Time constant | Estimate within ±1 dB of injected SNR |
| `dsp::Correlator` | Sliding correlation with a known real or complex sequence and threshold | Sequence, threshold | Peak at the expected position, no false positives in the noise fixture |

### P1

| Block | Purpose |
|---|---|
| `dsp::Agc` | Automatic gain control with attack and release time constants |
| `dsp::Squelch` | Mute below a power threshold with hysteresis |
| `dsp::DcBlocker` | Remove the DC spike in direct-conversion radios with a single-pole IIR |
| `dsp::Afc` | Coarse frequency estimation by FFT peak or quadricorrelator |
| `dsp::IqCorrection` | Correct gain and phase imbalance between I and Q |
| `dsp::Cic` | CIC decimator for large factors followed by a compensation FIR |
| `dsp::Biquad` | IIR section for FM de-emphasis or audio filtering |
| `dsp::NoiseBlanker` | Suppress impulsive interference |

### P2

`Hilbert` converts real signals to IQ for applications such as SSB. `Goertzel` detects tones such as DTMF or SELCAL. `Channelizer` uses a polyphase filter bank to extract several channels at once.

## Design choices

- **Generic sample types.** `Fir<f32>` and `Fir<Complex32>` share code through the `Sample` trait.
- **Filter design and execution.** `firdes` returns a `Vec<f32>` of coefficients. `Fir` applies those coefficients or ones supplied by the user.
- **Performance.** The FIR dot product is the main computational loop. Keeping it in `fir_dot` allows later vectorization without changing the rest of the library.
- **Radio independence.** The interface accepts sample arrays from any source.

## Protocol requirements

The protocol determines the filter shape, roll-off, channel width and minimum sample rate.

| Protocol | Front-end requirements | Standard |
|---|---|---|
| DVB-S | RRC filter with α = 0.35 | [ETSI EN 300 421](https://www.etsi.org/deliver/etsi_en/300400_300499/300421/) |
| DVB-S2 / S2X | RRC with α = 0.35, 0.25 or 0.20 (down to 0.05 in S2X), up to tens of Msym/s | [ETSI EN 302 307-1](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/) |
| DMR | RRC with α = 0.2, 4800 sym/s, 12.5 kHz channel | [ETSI TS 102 361-1](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/) |
| TETRA | RRC with α = 0.35, 18 ksym/s, 25 kHz channel | [ETSI EN 300 392-2](https://www.etsi.org/deliver/etsi_en/300300_300399/30039202/) |
| P25 Phase 1 (C4FM) | Raised cosine and inverse sinc filter, 4800 sym/s, 12.5 kHz | TIA-102.BAAA (paid) |
| GSM | Gaussian filter with BT = 0.3, 270.833 kbit/s, 200 kHz channel | [3GPP TS 45.004](https://www.3gpp.org/ftp/Specs/archive/45_series/45.004/) |
| AIS | Gaussian filter with BT = 0.4 at the transmitter, 9600 bit/s, 25 kHz channels at 161.975 and 162.025 MHz | [ITU-R M.1371](https://www.itu.int/rec/R-REC-M.1371) |
| Bluetooth LE | Gaussian filter with BT = 0.5, 1 or 2 Msym/s | [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification/) |
| DECT | Gaussian filter with BT = 0.5, 1.152 Mbit/s | [ETSI EN 300 175-2](https://www.etsi.org/deliver/etsi_en/300100_300199/30017502/) |
| Broadcast FM | ±100 kHz channel, ±75 kHz deviation, biquad de-emphasis of 50 µs (Europe) or 75 µs (Americas) | [ITU-R BS.450](https://www.itu.int/rec/R-REC-BS.450) |
| Marine VHF | NBFM with a 25 kHz channel and squelch | [ITU-R M.1084](https://www.itu.int/rec/R-REC-M.1084) |
| ADS-B / Mode S | 1090 MHz, at least 2 MS/s (0.5 µs pulses), envelope measurement | [mode-s.org](https://mode-s.org/decode/) (free guide), RTCA DO-260B (paid) |
| DTMF / tones | Goertzel tone detection | [ITU-T Q.23](https://www.itu.int/rec/T-REC-Q.23) |
| Recorded signals | cu8 (RTL-SDR), cs8 (HackRF), ci16 and cf32 (SigMF) | [Osmocom RTL-SDR](https://osmocom.org/projects/rtl-sdr/wiki), [HackRF](https://hackrf.readthedocs.io/), [SigMF](https://github.com/sigmf/SigMF) |

## References

### Standards and formats

- [ITU Radio Regulations](https://www.itu.int/pub/R-REG-RR), Appendix 1, gives the official emission designators (A3E, F3E, G1D, J3E and others).
- [ITU-R SM.328](https://www.itu.int/rec/R-REC-SM.328) describes emission spectra and occupied and necessary bandwidths for sizing channel filters.
- [ITU-R SM.1600](https://www.itu.int/rec/R-REC-SM.1600) describes digital signal identification using front-end measurements of spectra, symbol rates and constellations.
- [SigMF](https://github.com/sigmf/SigMF) is an open IQ recording metadata format suitable for test vectors.
- [VITA 49.2 (VRT)](https://www.vita.com/Standards) covers network transport of IQ for professional radios.
- [RFC 2361](https://www.rfc-editor.org/rfc/rfc2361) (WAVE codec registry) and the [Microsoft RIFF format](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-) cover reading and writing audio and stereo IQ WAV files.

### Foundational papers

- F. J. Harris, “On the use of windows for harmonic analysis with the DFT,” *Proc. IEEE*, 1978 — [doi:10.1109/PROC.1978.10837](https://doi.org/10.1109/PROC.1978.10837). A reference on window functions.
- P. Welch, “The use of FFT for the estimation of power spectra,” 1967 — [doi:10.1109/TAU.1967.1161901](https://doi.org/10.1109/TAU.1967.1161901). Averaged power spectral density.
- E. Hogenauer, “An economical class of digital filters for decimation and interpolation” (CIC), 1981 — [doi:10.1109/TASSP.1981.1163535](https://doi.org/10.1109/TASSP.1981.1163535).
- D. Pauluzzi & N. Beaulieu, “A comparison of SNR estimation techniques for the AWGN channel,” 2000 — [doi:10.1109/26.871393](https://doi.org/10.1109/26.871393). The M2M4 estimator.

### Books

R. Lyons, *Understanding Digital Signal Processing* (chapter 5 on FIR, 10 on multirate processing and 13 on practical techniques). F. Harris, *Multirate Signal Processing for Communication Systems*.

### Existing implementations and licenses

| Project | License | Potential use |
|---|---|---|
| [liquid-dsp](https://github.com/jgaeddert/liquid-dsp) ([documentation](https://liquidsdr.org/doc/)) | MIT | Design reference with detailed filter and resampling documentation |
| [rustfft](https://docs.rs/rustfft) | MIT / Apache-2.0 | Direct FFT dependency |
| [GNU Radio](https://www.gnuradio.org/) | GPL-3 | Algorithm reference and independent test vector generator. **Do not copy code.** |
