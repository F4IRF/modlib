use crate::{Block, ConfigError};

const LIMIT: usize = 1 << 22;

#[derive(Clone, Debug)]
enum Layout {
    Permutation(Vec<usize>),
    Forney {
        branches: usize,
        depth: usize,
        reverse: bool,
        heads: Vec<usize>,
    },
}

/// Interleave bits, symbols, bytes or soft decisions without changing values.
/// A block permutation emits only complete frames. A Forney delay line
/// emits one item per input, using default values for the initial fill.
///
/// ```
/// use modlib::{Block, fec::Interleaver};
/// let mut y = Vec::new();
/// Interleaver::block(2, 3)?.process(&[0, 1, 2, 3, 4, 5], &mut y);
/// assert_eq!(y, [0, 3, 1, 4, 2, 5]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Interleaver<T> {
    layout: Layout,
    memory: Vec<T>,
    pos: usize,
}

impl<T: Copy + Default> Interleaver<T> {
    /// Output i takes input `indices[i]`. Supports up to 2²² items.
    pub fn permutation(indices: &[usize]) -> Result<Self, ConfigError> {
        if indices.is_empty() || indices.len() > LIMIT {
            return Err(ConfigError("permutation length"));
        }
        let mut used = vec![false; indices.len()];
        for &i in indices {
            if i >= indices.len() || used[i] {
                return Err(ConfigError("permutation"));
            }
            used[i] = true;
        }
        Ok(Self {
            layout: Layout::Permutation(indices.to_vec()),
            memory: vec![T::default(); indices.len()],
            pos: 0,
        })
    }

    /// Writes by rows and reads by columns.
    pub fn block(rows: usize, columns: usize) -> Result<Self, ConfigError> {
        let n = rows
            .checked_mul(columns)
            .filter(|n| (1..=LIMIT).contains(n))
            .ok_or(ConfigError("block dimensions"))?;
        let indices: Vec<_> = (0..n).map(|i| (i % rows) * columns + i / rows).collect();
        Self::permutation(&indices)
    }

    /// Rotates through I branches. Branch i stores i × depth items.
    /// The sum of the delay lengths is limited to 2²² items.
    pub fn forney(branches: usize, depth: usize) -> Result<Self, ConfigError> {
        if !(2..=4096).contains(&branches) || depth == 0 {
            return Err(ConfigError("Forney dimensions"));
        }
        let total = (branches * (branches - 1) / 2)
            .checked_mul(depth)
            .filter(|&n| n <= LIMIT)
            .ok_or(ConfigError("Forney memory"))?;
        Ok(Self {
            layout: Layout::Forney {
                branches,
                depth,
                reverse: false,
                heads: vec![0; branches],
            },
            memory: vec![T::default(); total],
            pos: 0,
        })
    }

    /// DVB outer interleaver with I = 12 and M = 17.
    pub fn dvb() -> Self {
        Self::forney(12, 17).expect("fixed dimensions")
    }

    /// Round-trip delay measured in stream elements. Append this many
    /// filler elements at TX and discard the same count from RX.
    pub fn delay(&self) -> usize {
        match self.layout {
            Layout::Permutation(_) => 0,
            Layout::Forney { .. } => 2 * self.memory.len(),
        }
    }

    /// Builds the complementary permutation or delay lines from a clean state.
    pub fn inverse(mut self) -> Self {
        self.reset();
        match &mut self.layout {
            Layout::Permutation(map) => {
                let mut inverse = vec![0; map.len()];
                for (i, &j) in map.iter().enumerate() {
                    inverse[j] = i;
                }
                *map = inverse;
            }
            Layout::Forney { reverse, .. } => *reverse = !*reverse,
        }
        self
    }

    /// Reports an incomplete block. A delay line may stop at any phase.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if matches!(self.layout, Layout::Permutation(_)) && self.pos != 0 {
            Err(ConfigError("incomplete interleaver block"))
        } else {
            Ok(())
        }
    }
}

impl<T: Copy + Default> Block for Interleaver<T> {
    type In = T;
    type Out = T;
    fn process(&mut self, input: &[T], out: &mut Vec<T>) {
        match &mut self.layout {
            Layout::Permutation(map) => {
                for &item in input {
                    self.memory[self.pos] = item;
                    self.pos += 1;
                    if self.pos == map.len() {
                        out.extend(map.iter().map(|&i| self.memory[i]));
                        self.pos = 0;
                    }
                }
            }
            Layout::Forney {
                branches,
                depth,
                reverse,
                heads,
            } => {
                for &item in input {
                    let i = if *reverse {
                        *branches - 1 - self.pos
                    } else {
                        self.pos
                    };
                    self.pos = (self.pos + 1) % *branches;
                    if i == 0 {
                        out.push(item);
                        continue;
                    }
                    let start = i * (i - 1) / 2 * *depth;
                    let slot = start + heads[i];
                    out.push(std::mem::replace(&mut self.memory[slot], item));
                    heads[i] = (heads[i] + 1) % (i * *depth);
                }
            }
        }
    }
    fn reset(&mut self) {
        self.pos = 0;
        self.memory.fill(T::default());
        if let Layout::Forney { heads, .. } = &mut self.layout {
            heads.fill(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_geometry_and_truncation() -> Result<(), ConfigError> {
        type I = Interleaver<u8>;
        assert!(I::permutation(&[]).is_err());
        assert!(I::permutation(&[0, 0]).is_err());
        assert!(I::permutation(&[0, 2]).is_err());
        assert!(I::forney(0, 0).is_err());
        assert!(I::forney(5, usize::MAX).is_err());
        assert!(I::block(usize::MAX, 2).is_err());
        let mut x = I::block(2, 2)?;
        x.process(&[0], &mut vec![]);
        assert!(x.finish().is_err());
        x.reset();
        x.finish()
    }
}
