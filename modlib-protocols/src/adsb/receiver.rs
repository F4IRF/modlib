use super::AdsbMessage;
use crate::ProtoError;
use modlib::{
    Block, Complex32, SampleRate, Symbol,
    digital::{Pulse, PulseDemod},
    dsp::firdes::{self, Window},
    fec::{BlockCode, Crc},
};

const PREAMBLE: [u8; 16] = [1, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0];
const SAMPLES: usize = 16 + 112 * 2;
const HALF: usize = 24;
const PHASES: usize = 8;

fn rate() -> SampleRate {
    SampleRate::new(2_000_000).expect("fixed sample rate")
}

impl AdsbMessage {
    /// Appends a synthetic, baseband 2 MS/s DF17 burst to an IQ buffer.
    /// No radio hardware is involved.
    pub fn synthesize(&self, out: &mut Vec<Complex32>) -> Result<(), ProtoError> {
        let data = self.encode()?;
        let mut labels = [0u16; 112];
        for (i, s) in labels.iter_mut().enumerate() {
            // Mode S sends one in the first slot. Pulse labels that slot zero.
            *s = u16::from(1 ^ ((data[i / 8] >> (7 - i % 8)) & 1));
        }
        let (mut tx, _) = Pulse::Ppm(2).link(rate(), 2).expect("two slots");
        out.extend(PREAMBLE.map(|b| Complex32::new(f32::from(b), 0.0)));
        tx.process(&labels, out);
        Ok(())
    }
}

/// One accepted DF17 burst.
///
/// ```
/// use modlib_protocols::adsb::Burst;
/// fn was_repaired(b: &Burst) -> bool {
///     b.errors_fixed != 0
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Burst {
    /// Index of the first preamble sample since reset.
    pub start: u64,
    /// Number of bit corrections, zero or one.
    pub errors_fixed: usize,
    /// Validated message.
    pub message: AdsbMessage,
}

/// Streaming detector for 2 MS/s bursts. Also recognizes a preamble
/// split between adjacent samples and fits the overlapping PPM slots.
/// A windowed sinc interpolator retries band-limited bursts on seven
/// intermediate phases. For a stable carrier the receiver can also estimate
/// and cancel interference from nearby bits. Start indices remain in whole
/// IQ samples. Optional single-bit repair can miscorrect multiple errors.
/// Inspect [Burst::errors_fixed].
///
/// ```
/// use modlib::{Block, Complex32};
/// use modlib_protocols::adsb::AdsbReceiver;
/// let mut hits = vec![];
/// AdsbReceiver::new(false).process(&[Complex32::default(); 300], &mut hits);
/// assert!(hits.is_empty());
/// ```
pub struct AdsbReceiver {
    ring: [Complex32; SAMPLES],
    taps: [[f32; 2 * HALF]; PHASES - 1],
    cursor: usize,
    count: u64,
    rx: PulseDemod,
    crc: Crc,
    repair: bool,
    symbols: Vec<Symbol>,
    rejected: u64,
    last_hit: Option<u64>,
}

impl AdsbReceiver {
    /// Enables or disables one-bit repair. All candidates require valid parity.
    pub fn new(repair: bool) -> Self {
        let (_, rx) = Pulse::Ppm(2).link(rate(), 2).expect("two slots");
        let prototype =
            firdes::low_pass(2 * HALF * PHASES + 1, 0.5 / PHASES as f64, Window::Blackman)
                .expect("fixed interpolation filter");
        Self {
            ring: [Complex32::default(); SAMPLES],
            taps: std::array::from_fn(|p| {
                std::array::from_fn(|i| prototype[i * PHASES + p + 1] * PHASES as f32)
            }),
            cursor: 0,
            count: 0,
            rx,
            crc: Crc::ads_b(),
            repair,
            symbols: Vec::with_capacity(112),
            rejected: 0,
            last_hit: None,
        }
    }
    /// Number of complete preamble candidates rejected since reset.
    pub fn rejected(&self) -> u64 {
        self.rejected
    }
    fn strong_marker(at: impl Fn(usize) -> f32) -> bool {
        let (mut low, mut high) = (0f32, f32::INFINITY);
        for (i, bit) in PREAMBLE.into_iter().enumerate() {
            let power = at(i);
            if !power.is_finite() {
                return false;
            }
            if bit == 0 {
                low = low.max(power);
            } else {
                high = high.min(power);
            }
            if high <= 2.0 * low {
                return false;
            }
        }
        true
    }
    // A single noise peak can break the strict minimum/maximum test.
    // Compare the average powers while still requiring four distinct
    // pulses. The CRC remains mandatory for this weaker preamble.
    fn noisy_marker(power: impl Fn(usize) -> f32) -> bool {
        let peaks = [0, 2, 7, 9].map(&power);
        let mean = peaks.iter().sum::<f32>() * 0.25;
        if !mean.is_normal() || peaks.iter().any(|&p| p < mean * 0.2) {
            return false;
        }
        let mut gaps = 0.;
        for i in [1, 3, 4, 5, 6, 8, 10, 11, 12, 13, 14, 15] {
            let p = power(i);
            if p > mean * 0.6 {
                return false;
            }
            gaps += p;
        }
        gaps < 12. * 0.2 * mean && peaks.iter().all(|&p| 6. * p > gaps)
    }
    fn magnitude(&self, n: usize) -> f32 {
        self.ring[(self.cursor + n) % SAMPLES].norm_sqr().sqrt()
    }
    // A fractional start copies part of each pulse into the next half-slot.
    // Fit only the four known pulses. Require the remaining gaps to be quiet.
    fn split_marker(&self) -> Option<(f32, f32)> {
        let at = |i: usize| self.ring[(self.cursor + i) % SAMPLES].norm_sqr();
        let first = at(0) + at(1);
        if !(first.is_normal() && 6.0 * at(4).max(at(5)).max(at(6)) < first) {
            return None;
        }
        let mut a = 0.0;
        let mut b = 0.0;
        for i in [0, 2, 7, 9] {
            a += self.magnitude(i) * 0.25;
            b += self.magnitude(i + 1) * 0.25;
        }
        let peak = a + b;
        if !peak.is_finite() || a <= 0.075 * peak || b <= 0.20 * peak {
            return None;
        }
        for i in [0, 2, 7, 9] {
            if (self.magnitude(i) - a).abs() > 0.16 * peak
                || (self.magnitude(i + 1) - b).abs() > 0.16 * peak
            {
                return None;
            }
        }
        if [4, 5, 6, 11, 12, 13, 14, 15]
            .iter()
            .any(|&i| self.magnitude(i) > 0.18 * peak)
        {
            return None;
        }
        Some((a, b))
    }
    // Two-state sequence detector. For bit v after u the expected pair is
    // (a*v + b*(1-u), a*(1-v) + b*v). At half a sample the two slots
    // alone are ambiguous. A quiet last preamble slot fixes the initial state.
    fn split_bits(&self, a: f32, b: f32) -> [u8; 112] {
        let mut costs = [f32::INFINITY, 0.0];
        let mut path = [[0u8; 2]; 112];
        for (i, step) in path.iter_mut().enumerate() {
            let x = self.magnitude(16 + 2 * i);
            let y = self.magnitude(17 + 2 * i);
            let prev = costs;
            for v in 0..2 {
                let residual = x - a * v as f32;
                let low = prev[0] + (residual - b).powi(2);
                let high = prev[1] + residual.powi(2);
                step[v] = u8::from(high < low);
                costs[v] = low.min(high) + (y - [a, b][v]).powi(2);
            }
        }
        let mut bit = u8::from(costs[1] < costs[0]);
        let mut bits = [0; 112];
        for (slot, step) in bits.iter_mut().zip(path).rev() {
            *slot = bit;
            bit = step[bit as usize];
        }
        bits
    }
    fn aligned_bits(&mut self) -> [u8; 112] {
        self.rx.reset();
        self.symbols.clear();
        let start = (self.cursor + 16) % SAMPLES;
        if start < self.cursor {
            self.rx
                .process(&self.ring[start..self.cursor], &mut self.symbols);
        } else {
            self.rx.process(&self.ring[start..], &mut self.symbols);
            self.rx
                .process(&self.ring[..self.cursor], &mut self.symbols);
        }
        let mut bits = [0; 112];
        for (dst, &s) in bits.iter_mut().zip(&self.symbols) {
            *dst = 1 ^ s as u8;
        }
        bits
    }
    // Fit a complex, conjugate-symmetric channel to the PPM differences.
    // Each pair carries one pulse, so adding its slots estimates the common
    // phase without knowledge of the bit. Use energy detection instead when
    // this phase is unstable. No parity information enters the estimate.
    fn coherent_bits(pair: impl Fn(usize) -> (Complex32, Complex32)) -> Option<[u8; 112]> {
        let mut reference = Complex32::default();
        let mut total = 0.;
        let mut differences = [Complex32::default(); 112];
        for (i, d) in differences.iter_mut().enumerate() {
            let (x, y) = pair(i);
            reference += x + y;
            total += (x + y).norm();
            *d = x - y;
        }
        if !total.is_normal() || reference.norm() < 0.9 * total {
            return None;
        }
        let axis = reference.conj() / total;
        let soft = differences.map(|z| z * axis);
        let amplitude = soft.iter().map(|z| z.re.abs()).sum::<f32>() / 112.;
        if !amplitude.is_normal() {
            return None;
        }

        // Estimate the response at neighboring symbols from the residual
        // of a first decision. A sloping passband gives opposite quadrature
        // components on either side of the main pulse.
        const SPAN: usize = 3;
        let mut signs = [0.; 112 + 2 * SPAN];
        for (s, z) in signs[SPAN..].iter_mut().zip(soft) {
            *s = z.re.signum();
        }
        let mut taps = [Complex32::default(); SPAN];
        let mut error = [Complex32::default(); 112 + 2 * SPAN];
        for (i, z) in soft.into_iter().enumerate() {
            let j = i + SPAN;
            let residual = z - Complex32::new(amplitude * signs[j], 0.);
            error[j] = residual;
            for (lag, h) in taps.iter_mut().enumerate() {
                let left = signs[j - lag - 1];
                let right = signs[j + lag + 1];
                h.re += residual.re * (left + right);
                h.im += residual.im * (left - right);
            }
        }
        for h in &mut taps {
            *h /= 2. * 112.;
        }
        for j in SPAN..SPAN + 112 {
            for (lag, h) in taps.iter().enumerate() {
                error[j] -= *h * signs[j - lag - 1] + h.conj() * signs[j + lag + 1];
            }
        }
        // Match the remaining error against the fitted response, adding
        // back the current bit's contribution wherever a neighbor exists.
        Some(std::array::from_fn(|i| {
            let j = i + SPAN;
            let mut metric = amplitude * (error[j].re + amplitude * signs[j]);
            for (lag, h) in taps.iter().enumerate() {
                let k = lag + 1;
                if i >= k {
                    metric += (*h * error[j - k]).re + h.norm_sqr() * signs[j];
                }
                if i + k < 112 {
                    metric += (h.conj() * error[j + k]).re + h.norm_sqr() * signs[j];
                }
            }
            u8::from(metric > 0.)
        }))
    }
    fn filtered(data: &[Complex32], taps: &[f32; 2 * HALF]) -> Complex32 {
        data[..2 * HALF]
            .iter()
            .zip(taps)
            .map(|(&z, &h)| z * h)
            .sum()
    }
    // Project the preamble onto its four known pulse positions. The
    // projection must explain at least 40% of the energy and every pulse
    // must contribute at least a quarter of the average amplitude.
    fn coherent_marker(marker: &[Complex32; 16]) -> bool {
        let peaks = [0, 2, 7, 9].map(|i| marker[i]);
        let sum = peaks.into_iter().sum::<Complex32>();
        let energy = marker.iter().map(|z| z.norm_sqr()).sum::<f32>();
        sum.norm_sqr() >= 1.6 * energy
            && peaks
                .iter()
                .all(|&z| (z * sum.conj()).re >= sum.norm_sqr() / 16.)
    }
    // A band-limited pulse can ring on either side of the peak. Retry
    // only plausible preambles, with one extra sample retained on the
    // left. Negative delays use the end of the burst already in the ring.
    fn interpolated(&mut self, previous: Complex32) -> Option<Burst> {
        let at = |i: usize| self.ring[(self.cursor + i) % SAMPLES];
        let energy = |i| at(i).norm_sqr();
        let first = previous.norm_sqr() + energy(0);
        if !(first.is_normal() && energy(4).max(energy(5)) < 0.6 * first) {
            return None;
        }
        let pairs = [
            first,
            energy(1) + energy(2),
            energy(6) + energy(7),
            energy(8) + energy(9),
        ];
        let mean = pairs.iter().sum::<f32>() * 0.25;
        let gaps = [4, 5, 11, 12, 13, 14].into_iter().map(energy).sum::<f32>();
        if !mean.is_finite() || pairs.iter().any(|&p| p < 0.25 * mean) || gaps > 2. * mean {
            return None;
        }
        // A coherent burst can have a noisy gap. Require the four repeated
        // pulse pairs to explain at least 35% of the energy of the preamble.
        let early = previous + at(1) + at(6) + at(8);
        let late = at(0) + at(2) + at(7) + at(9);
        let total = 4. * mean + gaps + energy(3) + energy(10) + energy(15);
        let coherent = early.norm_sqr() + late.norm_sqr() >= 1.4 * total;
        if gaps > mean && !coherent {
            return None;
        }
        let mut raw = [Complex32::default(); SAMPLES + 2 * HALF];
        raw[HALF - 1] = previous;
        for i in 0..SAMPLES {
            raw[HALF + i] = at(i);
        }
        for phase in 0..PHASES {
            // The integer phase was only examined for a distinct energy
            // preamble. Also consider it for a weak coherent marker.
            if phase == 0 && !coherent {
                continue;
            }
            let sample = |i: usize| {
                if phase == 0 {
                    raw[HALF + i]
                } else {
                    Self::filtered(&raw[i..], &self.taps[phase - 1])
                }
            };
            // The marker is only a gate. Use the center taps there,
            // keeping the full filter for data decisions and timing.
            let marker: [_; 16] = std::array::from_fn(|i| {
                if phase == 0 {
                    return raw[HALF + i];
                }
                let range = HALF - 8..HALF + 8;
                raw[i + range.start..i + range.end]
                    .iter()
                    .zip(&self.taps[phase - 1][range])
                    .map(|(&z, &h)| z * h)
                    .sum::<Complex32>()
            });
            if marker.iter().any(|z| !z.norm_sqr().is_finite()) {
                continue;
            }
            let power = |i: usize| marker[i].norm_sqr();
            let marked = Self::strong_marker(power) || Self::noisy_marker(power);
            if (marked && phase == 0) || !(marked || coherent && Self::coherent_marker(&marker)) {
                continue;
            }
            if !marked {
                // Repeated data pulses can resemble a weak coherent
                // preamble. Check the aggregate polarity of the five DF17
                // slots (10001) before interpolating the full burst.
                // This gate never writes those bits into the decoded word.
                let mut signed = 0.;
                let mut absolute = 0.;
                for (i, sign) in [1., -1., -1., -1., 1.].into_iter().enumerate() {
                    let delta = sample(16 + 2 * i).norm_sqr() - sample(17 + 2 * i).norm_sqr();
                    signed += sign * delta;
                    absolute += delta.abs();
                }
                if signed < 0.5 * absolute {
                    continue;
                }
            }
            let pairs: [_; 112] = std::array::from_fn(|i| (sample(16 + 2 * i), sample(17 + 2 * i)));
            if pairs
                .iter()
                .any(|(x, y)| !x.norm_sqr().is_finite() || !y.norm_sqr().is_finite())
            {
                return None;
            }
            let mut bits = pairs.map(|(x, y)| u8::from(x.norm_sqr() > y.norm_sqr()));
            if let Some(coherent) = Self::coherent_bits(|i| pairs[i]) {
                bits = coherent;
            } else if !marked {
                continue;
            }
            if self.crc.correct(&mut bits) == Ok(0) && self.consistent_timing(&bits, |i| pairs[i]) {
                let start = self.count - SAMPLES as u64 - u64::from(phase >= PHASES / 2);
                return Self::burst(&bits, start, 0).ok();
            }
        }
        None
    }
    // Poor timing can accidentally undo a damaged transmitted bit.
    // Compare the two nearby eighth-sample offsets independently of
    // parity. Reject a conflicting decision when the current total
    // slot contrast falls more than 3% short of the alternative.
    fn consistent_timing(
        &self,
        bits: &[u8; 112],
        pair: impl Fn(usize) -> (Complex32, Complex32),
    ) -> bool {
        let mut data = [Complex32::default(); 224 + 2 * HALF];
        let mut score = 0.;
        for i in 0..112 {
            let (x, y) = pair(i);
            data[HALF + 2 * i] = x;
            data[HALF + 2 * i + 1] = y;
            score += (x - y).norm();
        }
        for (shift, phase) in [(0, 1), (1, PHASES - 1)] {
            let sample = |i: usize| Self::filtered(&data[i + shift..], &self.taps[phase - 1]);
            let mut contrast = 0.;
            let mut conflict = false;
            for (i, &bit) in bits.iter().enumerate() {
                let x = sample(2 * i);
                let y = sample(2 * i + 1);
                contrast += (x - y).norm();
                conflict |= u8::from(x.norm_sqr() > y.norm_sqr()) != bit;
            }
            if conflict && score < 0.97 * contrast {
                return false;
            }
        }
        true
    }
    fn candidate(&mut self, split: Option<(f32, f32)>) -> Result<Burst, ProtoError> {
        if self.ring.iter().any(|z| !z.norm_sqr().is_finite()) {
            return Err(ProtoError::Integrity);
        }
        let mut bits = match split {
            Some((a, b)) => self.split_bits(a, b),
            None => self.aligned_bits(),
        };
        let pair = |i: usize| {
            let k = self.cursor + 16 + 2 * i;
            (self.ring[k % SAMPLES], self.ring[(k + 1) % SAMPLES])
        };
        if split.is_none() {
            if let Some(coherent) = Self::coherent_bits(pair) {
                bits = coherent;
            }
        }
        let errors_fixed = match self.crc.correct(&mut bits) {
            Ok(0) => 0,
            Ok(n) if self.repair => n,
            _ => return Err(ProtoError::Integrity),
        };
        if split.is_none() && errors_fixed == 0 && !self.consistent_timing(&bits, pair) {
            return Err(ProtoError::Integrity);
        }
        let start = self.count - SAMPLES as u64 + u64::from(split.is_some_and(|(a, b)| b > a));
        Self::burst(&bits, start, errors_fixed)
    }
    fn burst(bits: &[u8; 112], start: u64, errors_fixed: usize) -> Result<Burst, ProtoError> {
        let mut body = [0; 11];
        for (i, &bit) in bits[..88].iter().enumerate() {
            body[i / 8] |= bit << (7 - i % 8);
        }
        Ok(Burst {
            start,
            errors_fixed,
            message: AdsbMessage::body(&body)?,
        })
    }
}
impl Block for AdsbReceiver {
    type In = Complex32;
    type Out = Burst;
    fn process(&mut self, input: &[Complex32], out: &mut Vec<Burst>) {
        for &sample in input {
            let previous = self.ring[self.cursor];
            self.ring[self.cursor] = sample;
            self.cursor = (self.cursor + 1) % SAMPLES;
            self.count = self.count.saturating_add(1);
            // Split and interpolated peaks can arrive one sample before
            // and one sample after the nominal trigger, respectively.
            if self.count < SAMPLES as u64 || self.last_hit.is_some_and(|n| self.count - n <= 2) {
                continue;
            }
            let power = |i: usize| self.ring[(self.cursor + i) % SAMPLES].norm_sqr();
            let aligned = Self::strong_marker(power);
            let split = if aligned { None } else { self.split_marker() };
            let marked = aligned || split.is_some() || Self::noisy_marker(power);
            let hit = if marked {
                self.candidate(split).ok()
            } else {
                None
            };
            let hit = hit.or_else(|| {
                if self.count > SAMPLES as u64 {
                    self.interpolated(previous)
                } else {
                    None
                }
            });
            if let Some(hit) = hit {
                self.last_hit = Some(self.count);
                out.push(hit);
            } else if marked {
                self.rejected = self.rejected.saturating_add(1);
            }
        }
    }
    fn reset(&mut self) {
        self.count = 0;
        self.cursor = 0;
        self.rejected = 0;
        self.last_hit = None;
        self.rx.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_nonfinite_and_flat_preambles() {
        let mut rx = AdsbReceiver::new(true);
        let mut out = vec![];
        for x in [0.0, 1.0, f32::NAN, f32::INFINITY] {
            rx.process(&[Complex32::new(x, 0.0); 300], &mut out);
        }
        assert!(out.is_empty());
    }
}
