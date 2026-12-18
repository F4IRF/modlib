[Contents](../README.md) · 1.05 · Front end

# NCO · Numerically controlled oscillator

A digital oscillator produces the rotating vector that supplies the mixer’s phase reference. Its frequency sets the rotation between successive samples.

## Principle

The model expresses phase φ in radians. The block accumulates fractions of a turn in a wrapping 64-bit register. The first point is 1 + 0j.

> `φ[n+1] = (φ[n] + 2πf/Fs) mod 2π    ·    z[n] = exp(jφ[n])`

![Four successive samples span one counterclockwise revolution.](../figures/nco.svg)

*Figure 1.05 — Four successive samples span one counterclockwise revolution.*

## Worked example

At 8 kS/s a 2 kHz oscillator advances by π/2 per sample. The sequence 1, j, −1, −j repeats every 0.5 ms. A negative frequency reverses the direction.

## Implementation and limitations

Use `tune` to change the rotation rate without a phase jump. Calling `reset` restores the initial phase and can introduce a discontinuity between adjacent blocks.

- [`Nco`](../../../modlib/src/dsp/nco.rs) · [Rust tests](../../../modlib/tests/oscillator.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← CF32](cf32.md) · [Contents](../README.md) · [→ Complex mixing and frequency translation](mixer.md)
