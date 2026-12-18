[Contents](../README.md) · 1.14 · Front end

# Mean power and level in dBFS

To compare IQ levels against a common digital reference, average squared magnitude before converting to decibels.

## Principle

The first valid sample initializes P. For time constant τ, set a = exp(−1/(Fs τ)). A unit-magnitude complex exponential defines 0 dBFS here.

> `P[n] = a P[n−1] + (1−a)(I²+Q²)    ·    L = 10 log₁₀ P`

![Smoothed power rises gradually from −12.04 to 0 dBFS after a step in magnitude.](../figures/power.svg)

*Figure 1.14 — Smoothed power rises gradually from −12.04 to 0 dBFS after a step in magnitude.*

## Worked example

Increasing magnitude from 0.25 to 1 multiplies power by 16. After one 5 ms time constant, P reaches about 0.655 or −1.84 dBFS. Steady silence corresponds to −∞.

## Implementation and limitations

Averaging values already in decibels gives a different result. Conversion to dBm also requires analog chain calibration.

- [`PowerMeter`](../../../modlib/src/dsp/power.rs) · [Rust tests](../../../modlib/tests/measurements.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Noise and random variables](https://pysdr.org/content/noise.html)

---

[← AFC](afc.md) · [Contents](../README.md) · [→ Moment-based signal-to-noise ratio](snr.md)
