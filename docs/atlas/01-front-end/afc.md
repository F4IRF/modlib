[Contents](../README.md) · 1.13 · Front end

# AFC · Frequency offset estimation

Residual carrier frequency rotates all IQ points. The mean phase change between neighbors provides a coarse offset estimate.

## Principle

Multiplication by the previous point’s conjugate removes the initial phase. Summing complex products before taking the argument avoids averaging angles near ±π directly.

> `R₁ = Σ x[n] conj(x[n−1])    ·    f̂ = Fs arg(R₁)/(2π)`

![A 45° phase advance per sample corresponds to one eighth of the sample rate.](../figures/afc.svg)

*Figure 1.13 — A 45° phase advance per sample corresponds to one eighth of the sample rate.*

## Worked example

At 8 kS/s a rotation of π/4 gives +1 kHz. Pass this value to the mixer to center the carrier. The block produces one estimate per nonoverlapping window.

## Implementation and limitations

The method assumes a dominant carrier or symmetric narrowband modulation. Zero or nonfinite correlation yields `None`. Two equally strong channels can give an estimate between them.

- [`Afc`](../../../modlib/src/dsp/afc.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Synchronization](https://pysdr.org/content/sync.html)

---

[← Squelch](squelch.md) · [Contents](../README.md) · [→ Mean power and level in dBFS](power.md)
