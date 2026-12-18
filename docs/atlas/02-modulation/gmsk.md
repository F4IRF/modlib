[Contents](../README.md) · 2.20 · Modulation

# GMSK · Gaussian-filtered MSK

GMSK retains the MSK index of 1/2 and smooths the frequency command with a Gaussian. A transition then contributes to several successive symbols.

## Principle

For signs aₖ = ±1 held over T, filter a(t) with a unit-DC-gain kernel g. Phase is the integral of the resulting angular frequency.

> `f_inst(t) = (Rs/4)(g ∗ a)(t)    ·    φ(t) = 2π ∫ f_inst(u) du + φ₀`

![For an isolated bit, peak frequency decreases as BT falls from 0.5 to 0.3.](../figures/gmsk.svg)

*Figure 2.20 — For an isolated bit, peak frequency decreases as BT falls from 0.5 to 0.3.*

## Worked example

At 9,600 baud and BT = 0.4, the half-power frequency is 3,840 Hz. A long run of ones approaches +2,400 Hz. The plot compares three filters after removing delay.

## Implementation and limitations

The coherent receiver uses a dominant-pulse approximation. Decisions depend on filter memory. Use `drain` to flush the end of a simulated burst.

- [`Cpfsk::msk().gaussian`](../../../modlib/src/digital/cpfsk.rs) · [Rust tests](../../../modlib/tests/frequency.rs) · [Layer guide](../../guide/src/modulation.md)
- [K. Murota and K. Hirade, GMSK, 1981](https://doi.org/10.1109/TCOM.1981.1094985)

---

[← GFSK](gfsk.md) · [Contents](../README.md) · [→ Bell 202](bell-202.md)
