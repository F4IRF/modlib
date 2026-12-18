[Contents](../README.md) · 2.06 · Modulation

# PM · Phase modulation

The message directly changes the angle of the IQ vector while its magnitude remains constant. A faster change in the message causes a larger frequency excursion.

## Principle

Sensitivity k is in radians per audio unit. The receiver accumulates phase differences wrapped into the principal interval, then divides the unwrapped phase by k.

> `z(t) = exp(j k m(t))    ·    Δf(t) = k (dm/dt)/(2π)`

![A sinusoidal phase with a 4 rad peak crosses the ±π bounds of the principal argument.](../figures/pm.svg)

*Figure 2.06 — A sinusoidal phase with a 4 rad peak crosses the ±π bounds of the principal argument.*

## Worked example

For m(t) = sin(2π × 1000 t) and k = 4, instantaneous frequency reaches ±4 kHz. At 48 kS/s the change between neighboring samples stays below 0.524 rad.

## Implementation and limitations

Start in the principal interval and keep phase steps below π. A zero sample has no defined angle. The receiver takes the next valid point as its new reference.

- [`Analog::Pm`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Angle modulation](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L30-32.pdf)

---

[← CW](cw.md) · [Contents](../README.md) · [→ NBFM](nbfm.md)
