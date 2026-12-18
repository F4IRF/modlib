[Contents](../README.md) · 2.26 · Modulation

# PWM · Pulse width modulation

A pulse begins at every symbol boundary. The transmitted bit determines how many consecutive samples stay high.

## Principle

For a rectangular pulse with constant nonzero amplitude, envelope area divided by peak gives width in samples. Common gain cancels in the ratio.

> `L̂ = Σₙ |x[n]| / maxₙ |x[n]|    ·    threshold = (L_short+L_long)/2`

![Short two-sample and long five-sample pulses share an eight-sample cell.](../figures/pwm.svg)

*Figure 2.26 — Short two-sample and long five-sample pulses share an eight-sample cell.*

## Worked example

With a peak of 0.8 and sum of 4, the estimated width is 5. Above the threshold of 3.5, the block recognizes the long symbol, bit 1. Duty cycle is 62.5%.

## Implementation and limitations

A noise spike increases the denominator and shortens the estimated width. The short width must be positive and the long width cannot exceed the cell duration.

- [`Pulse::Pwm`](../../../modlib/src/digital/pulse.rs) · [Rust tests](../../../modlib/tests/pulses.rs) · [Layer guide](../../guide/src/modulation.md)
- [Eastern Mediterranean University, EEE 360 · Pulse modulation](https://faraday.emu.edu.tr/eaince/ee360/lecture_notes/LECTURE_NOTES_12.pdf#page=1)

---

[← PPM](ppm.md) · [Contents](../README.md) · [→ DSSS](dsss.md)
