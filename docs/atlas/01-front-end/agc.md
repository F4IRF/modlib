[Contents](../README.md) · 1.11 · Front end

# Automatic gain control

Automatic gain control stabilizes the average level at the demodulator input. Separate time constants allow fast attack and slower release.

## Principle

The level l tracks magnitude by exponential smoothing. Set α = 1 − exp(−1/(Fs τ)), choosing τ according to the direction of change. Target A and maximum gain G are linear quantities.

> `l[n] = l[n−1] + α (|x[n]| − l[n−1])    ·    g[n] = min(G, A/l[n])`

![The output returns to 0.5 faster after a rise than after a drop.](../figures/agc.svg)

*Figure 1.11 — The output returns to 0.5 faster after a rise than after a drop.*

## Worked example

A steady magnitude of 0.125 requires a gain of 4 to reach 0.5. The plot uses 1 ms attack and 10 ms release. A sudden level change produces a transient peak.

## Implementation and limitations

Limit G during silence. An excessively fast loop erases ASK amplitude differences and can distort an AM envelope.

- [`Agc`](../../../modlib/src/dsp/agc.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [S. W. Smith, The Scientist and Engineer’s Guide to DSP, chap. 19](https://www.dspguide.com/ch19.htm)

---

[← Impulse noise blanking](blanker.md) · [Contents](../README.md) · [→ Squelch](squelch.md)
