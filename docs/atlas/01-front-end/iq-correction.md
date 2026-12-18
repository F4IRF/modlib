[Contents](../README.md) · 1.09 · Front end

# IQ imbalance correction

Unequal channel gains and quadrature error turn a pure carrier’s circular trajectory into an ellipse. This distortion creates an image at the opposite frequency.

## Principle

Take I as the reference and model the measurement as Qm = g(Q cos θ + I sin θ). Inverting this relation corrects the quadrature channel.

> `Q = (Qm/g − I sin θ)/cos θ`

![A tilted ellipse with g = 1.3 and θ = 15° becomes a unit circle.](../figures/iq-correction.svg)

*Figure 1.09 — A tilted ellipse with g = 1.3 and θ = 15° becomes a unit circle.*

## Worked example

At I = 1 and Q = 0, Qm is about 0.3365. Dividing by 1.3 and subtracting sin(15°) cancels this component. Supply the constructor with the angle in radians.

## Implementation and limitations

Gain and phase must be known. Near cos θ = 0 the inverse strongly amplifies noise. Static correction cannot track calibration drift.

- [`IqCorrection`](../../../modlib/src/dsp/iq_correction.rs) · [Rust tests](../../../modlib/tests/conditioning.rs) · [Layer guide](../../guide/src/frontend.md)
- [M. Lichtman, PySDR · IQ sampling](https://pysdr.org/content/sampling.html)

---

[← DC rejection](dc.md) · [Contents](../README.md) · [→ Impulse noise blanking](blanker.md)
