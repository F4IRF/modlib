[Contents](../README.md) · 2.08 · Modulation

# WBFM · Wideband mono FM

A nominal 75 kHz deviation requires a high IQ rate. Transmit pre-emphasis and receive de-emphasis limit high-frequency audio noise.

## Principle

The receive filter follows an exponential with time constant τ. Coefficient p is the discrete pole. The inverse transmit filter emphasizes fast changes in the message.

> `p = exp(−1/(Fs τ))    ·    y[n] = (1−p)x[n] + p y[n−1]`

![The 50 and 75 µs de-emphasis curves differ most at high audio frequencies.](../figures/wbfm.svg)

*Figure 2.08 — The 50 and 75 µs de-emphasis curves differ most at high audio frequencies.*

## Worked example

At 240 kS/s and τ = 50 µs, p is 0.9200. The analog corner 1/(2πτ) is about 3.18 kHz. With unit peak amplitude after pre-emphasis, the largest phase step reaches 1.963 rad.

## Implementation and limitations

Leave headroom before pre-emphasis. For an RDS multiplex, use FM without de-emphasis to preserve the 57 kHz subcarrier until extraction.

- [`Analog::wbfm`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Angle modulation](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L30-32.pdf)

---

[← NBFM](nbfm.md) · [Contents](../README.md) · [→ BPSK](bpsk.md)
