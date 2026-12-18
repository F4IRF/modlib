# The modlib scientific atlas

**Contents of the 84 illustrated articles** · [modlib project](../../README.md) · [Layer architecture](../couches/README.md)

How does a radio capture become a readable message? The six layers describe possible receiver operations. Some links skip steps. In telemetry, for example, the receiver may locate the frame marker before correcting channel errors.

![Six receiver layers from IQ samples to messages](figures/chaine.svg)

| Layer | Articles | Scope |
|---|---:|---|
| [1 — Front end](#front-end) | **22 + 4** | 22 signal processing modules and 4 IQ formats |
| [2 — Modulation](#modulation) | **30** | Analog and digital waveforms |
| [3 — Line coding](#line-coding) | **10** | Levels, transitions, labels and characters |
| [4 — Channel coding](#channel-coding) | **7** | Code families and error correction techniques |
| [5 — Framing](#framing) | **6** | Delimiting, synchronization and integrity checks |
| [6 — Protocols](#protocols) | **5** | Fields, units and message interpretation |

Each of the 80 techniques and four file formats has its own article. These counts describe the documentation. A configurable modulation such as QAM covers several constellation sizes.

## Three reading paths

- **Read an APRS position** by following [narrowband FM](02-modulation/nbfm.md), [Bell 202](02-modulation/bell-202.md) tones, [NRZ-S](03-codage-ligne/nrz-s.md), [HDLC](05-trames/hdlc.md), [AX.25](06-protocoles/ax25.md) and [APRS](06-protocoles/aprs.md).
- **Identify an FM station** after [channel selection](01-front-end/offset.md) and [wideband FM demodulation](02-modulation/wbfm.md) without multiplex de-emphasis. [Block syndromes](05-trames/rds-blocs.md) then allow reconstruction of the [RDS station name](06-protocoles/rds.md).
- **Interpret an ADS-B message** from a [CU8 capture](01-front-end/cu8.md). Study [pulse position](02-modulation/ppm.md), [optional syndrome correction](04-codage-canal/crc.md) and [DF17 decoding](06-protocoles/ads-b.md).

## Conventions

- **IQ** denotes the complex signal `x = I + jQ`, with `j² = −1`. Positive frequency rotates a point counterclockwise. Amplitudes are normalized unless a unit is given.
- **Fs** is the sample rate in samples per second. **Rs** is the symbol rate in symbols per second or baud. One symbol lasts `T = 1/Rs`. For M equiprobable symbols with M a power of two, the raw bit rate is `Rb = Rs log₂ M`.
- **LLR** stands for log-likelihood ratio. In modlib, a positive sign favors bit 0 and a negative sign favors bit 1. Zero indicates uncertainty.
- **(n, k)** denotes codeword length and number of information symbols. The **syndrome** summarizes parity checks on the received word. Passing a check does not guarantee recovery of the original message.
- Indices start at zero. Read frame diagrams from left to right. Hexadecimal values represent bytes before serialization unless otherwise stated.

## Front end

| Family | Layer 1 articles |
|---|---|
| IQ formats | [CU8](01-front-end/cu8.md) · [CS8](01-front-end/cs8.md) · [CS16](01-front-end/cs16.md) · [CF32](01-front-end/cf32.md) |
| Tuning and translation | [NCO](01-front-end/nco.md) · [Complex mixing and frequency translation](01-front-end/mixer.md) · [Offset tuning and LO leakage rejection](01-front-end/offset.md) |
| Signal correction | [DC rejection](01-front-end/dc.md) · [IQ imbalance correction](01-front-end/iq-correction.md) · [Impulse noise blanking](01-front-end/blanker.md) |
| Control and tracking | [Automatic gain control](01-front-end/agc.md) · [Squelch](01-front-end/squelch.md) · [AFC](01-front-end/afc.md) |
| Measurement and detection | [Mean power and level in dBFS](01-front-end/power.md) · [Moment-based signal-to-noise ratio](01-front-end/snr.md) · [Normalized correlation and preamble detection](01-front-end/correlator.md) · [Goertzel](01-front-end/goertzel.md) |
| Filters | [Windowed FIR filter design](01-front-end/firdes.md) · [FIR convolution and decimation](01-front-end/fir.md) · [Biquad](01-front-end/biquad.md) |
| Sample rate and quadrature | [CIC](01-front-end/cic.md) · [Polyphase resampling](01-front-end/resample.md) · [Hilbert transform and analytic signals](01-front-end/hilbert.md) |
| Spectral analysis | [FFT](01-front-end/fft.md) · [Welch power spectral density](01-front-end/spectrum.md) · [Polyphase filter bank](01-front-end/channelizer.md) |

## Modulation

| Family | Layer 2 articles |
|---|---|
| Amplitude and sideband | [AM](02-modulation/am.md) · [DSB-SC](02-modulation/dsb-sc.md) · [USB](02-modulation/usb.md) · [LSB](02-modulation/lsb.md) |
| Telegraphy, phase and frequency | [CW](02-modulation/cw.md) · [PM](02-modulation/pm.md) · [NBFM](02-modulation/nbfm.md) · [WBFM](02-modulation/wbfm.md) |
| Absolute phase | [BPSK](02-modulation/bpsk.md) · [QPSK](02-modulation/qpsk.md) · [OQPSK](02-modulation/oqpsk.md) · [M-PSK](02-modulation/m-psk.md) |
| Differential phase | [DPSK](02-modulation/dpsk.md) · [π/4-DQPSK](02-modulation/pi4-dqpsk.md) |
| Amplitude and phase | [Square QAM](02-modulation/qam.md) · [APSK](02-modulation/apsk.md) |
| Continuous phase | [Continuous-phase FSK](02-modulation/fsk.md) · [MSK](02-modulation/msk.md) · [GFSK](02-modulation/gfsk.md) · [GMSK](02-modulation/gmsk.md) |
| Audio tones | [Bell 202](02-modulation/bell-202.md) · [V.23](02-modulation/v23.md) |
| Pulses | [OOK](02-modulation/ook.md) · [ASK](02-modulation/ask.md) · [PPM](02-modulation/ppm.md) · [PWM](02-modulation/pwm.md) |
| Direct sequence | [DSSS](02-modulation/dsss.md) |
| FFT-based modems | [OFDM](02-modulation/ofdm.md) · [Orthogonal MFSK](02-modulation/mfsk.md) · [CSS](02-modulation/css.md) |

## Line coding

| Family | Layer 3 articles |
|---|---|
| Levels and transitions | [NRZ-L](03-codage-ligne/nrz-l.md) · [NRZ-M](03-codage-ligne/nrz-m.md) · [NRZ-S](03-codage-ligne/nrz-s.md) |
| Biphase | [IEEE 802.3 Manchester](03-codage-ligne/manchester-ieee.md) · [Thomas Manchester](03-codage-ligne/manchester-thomas.md) · [Differential Manchester](03-codage-ligne/manchester-diff.md) |
| Labeling and increments | [Differential coding modulo M](03-codage-ligne/differentiel.md) · [Reflected Gray code](03-codage-ligne/gray.md) |
| Characters | [ITA2](03-codage-ligne/ita2.md) · [PSK31 Varicode](03-codage-ligne/varicode.md) |

## Channel coding

| Family | Layer 4 articles |
|---|---|
| Trellis | [Convolutional coding and Viterbi decoding](04-codage-canal/viterbi.md) |
| Binary block codes | [Hamming codes and SECDED parity](04-codage-canal/hamming.md) · [Binary Golay code and 24-bit extension](04-codage-canal/golay.md) · [Binary BCH](04-codage-canal/bch.md) |
| Symbols and erasures | [Reed–Solomon](04-codage-canal/reed-solomon.md) |
| Iterative decoding | [LDPC](04-codage-canal/ldpc.md) |
| Syndrome | [Single-bit correction by CRC syndrome](04-codage-canal/crc.md) |

## Framing

| Family | Layer 5 articles |
|---|---|
| Length-based framing | [Fixed-length frames](05-trames/fixe.md) · [Variable-length frames](05-trames/variable.md) |
| Flags and telemetry | [HDLC](05-trames/hdlc.md) · [CCSDS](05-trames/ccsds.md) |
| Blocks and periodic packets | [RDS](05-trames/rds-blocs.md) · [MPEG-TS](05-trames/mpeg-ts.md) |

## Protocols

| Family | Layer 6 articles |
|---|---|
| Amateur radio | [AX.25](06-protocoles/ax25.md) · [APRS](06-protocoles/aprs.md) |
| Aviation and maritime | [ADS-B 1090ES](06-protocoles/ads-b.md) · [AIS](06-protocoles/ais.md) |
| Broadcasting | [RDS](06-protocoles/rds.md) |

## Reproducing figures and tests

The plots show analytical models or synthetic signals. The matrices and binary fields follow the implementations linked from each article. The figures do not represent over-the-air measurements. The linked Rust tests let you compare the models with the code’s behavior.

The repository includes the SVGs. The [figure generator](../../tools/atlas_figures.py) uses Python 3, NumPy and Matplotlib. Random simulations use fixed seeds. Run the following commands from the repository root.

```sh
python3 tools/atlas_figures.py
cargo test --locked --workspace --all-features
```

Cargo feature `io` enables the four IQ formats. Feature `fft` enables the FFT, Welch spectrum, polyphase filter bank and OFDM, MFSK and CSS modems. The practical guides provide runnable examples, including [channel extraction](../guide/src/frontend.md) and [end-to-end receiver tests](../guide/src/protocoles.md).
