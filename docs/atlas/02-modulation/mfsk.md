[Contents](../README.md) · 2.29 · Modulation · Feature `fft`

# Orthogonal MFSK · FFT tone bank

One of M tones is active during a symbol. Spacing tones by Rs makes the inner product of distinct exponentials zero over T = 1/Rs.

## Principle

The receiver shifts the lowest tone to bin zero, then analyzes the N samples in the symbol. FFT magnitude removes constant initial phase.

> `fₖ = [k−(M−1)/2] Rs    ·    k̂ = arg maxₖ |FFT(shifted x)[k]|`

![For eight tones, shifting by 3.5 bins places the selected tone at bin 5.](../figures/mfsk.svg)

*Figure 2.29 — For eight tones, shifting by 3.5 bins places the selected tone at bin 5.*

## Worked example

At 1 kbaud and 16 kS/s the eight frequencies span −3.5 to +3.5 kHz. The +1.5 kHz tone becomes +5 kHz. A unit-magnitude complex symbol gives FFT magnitude 16 at this bin.

## Implementation and limitations

Enable `fft` and pair the receiver with rectangular CPFSK of index 1. Allow at least M samples per symbol. Frequency drift causes leakage into neighboring bins.

- [`MfskDemod`](../../../modlib/src/digital/mfsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [M. Lichtman, PySDR · Digital modulation](https://pysdr.org/content/digital_modulation.html) · [M. Lichtman, PySDR · Frequency domain](https://pysdr.org/content/frequency_domain.html)

---

[← OFDM](ofdm.md) · [Contents](../README.md) · [→ CSS](css.md)
