[Contents](../README.md) · 1.12 · Front end

# Squelch · Power gate with hysteresis

Squelch mutes samples when power falls too low. Hysteresis prevents repeated opening and closing near the threshold.

## Principle

P is average power in dBFS. Once the gate opens, P must fall to the lower threshold before it closes again.

> `P ≥ H ⇒ open    ·    P ≤ B ⇒ closed    ·    B < P < H ⇒ previous state`

![At −37 dBFS the gate is closed on the way up and open on the way down.](../figures/squelch.svg)

*Figure 1.12 — At −37 dBFS the gate is closed on the way up and open on the way down.*

## Worked example

With H = −35 and B = −40 dBFS, smoothed levels −45, −37, −33, −37, −42 produce closed, closed, open, open, closed. Inserting zeros preserves the sample rate.

## Implementation and limitations

Smoothing delays transitions. Test short bursts to make sure the gate passes the preamble.

- [`Squelch`](../../../modlib/src/dsp/squelch.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · Noise and random variables](https://pysdr.org/content/noise.html)

---

[← Automatic gain control](agc.md) · [Contents](../README.md) · [→ AFC](afc.md)
