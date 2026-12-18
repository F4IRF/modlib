[Contents](../README.md) · 2.25 · Modulation

# PPM · Pulse position modulation

Each PPM symbol activates one of M slots. Moving the pulse changes the information without changing its duration or ideal energy.

## Principle

Divide the N samples of a symbol into M intervals of length L. Integrate magnitude in each interval and select the largest sum. Index zero denotes the first slot.

> `L = N/M    ·    k̂ = arg maxₖ Σᵣ |x[kL+r]|,  0 ≤ r < L`

![Symbols 0, 2 and 1 occupy the first, third and second slots respectively.](../figures/ppm.svg)

*Figure 2.25 — Symbols 0, 2 and 1 occupy the first, third and second slots respectively.*

## Worked example

With M = 4 and N = 16 each pulse lasts four samples. For sums 0.2, 0.3, 3.7 and 0.1, the third is largest. The receiver returns 2.

## Implementation and limitations

N must be divisible by M. A delay can spread a pulse across two slots. Verify the protocol’s bit mapping, especially the meaning of the first half-cell in ADS-B.

- [`Pulse::Ppm`](../../../modlib/src/digital/pulse.rs) · [Rust tests](../../../modlib/tests/pulses.rs) · [Layer guide](../../guide/src/modulation.md)
- [Eastern Mediterranean University, EEE 360 · Pulse modulation](https://faraday.emu.edu.tr/eaince/ee360/lecture_notes/LECTURE_NOTES_12.pdf#page=1)

---

[← ASK](ask.md) · [Contents](../README.md) · [→ PWM](pwm.md)
