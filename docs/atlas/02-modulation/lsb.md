[Contents](../README.md) · 2.04 · Modulation

# LSB · Lower sideband

In the lower sideband the RF frequency decreases as audio frequency increases. This spectral reversal determines the demodulation direction.

## Principle

Conjugating the message’s analytic signal at the mixer input reverses the sign of its quadrature component. Translation by f₀ places the components below the reference.

> `z(t) = [m(t)−jℋ(m)(t)] exp(j2πf₀t)    ·    f = f₀ − fₐ`

![The higher audio tone becomes the leftmost line at 7.5 kHz.](../figures/lsb.svg)

*Figure 2.04 — The higher audio tone becomes the leftmost line at 7.5 kHz.*

## Worked example

With a 10 kHz reference, 1 and 2.5 kHz tones produce 9 and 7.5 kHz. A receiver reference 200 Hz too high raises both recovered tones by 200 Hz.

## Implementation and limitations

Test one tone on each side of the reference separately. Swapping I and Q reverses rotation and can interchange the apparent sidebands.

- [`Analog::Lsb`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Complex envelope](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L25-27prelim.pdf#page=6)

---

[← USB](usb.md) · [Contents](../README.md) · [→ CW](cw.md)
