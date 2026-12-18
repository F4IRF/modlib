[Contents](../README.md) · 2.02 · Modulation

# DSB-SC · Double sideband with suppressed carrier

Multiplication by the message creates two sidebands. For a zero-mean sinusoid, no discrete component remains at the carrier frequency.

## Principle

The sign of m(t) produces a phase reversal of π. A coherent detector projects the signal onto an in-phase real reference to recover the sign.

> `s(t) = cos(2πfₘt) cos(2πf₀t) = [cos(2π(f₀−fₘ)t) + cos(2π(f₀+fₘ)t)]/2`

![Two lines of amplitude 0.5 flank the empty 12 kHz carrier position.](../figures/dsb-sc.svg)

*Figure 2.02 — Two lines of amplitude 0.5 flank the empty 12 kHz carrier position.*

## Worked example

With a 1 kHz message the lines appear at 11 and 13 kHz. A phase error θ scales the recovered message by cos θ. At 60° its amplitude falls by half.

## Implementation and limitations

The receiver uses a second-order Costas detector. A sign ambiguity remains. Magnitude-only detection would return the absolute value of the message.

- [`Analog::Dsb`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Complex envelope](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L25-27prelim.pdf#page=6)

---

[← AM](am.md) · [Contents](../README.md) · [→ USB](usb.md)
