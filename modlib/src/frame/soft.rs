use super::{SyncHit, SyncWord, detect::Window};
use crate::{Block, ConfigError, SoftBit};

/// Sliding normalized correlation of signed bit reliabilities. A positive
/// observation favors zero. A missing or non-finite value contributes zero.
/// All-erasure windows are skipped. The score is the cosine between the
/// observed vector and the candidate ±1 sequence, after polarity correction.
///
/// ```
/// use modlib::{Block,frame::{SoftSyncDetector,SyncWord}};
/// let mut hits=vec![];
/// SoftSyncDetector::new(&[SyncWord::new(0b011,3)?],0.8,true)?
///     .process(&[-2.0,2.0,2.0],&mut hits);
/// assert!(hits[0].inverted);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SoftSyncDetector {
    words: Vec<SyncWord>,
    threshold: f64,
    both: bool,
    window: Window,
    samples: [f32; 64],
    cursor: usize,
}

impl SoftSyncDetector {
    /// Selects one or more markers, a threshold in (0,1] and whether
    /// the reversed polarity is also accepted.
    pub fn new(words: &[SyncWord], threshold: f64, both: bool) -> Result<Self, ConfigError> {
        if words.is_empty() || !(0.0 < threshold && threshold <= 1.0) {
            return Err(ConfigError("soft sync settings"));
        }
        Ok(Self {
            words: words.to_vec(),
            threshold,
            both,
            window: Window::default(),
            samples: [0.0; 64],
            cursor: 0,
        })
    }

    fn detect(&self, index: usize, word: SyncWord) -> Option<SyncHit> {
        let start = self.window.count.checked_sub(u64::from(word.width))?;
        let (mut dot, mut energy) = (0.0, 0.0);
        for j in 0..word.width {
            let v = f64::from(self.samples[(self.cursor + 63 - usize::from(j)) % 64]);
            dot += if word.value >> j & 1 == 0 { v } else { -v };
            energy += v * v;
        }
        let inverted = dot < 0.0;
        if energy == 0.0 || (inverted && !self.both) {
            return None;
        }
        let score = (dot.abs() / (energy * f64::from(word.width)).sqrt()).min(1.0);
        if score < self.threshold {
            return None;
        }
        let distance = word.distance(self.window.bits);
        Some(SyncHit {
            start,
            index,
            inverted,
            errors: if inverted {
                word.width - distance
            } else {
                distance
            },
            score,
        })
    }
}
impl Block for SoftSyncDetector {
    type In = SoftBit;
    type Out = SyncHit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SyncHit>) {
        for &sample in input {
            let x = if sample.is_finite() { sample } else { 0.0 };
            self.samples[self.cursor] = x;
            self.cursor = (self.cursor + 1) % 64;
            self.window.push(u8::from(x < 0.0));
            for (index, &word) in self.words.iter().enumerate() {
                if let Some(hit) = self.detect(index, word) {
                    out.push(hit);
                }
            }
        }
    }
    fn reset(&mut self) {
        self.cursor = 0;
        self.window = Window::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_windows_and_signed_correlation() -> Result<(), ConfigError> {
        let words = [SyncWord::new(0, 2)?];
        for t in [0.0, 1.1, f64::NAN] {
            assert!(SoftSyncDetector::new(&words, t, true).is_err());
        }
        assert!(SoftSyncDetector::new(&[], 0.1, true).is_err());
        let mut hits = vec![];
        SoftSyncDetector::new(&words, 1.0, false)?
            .process(&[f32::NAN, f32::INFINITY, -2.0, -2.0, 1.0, 1.0], &mut hits);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].start, 4);
        Ok(())
    }
}
