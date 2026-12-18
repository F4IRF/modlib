[Contents](../README.md) · 2.07 · Modulation

# NBFM · Narrowband FM

The audio message controls the instantaneous frequency of a constant-magnitude carrier. The voice preset gives 2,500 Hz deviation per audio unit.

## Principle

The argument of the product of one IQ point and the previous point’s conjugate measures phase advance. Convert to hertz and divide by nominal deviation Δf to recover audio.

> `m̂[n] = Fs arg(z[n] conj(z[n−1])) / (2π Δf)`

![At 32 kS/s a unit-amplitude 1 kHz tone varies the phase step between ±0.491 rad.](../figures/nbfm.svg)

*Figure 2.07 — At 32 kS/s a unit-amplitude 1 kHz tone varies the phase step between ±0.491 rad.*

## Worked example

At an instantaneous level of 0.4 the offset is 1,000 Hz and the phase step is π/16. For a 3 kHz audio bandwidth, Carson’s approximation gives 2 × (2.5 + 3) = 11 kHz.

## Implementation and limitations

This preset has flat audio response. Residual carrier offset adds DC at the discriminator output. Phase steps above π are ambiguous.

- [`Analog::nbfm`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Angle modulation](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L30-32.pdf)

---

[← PM](pm.md) · [Contents](../README.md) · [→ WBFM](wbfm.md)
