use super::{ConvCode, Uncorrectable};
use crate::{Bit, Block, ConfigError, SoftBit};

const UNREACHED: i32 = 1 << 27;
const MAX_SURVIVORS: usize = 1 << 24;

/// Soft Viterbi decoder with a bounded circular traceback. Positive LLRs
/// favor zero. Floating-point LLRs are multiplied by eight, rounded and
/// clipped to ±127. Missing, NaN and punctured observations cost zero.
/// Finite-depth decisions are estimates. Check integrity separately.
///
/// ```
/// use modlib::{Block, fec::{ConvCode, Viterbi}};
/// let code = ConvCode::ccsds();
/// let mut tx = code.encoder();
/// let mut wire = vec![];
/// tx.process(&[1, 0, 1], &mut wire);
/// tx.terminate(&mut wire);
/// let mut rx = Viterbi::new(&code, 42)?;
/// let mut bits = vec![];
/// rx.process_hard(&wire, &mut bits);
/// rx.finish_terminated(&mut bits)?;
/// assert_eq!(bits, [1, 0, 1]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Viterbi {
    code: ConvCode,
    metric: Vec<i32>,
    next: Vec<i32>,
    history: Vec<u8>,
    depth: usize,
    cursor: usize,
    pending: usize,
    phase: usize,
    mask: u8,
    costs: [i32; 256],
    metric_base: u64,
}

impl Viterbi {
    /// Exact tail-biting decoding for short frames. Scores each starting
    /// state with the same required end state. Ties are reported explicitly.
    /// The work bound is 2²⁷ transmitted bits × states².
    pub fn tail_biting(code: &ConvCode, input: &[SoftBit]) -> Result<Vec<Bit>, Uncorrectable> {
        if input.is_empty() {
            return Ok(vec![]);
        }
        let n = code.states();
        if input.len() > (1 << 27) / n / n {
            return Err(Uncorrectable::Length);
        }
        // More survivor rows than possible steps, hence no early decisions.
        let depth = (input.len() + 1).max(usize::from(code.k));
        let mut rx = Self::new(code, depth).map_err(|_| Uncorrectable::Length)?;
        let mut best = u64::MAX;
        let mut tied = false;
        let mut data = Vec::new();
        for start in 0..n {
            rx.reset();
            rx.metric.fill(UNREACHED);
            rx.metric[start] = 0;
            rx.process(input, &mut data);
            if rx.mask != rx.code.masks[rx.phase] {
                return Err(Uncorrectable::Length);
            }
            if rx.metric[start] == UNREACHED {
                continue;
            }
            let cost = rx.metric_base + rx.metric[start] as u64;
            if cost == best {
                tied = true;
            }
            if cost >= best {
                continue;
            }
            best = cost;
            tied = false;
            data.clear();
            let mut state = start;
            for step in (0..rx.pending).rev() {
                let survivor = rx.history[step * n + state];
                tied |= survivor & 2 != 0;
                data.push((state & 1) as u8);
                state = (state >> 1) | (usize::from(survivor & 1) * (n / 2));
            }
            data.reverse();
        }
        if tied {
            Err(Uncorrectable::Ambiguous)
        } else {
            Ok(data)
        }
    }

    /// Selects the traceback length in input bits of the original encoder.
    /// Requires depth ≥ K and at most 2²⁴ survivor entries.
    pub fn new(code: &ConvCode, depth: usize) -> Result<Self, ConfigError> {
        let states = code.states();
        if depth < usize::from(code.k) || depth > MAX_SURVIVORS / states {
            return Err(ConfigError("traceback depth"));
        }
        let mut rx = Self {
            code: code.clone(),
            metric: vec![0; states],
            next: vec![0; states],
            history: vec![0; depth * states],
            depth,
            cursor: 0,
            pending: 0,
            phase: 0,
            mask: 0,
            costs: [0; 256],
            metric_base: 0,
        };
        rx.reset();
        Ok(rx)
    }

    /// Accepts signed, already quantized observations. Zero is an erasure.
    pub fn process_quantized(&mut self, input: &[i8], out: &mut Vec<Bit>) {
        for &x in input {
            self.observe(i32::from(x), out);
        }
    }

    /// Assigns equal weight to all hard decisions.
    pub fn process_hard(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &x in input {
            self.observe(if x & 1 == 0 { 1 } else { -1 }, out);
        }
    }

    fn observe(&mut self, llr: i32, out: &mut Vec<Bit>) {
        let bit = 1usize << self.mask.trailing_zeros();
        let alphabet = usize::from(self.code.all) + 1;
        if llr != 0 {
            let mismatch = if llr > 0 { bit } else { 0 };
            for start in (0..alphabet).step_by(bit * 2) {
                for cost in &mut self.costs[start + mismatch..start + mismatch + bit] {
                    *cost += llr.abs();
                }
            }
        }
        self.mask &= self.mask - 1;
        if self.mask != 0 {
            return;
        }
        self.advance();
        self.costs[..alphabet].fill(0);
        self.phase = (self.phase + 1) % self.code.masks.len();
        self.mask = self.code.masks[self.phase];
        if self.pending == self.depth {
            let mut state = self.best();
            for offset in 0..self.depth - 1 {
                state = self.predecessor(state, offset);
            }
            out.push((state & 1) as Bit);
            self.pending -= 1;
        }
    }

    // One add-compare-select butterfly per predecessor pair. Renormalize
    // on every step so metrics remain bounded on an indefinite stream.
    fn advance(&mut self) {
        let n = self.metric.len();
        let row = &mut self.history[self.cursor * n..(self.cursor + 1) * n];
        let mut minimum = UNREACHED;
        for (i, pair) in row.chunks_exact_mut(2).enumerate() {
            let low = self.metric[i];
            let high = self.metric[i + n / 2];
            for (bit, survivor) in pair.iter_mut().enumerate() {
                let s = 2 * i + bit;
                let a = low + self.costs[self.code.labels[s] as usize];
                let b = high + self.costs[self.code.labels[s + n] as usize];
                *survivor = u8::from(a > b) | (u8::from(a == b) << 1);
                self.next[s] = a.min(b);
                minimum = minimum.min(self.next[s]);
            }
        }
        self.metric_base = self.metric_base.saturating_add(minimum as u64);
        for m in &mut self.next {
            *m = if *m >= UNREACHED {
                UNREACHED
            } else {
                *m - minimum
            };
        }
        std::mem::swap(&mut self.metric, &mut self.next);
        self.cursor = (self.cursor + 1) % self.depth;
        self.pending += 1;
    }

    fn best(&self) -> usize {
        let mut winner = 0;
        for (i, &m) in self.metric.iter().enumerate() {
            if m < self.metric[winner] {
                winner = i;
            }
        }
        winner
    }

    fn predecessor(&self, state: usize, offset: usize) -> usize {
        let row = (self.cursor + self.depth - 1 - offset) % self.depth;
        let n = self.metric.len();
        (state >> 1) | (usize::from(self.history[row * n + state] & 1) * (n / 2))
    }

    fn flush(
        &mut self,
        mut state: usize,
        skip: usize,
        out: &mut Vec<Bit>,
    ) -> Result<(), Uncorrectable> {
        if self.mask != self.code.masks[self.phase] || self.pending < skip {
            return Err(Uncorrectable::Length);
        }
        let start = out.len();
        for offset in 0..self.pending {
            if offset >= skip {
                out.push((state & 1) as Bit);
            }
            state = self.predecessor(state, offset);
        }
        out[start..].reverse();
        self.reset();
        Ok(())
    }

    /// Ends a stream at the most likely state and resets on success.
    /// An incomplete puncture step remains available for more input.
    pub fn finish(&mut self, out: &mut Vec<Bit>) -> Result<(), Uncorrectable> {
        self.flush(self.best(), 0, out)
    }

    /// Forces the terminal state to zero and suppresses K−1 tail bits.
    /// Use with [super::ConvEncoder::terminate].
    pub fn finish_terminated(&mut self, out: &mut Vec<Bit>) -> Result<(), Uncorrectable> {
        self.flush(0, self.code.tail_len(), out)
    }
}

impl Block for Viterbi {
    type In = SoftBit;
    type Out = Bit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<Bit>) {
        for &x in input {
            let q = (x * 8.0).round().clamp(-127.0, 127.0) as i32;
            self.observe(q, out);
        }
    }
    fn reset(&mut self) {
        self.metric.fill(UNREACHED);
        self.metric[0] = 0;
        self.phase = 0;
        self.mask = self.code.masks[0];
        self.costs.fill(0);
        self.cursor = 0;
        self.pending = 0;
        self.metric_base = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_input_and_metric_bounds() -> Result<(), ConfigError> {
        let code = ConvCode::dvb(super::super::Puncture::R12);
        assert!(Viterbi::new(&code, 6).is_err());
        assert!(Viterbi::new(&code, usize::MAX).is_err());
        let mut rx = Viterbi::new(&code, 12)?;
        let mut out = vec![];
        assert!(rx.finish_terminated(&mut out).is_err());
        rx.process(&[f32::NAN], &mut out);
        assert!(rx.finish(&mut out).is_err());
        rx.process(&[f32::INFINITY], &mut out);
        rx.process_quantized(&[i8::MIN, 127], &mut out);
        assert!(rx.finish(&mut out).is_ok());
        assert_eq!(out.len(), 2);
        Ok(())
    }
}
