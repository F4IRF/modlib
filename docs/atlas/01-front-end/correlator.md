[Contents](../README.md) · 1.16 · Front end

# Normalized correlation and preamble detection

To find a known N-point sequence p, compare each complete signal window with the reference. Normalization makes the score independent of nonzero constant gain.

## Principle

The complex inner product projects window xₖ onto p. The Cauchy–Schwarz inequality bounds the ratio by one when both energies are positive.

> `ρ[k] = |Σ x[k+n] conj(p[n])| / (‖xₖ‖₂ ‖p‖₂)`

![A phase-shifted copy of a seven-point pattern peaks at start index 12.](../figures/correlator.svg)

*Figure 1.16 — A phase-shifted copy of a seven-point pattern peaks at start index 12.*

## Worked example

Insert [1, 1, 1, −1, −1, 1, −1] multiplied by 2j into a zero background. At alignment, numerator and denominator both equal 14. A threshold of 0.9 retains this peak.

## Implementation and limitations

Magnitude also removes polarity information. An inverted pattern passes. The detector returns overlapping windows, which can be grouped according to the expected burst duration.

- [`Correlator`](../../../modlib/src/dsp/correlator.rs) · [Rust tests](../../../modlib/tests/measurements.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Synchronization](https://pysdr.org/content/sync.html)

---

[← Moment-based signal-to-noise ratio](snr.md) · [Contents](../README.md) · [→ Goertzel](goertzel.md)
