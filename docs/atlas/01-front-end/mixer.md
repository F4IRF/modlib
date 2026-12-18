[Contents](../README.md) · 1.06 · Front end

# Complex mixing and frequency translation

A mixer shifts a channel toward zero frequency while preserving carrier spacing and signal magnitude.

## Principle

Multiplying by the conjugate reference subtracts its phase. For an input exponential at f, the output rotates at f − f₀ modulo Fs.

> `y[n] = x[n] exp(−j2π f₀ n/Fs)`

![Spectral lines at 18, 24 and 25 kHz shift together by −24 kHz.](../figures/mixer.svg)

*Figure 1.06 — Spectral lines at 18, 24 and 25 kHz shift together by −24 kHz.*

## Worked example

In a capture at 192 kS/s, a 25 kHz component moves to +1 kHz. A component at 18 kHz moves to −6 kHz. IQ retains the sign of the frequency.

## Implementation and limitations

Mixing leaves adjacent channels present. Apply the channel selection filter before decimation and verify the offset sign with a known carrier.

- [`Mixer`](../../../modlib/src/dsp/mixer.rs) · [Rust tests](../../../modlib/tests/oscillator.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← NCO](nco.md) · [Contents](../README.md) · [→ Offset tuning and LO leakage rejection](offset.md)
