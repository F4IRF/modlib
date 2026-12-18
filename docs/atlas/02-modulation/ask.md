[Contents](../README.md) · 2.24 · Modulation

# ASK · Multiple amplitude levels

Each symbol selects one of M uniformly spaced envelope levels. Four levels carry two bits per symbol.

## Principle

Amplitudes range from zero to one. Once gain is calibrated, the detector compares the mean magnitude to the midpoints between levels.

> `aₖ = k/(M−1)    ·    k̂ = round((M−1)A), clipped to [0,M−1]`

![Three decision thresholds separate four nominal levels.](../figures/ask.svg)

*Figure 2.24 — Three decision thresholds separate four nominal levels.*

## Worked example

For 4-ASK the thresholds are 1/6, 1/2 and 5/6. A mean envelope of 0.62 gives an index near 1.86, hence label 2. At 5 kbaud the raw rate is 10 kbit/s.

## Implementation and limitations

The margin around each level decreases as M increases. Persistent attenuation shifts the classes relative to the thresholds. Test calibration using both extremes.

- [`Pulse::Ask`](../../../modlib/src/digital/pulse.rs) · [Rust tests](../../../modlib/tests/pulses.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html)

---

[← OOK](ook.md) · [Contents](../README.md) · [→ PPM](ppm.md)
