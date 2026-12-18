[Contents](../README.md) · 2.03 · Modulation

# USB · Upper sideband

One sideband carries all the information in a real message. In the upper sideband each positive audio frequency appears above the reference.

## Principle

Form the analytic signal using the Hilbert transform ℋ. The quadrature component ideally cancels the negative band, then complex rotation translates the signal to f₀.

> `z(t) = [m(t)+jℋ(m)(t)] exp(j2πf₀t)    ·    f = f₀ + fₐ`

![Audio components of 1 and 2.5 kHz appear to the right of the 10 kHz reference.](../figures/usb.svg)

*Figure 2.03 — Audio components of 1 and 2.5 kHz appear to the right of the 10 kHz reference.*

## Worked example

With f₀ = 10 kHz the two lines are at 11 and 12.5 kHz. If the receiver uses a 10.2 kHz reference, the recovered tones drop to 800 and 2,300 Hz.

## Implementation and limitations

Pass the offset within the IQ stream to the constructor in hertz. The transmitter and receiver together add 126 samples of delay. Opposite-sideband rejection is imperfect near DC.

- [`Analog::Usb`](../../../modlib/src/analog/modem.rs) · [Rust tests](../../../modlib/tests/analog.rs) · [Layer guide](../../guide/src/modulation.md)
- [Montana State University, EELE 445 · Complex envelope](https://www.montana.edu/aolson/eele445/lecture_notes/EELE44514_L25-27prelim.pdf#page=6)

---

[← DSB-SC](dsb-sc.md) · [Contents](../README.md) · [→ LSB](lsb.md)
