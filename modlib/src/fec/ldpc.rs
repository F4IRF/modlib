use super::{Corrected, Uncorrectable, block::binary};
use crate::{Bit, Block, ConfigError, SoftBit};

const MAX_EDGES: usize = 1 << 20;

// Build a sparse triangular system. Each row is solved for its highest
// remaining column, so decoding and encoding agree even for dependent rows.
fn equations(n: usize, checks: &[Vec<usize>]) -> Result<Vec<Option<Vec<usize>>>, ConfigError> {
    let mut system: Vec<Option<Vec<usize>>> = vec![None; n];
    let mut work = 0;
    for check in checks {
        let mut row = check.clone();
        while let Some(pivot) = row.pop() {
            let Some(other) = &system[pivot] else {
                system[pivot] = Some(row);
                break;
            };
            work += row.len() + other.len();
            if work > 16 * MAX_EDGES {
                return Err(ConfigError("LDPC elimination work"));
            }
            let mut merged = Vec::with_capacity(row.len() + other.len());
            let (mut i, mut j) = (0, 0);
            while i < row.len() && j < other.len() {
                if row[i] < other[j] {
                    merged.push(row[i]);
                    i += 1;
                } else if row[i] > other[j] {
                    merged.push(other[j]);
                    j += 1;
                } else {
                    i += 1;
                    j += 1;
                }
            }
            merged.extend_from_slice(&row[i..]);
            merged.extend_from_slice(&other[j..]);
            row = merged;
        }
    }
    Ok(system)
}

/// Binary low-density parity-check code with a caller-provided sparse H.
/// Uses row-layered normalized min-sum. Each row updates the beliefs
/// immediately, and each full sweep ends with a parity check.
/// Free columns in ascending order carry the information bits.
///
/// ```
/// use modlib::fec::Ldpc;
/// let mut code = Ldpc::new(3, &[vec![0, 1], vec![1, 2]], 8, 0.8)?;
/// assert_eq!(code.encode(&[1])?, [1, 1, 1]);
/// assert_eq!(code.decode(&[-4.0, 0.5, -4.0])?.data, [1]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Ldpc {
    checks: Vec<Vec<usize>>,
    system: Vec<Option<Vec<usize>>>,
    info: Vec<usize>,
    iterations: usize,
    scale: f64,
    messages: Vec<f64>,
    beliefs: Vec<f64>,
    original: Vec<Bit>,
    pending: usize,
    last: Option<Result<usize, Uncorrectable>>,
}

impl Ldpc {
    /// Expands a rectangular array of circulant shifts. A −1 entry
    /// denotes a zero block. Shift s places a one in column (row+s) mod Z.
    /// All subsequent checks are identical to [Self::new].
    pub fn quasi_cyclic(
        lift: usize,
        base: &[Vec<i32>],
        iterations: usize,
        normalization: f64,
    ) -> Result<Self, ConfigError> {
        let width = base.first().map_or(0, Vec::len);
        if !(1..=65536).contains(&lift)
            || width == 0
            || width > 65536 / lift
            || base.len() > 65536 / lift
        {
            return Err(ConfigError("circulant dimensions"));
        }
        let mut rows = Vec::with_capacity(base.len() * lift);
        let mut edges = 0;
        for row in base {
            if row.len() != width || row.iter().any(|&s| s < -1 || s >= lift as i32) {
                return Err(ConfigError("circulant shift"));
            }
            let active: Vec<_> = row.iter().enumerate().filter(|&(_, s)| *s >= 0).collect();
            edges += active.len() * lift;
            if edges > MAX_EDGES {
                return Err(ConfigError("circulant edge budget"));
            }
            for i in 0..lift {
                rows.push(
                    active
                        .iter()
                        .map(|&(j, &shift)| j * lift + (i + shift as usize) % lift)
                        .collect(),
                );
            }
        }
        Self::new(width * lift, &rows, iterations, normalization)
    }

    /// Each row lists distinct zero-based variable indices. Degree must be
    /// at least two. Supports 2..=65536 columns, up to 2²⁰ edges and 1..=1024
    /// iterations. Dense elimination is bounded at 2²⁴ index visits.
    pub fn new(
        n: usize,
        rows: &[Vec<usize>],
        iterations: usize,
        normalization: f64,
    ) -> Result<Self, ConfigError> {
        if !(2..=65536).contains(&n)
            || rows.is_empty()
            || rows.len() > 65536
            || !(1..=1024).contains(&iterations)
            || !(0.0 < normalization && normalization <= 1.0)
        {
            return Err(ConfigError("LDPC dimensions or normalization"));
        }
        let mut edges = 0;
        let mut checks = Vec::with_capacity(rows.len());
        for indices in rows {
            if indices.len() < 2 || indices.len() > n || indices.len() > MAX_EDGES - edges {
                return Err(ConfigError("LDPC degree or edge budget"));
            }
            let mut row = indices.clone();
            row.sort_unstable();
            if row[row.len() - 1] >= n || row.windows(2).any(|p| p[0] == p[1]) {
                return Err(ConfigError("LDPC column index"));
            }
            edges += row.len();
            checks.push(row);
        }
        let system = equations(n, &checks)?;
        let info: Vec<_> = (0..n).filter(|&j| system[j].is_none()).collect();
        if info.is_empty() {
            return Err(ConfigError("LDPC has no payload"));
        }
        Ok(Self {
            checks,
            system,
            info,
            iterations,
            scale: normalization,
            messages: vec![0.0; edges],
            beliefs: vec![0.0; n],
            original: vec![0; n],
            pending: 0,
            last: None,
        })
    }

    /// Data positions in the transmitted word. Their count is k.
    pub fn information_positions(&self) -> &[usize] {
        &self.info
    }
    /// Number of bit observations per transmitted word.
    pub fn n(&self) -> usize {
        self.beliefs.len()
    }

    /// Fills a complete codeword without allocating.
    pub fn encode_into(&self, data: &[Bit], word: &mut [Bit]) -> Result<(), Uncorrectable> {
        binary(data, self.info.len())?;
        if word.len() != self.n() {
            return Err(Uncorrectable::Length);
        }
        for (&i, &b) in self.info.iter().zip(data) {
            word[i] = b;
        }
        for (i, eq) in self.system.iter().enumerate() {
            if let Some(row) = eq {
                word[i] = row.iter().fold(0, |p, &j| p ^ word[j]);
            }
        }
        Ok(())
    }

    /// Encodes the information bits in the free columns of H.
    pub fn encode(&self, data: &[Bit]) -> Result<Vec<Bit>, Uncorrectable> {
        let mut word = vec![0; self.n()];
        self.encode_into(data, &mut word)?;
        Ok(word)
    }

    fn observe(&mut self, i: usize, l: SoftBit) {
        let value = if l.is_nan() {
            0.0
        } else {
            f64::from(l.clamp(-1e6, 1e6))
        };
        self.beliefs[i] = value;
        self.original[i] = u8::from(value < 0.0);
    }

    fn valid(&self) -> bool {
        self.checks
            .iter()
            .all(|row| !row.iter().fold(false, |p, &i| p ^ (self.beliefs[i] < 0.0)))
    }

    fn sweep(&mut self) {
        let mut start = 0;
        for row in &self.checks {
            let messages = &mut self.messages[start..start + row.len()];
            start += row.len();
            let (mut low, mut second, mut sign) = (f64::INFINITY, f64::INFINITY, false);
            for (&i, &old) in row.iter().zip(messages.iter()) {
                let x = self.beliefs[i] - old;
                self.beliefs[i] = x;
                sign ^= x < 0.0;
                let a = x.abs();
                if a < low {
                    second = low;
                    low = a;
                } else {
                    second = second.min(a);
                }
            }
            for (&i, m) in row.iter().zip(messages) {
                let x = self.beliefs[i];
                let nearest = if x.abs() == low { second } else { low };
                let magnitude = (nearest * self.scale).min(1e9);
                *m = if sign ^ (x < 0.0) {
                    -magnitude
                } else {
                    magnitude
                };
                self.beliefs[i] += *m;
            }
        }
    }

    fn solve(&mut self) -> Result<usize, Uncorrectable> {
        self.messages.fill(0.0);
        for sweep in 0..=self.iterations {
            if self.valid() && !self.beliefs.contains(&0.0) {
                return Ok(self
                    .original
                    .iter()
                    .zip(&self.beliefs)
                    .filter(|&(a, x)| *a != u8::from(*x < 0.0))
                    .count());
            }
            if sweep < self.iterations {
                self.sweep();
            }
        }
        if self.valid() {
            Err(Uncorrectable::Ambiguous)
        } else {
            Err(Uncorrectable::Capacity)
        }
    }

    /// Decodes one complete word of LLRs, rejecting parity failures.
    /// Finish any pending streaming input first.
    pub fn decode(&mut self, input: &[SoftBit]) -> Result<Corrected<Vec<Bit>>, Uncorrectable> {
        if input.len() != self.n() || self.pending != 0 {
            return Err(Uncorrectable::Length);
        }
        for (i, &sample) in input.iter().enumerate() {
            self.observe(i, sample);
        }
        let errors_fixed = self.solve()?;
        let data = self
            .info
            .iter()
            .map(|&i| u8::from(self.beliefs[i] < 0.0))
            .collect();
        Ok(Corrected { data, errors_fixed })
    }

    /// Status of the last complete streaming word.
    pub fn last_result(&self) -> Option<Result<usize, Uncorrectable>> {
        self.last
    }
    /// Rejects a partial streaming word.
    pub fn finish(&self) -> Result<(), Uncorrectable> {
        if self.pending == 0 {
            Ok(())
        } else {
            Err(Uncorrectable::Length)
        }
    }
}

impl Block for Ldpc {
    type In = SoftBit;
    type Out = Result<Bit, Uncorrectable>;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<Self::Out>) {
        for &sample in input {
            self.observe(self.pending, sample);
            self.pending += 1;
            if self.pending == self.n() {
                let status = self.solve();
                self.last = Some(status);
                out.extend(
                    self.info
                        .iter()
                        .map(|&i| status.map(|_| u8::from(self.beliefs[i] < 0.0))),
                );
                self.pending = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.pending = 0;
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_and_ambiguous_matrices() -> Result<(), ConfigError> {
        for rows in [
            vec![],
            vec![vec![0]],
            vec![vec![0, 0]],
            vec![vec![0, 3]],
            vec![vec![0, 1], vec![1, 2], vec![0, 1, 2]],
        ] {
            assert!(Ldpc::new(3, &rows, 5, 0.8).is_err());
        }
        let mut code = Ldpc::new(3, &[vec![0, 1], vec![1, 2], vec![2, 0]], 1, 0.25)?;
        assert_eq!(code.information_positions(), [0]);
        assert!(code.encode_into(&[0], &mut []).is_err());
        assert_eq!(code.decode(&[f32::NAN; 3]), Err(Uncorrectable::Ambiguous));
        assert_eq!(
            code.decode(&[-100.0, 100.0, 100.0]),
            Err(Uncorrectable::Capacity)
        );
        let mut out = vec![];
        code.process(&[3.0], &mut out);
        assert!(code.finish().is_err());
        assert!(code.decode(&[1.0; 3]).is_err());
        code.process(&[1.0; 2], &mut out);
        assert_eq!(code.last_result(), Some(Ok(0)));
        assert!(code.finish().is_ok());
        Ok(())
    }
}
