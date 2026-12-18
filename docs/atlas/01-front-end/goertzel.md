[Contents](../README.md) · 1.17 · Front end

# Goertzel · Measuring a single frequency

When only a few audio frequencies matter, one recurrence per frequency measures their power over N real samples.

## Principle

Set ω = 2πf/Fs and initialize both states to zero. After N updates, the last two states u and v give normalized power.

> `s[n] = x[n]+2 cos(ω)s[n−1]−s[n−2]    ·    P = (u²+v²−2uv cos ω)/N²`

![At 2 kHz the detector response peaks at 0.25 for a unit cosine.](../figures/goertzel.svg)

*Figure 1.17 — At 2 kHz the detector response peaks at 0.25 for a unit cosine.*

## Worked example

At Fs = 8 kHz the samples 1, 0, −1, 0 span one period. The +2 kHz spectral coefficient is 2 and its normalized power is (2/4)². The plot repeats the pattern over 40 samples.

## Implementation and limitations

Short windows broaden the response. The positive and negative spectral lines of a real signal coincide at DC and Nyquist, where the factor of 1/4 no longer applies.

- [`Goertzel`](../../../modlib/src/dsp/goertzel.rs) · [Rust tests](../../../modlib/tests/measurements.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Frequency domain](https://pysdr.org/content/frequency_domain.html)

---

[← Normalized correlation and preamble detection](correlator.md) · [Contents](../README.md) · [→ Windowed FIR filter design](firdes.md)
