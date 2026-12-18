[Contents](../README.md) · 2.19 · Modulation

# GFSK · Gaussian frequency shaping

A Gaussian low-pass filter smooths frequency transitions before phase integration. The BT product controls the time spread of the response.

## Principle

B is the half-power frequency and T the symbol period. Gaussian kernel g, normalized to unit sum, filters the rectangular frequency commands f.

> `g(t) ∝ exp[−2(πBt)²/ln 2]    ·    f_inst = g ∗ f`

![With BT = 0.5 the binary frequency steps become continuous transitions.](../figures/gfsk.svg)

*Figure 2.19 — With BT = 0.5 the binary frequency steps become continuous transitions.*

## Worked example

At 10 kbaud with h = 0.8 the target levels are ±4 kHz and B = 5 kHz. An isolated bit between two opposite bits has less time to reach its plateau.

## Implementation and limitations

The filter spans four symbols. Lower BT increases memory between neighbors. The plot compensates for delay to compare transitions at the same instant.

- [`Cpfsk::gaussian`](../../../modlib/src/digital/cpfsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [Hewlett-Packard, Digital Modulation in Communications Systems](https://people.iith.ac.in/tbr/teaching/docs/DigitalModulation-WhitePaper.pdf)

---

[← MSK](msk.md) · [Contents](../README.md) · [→ GMSK](gmsk.md)
