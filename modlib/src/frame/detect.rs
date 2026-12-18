use crate::{Bit, Block, ConfigError};

/// A right-aligned marker transmitted most significant bit first.
///
/// ```
/// use modlib::frame::SyncWord;
/// let mut bits = vec![];
/// SyncWord::new(0b110, 4)?.write(&mut bits);
/// assert_eq!(bits, [0,1,1,0]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyncWord {
    pub(super) value: u64,
    pub(super) width: u8,
}

impl SyncWord {
    /// Retains leading zeroes. Width must be in 1..=64.
    pub fn new(value: u64, width: u8) -> Result<Self, ConfigError> {
        if !(1..=64).contains(&width) || (width < 64 && value >> width != 0) {
            return Err(ConfigError("sync word"));
        }
        Ok(Self { value, width })
    }
    /// Marker length, in bits.
    pub fn width(self) -> u8 {
        self.width
    }
    /// Appends the marker to the outgoing serial stream.
    pub fn write(self, out: &mut Vec<Bit>) {
        out.extend((0..self.width).rev().map(|i| (self.value >> i) as u8 & 1));
    }
    pub(super) fn distance(self, window: u64) -> u8 {
        ((window ^ self.value) << (64 - self.width)).count_ones() as u8
    }
    pub(super) fn check(self, errors: u8, both: bool) -> Result<(), ConfigError> {
        if errors >= self.width || (both && errors >= self.width.div_ceil(2)) {
            return Err(ConfigError("ambiguous sync tolerance"));
        }
        Ok(())
    }
}

/// A complete matching window, including overlapping matches.
///
/// ```
/// use modlib::frame::{SyncWord,SyncDetector};
/// use modlib::Block;
/// let mut hits = vec![];
/// SyncDetector::new(&[SyncWord::new(7,3)?],0,true)?.process(&[0,0,0], &mut hits);
/// assert!(hits[0].inverted);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncHit {
    /// First bit index since reset, starting at zero.
    pub start: u64,
    /// Index in the list supplied at construction.
    pub index: usize,
    /// Whether the observed polarity was reversed.
    pub inverted: bool,
    /// Hard mismatches after polarity correction.
    pub errors: u8,
    /// Signed correlation after polarity correction. Hard decisions have unit weight.
    pub score: f64,
}

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Window {
    pub bits: u64,
    pub count: u64,
}
impl Window {
    pub fn push(&mut self, bit: Bit) {
        self.bits = (self.bits << 1) | u64::from(bit & 1);
        self.count = self.count.saturating_add(1);
    }
    pub fn detect(&self, word: SyncWord, limit: u8, both: bool, index: usize) -> Option<SyncHit> {
        let start = self.count.checked_sub(u64::from(word.width))?;
        let direct = word.distance(self.bits);
        let inverted = both && direct > word.width - direct;
        let errors = if inverted {
            word.width - direct
        } else {
            direct
        };
        (errors <= limit).then(|| SyncHit {
            start,
            index,
            inverted,
            errors,
            score: 1.0 - 2.0 * f64::from(errors) / f64::from(word.width),
        })
    }
}

/// Parallel sliding Hamming search. Reports every match in input word order
/// at each bit, even when two words match the same window.
///
/// ```
/// use modlib::{Block,frame::{SyncWord,SyncDetector}};
/// let mut hits = vec![];
/// SyncDetector::new(&[SyncWord::new(0xa6,8)?],1,false)?
///     .process(&[1,0,1,0,0,1,1,1],&mut hits);
/// assert_eq!(hits[0].errors,1);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SyncDetector {
    words: Vec<SyncWord>,
    limit: u8,
    both: bool,
    window: Window,
}

impl SyncDetector {
    /// At least one marker is required. With both polarities enabled the
    /// radius must be strictly smaller than half the shortest word.
    pub fn new(words: &[SyncWord], max_errors: u8, both: bool) -> Result<Self, ConfigError> {
        if words.is_empty() {
            return Err(ConfigError("no sync words"));
        }
        for word in words {
            word.check(max_errors, both)?;
        }
        Ok(Self {
            words: words.to_vec(),
            limit: max_errors,
            both,
            window: Window::default(),
        })
    }
}

impl Block for SyncDetector {
    type In = Bit;
    type Out = SyncHit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<SyncHit>) {
        for &bit in input {
            self.window.push(bit);
            for (index, &word) in self.words.iter().enumerate() {
                if let Some(hit) = self.window.detect(word, self.limit, self.both, index) {
                    out.push(hit);
                }
            }
        }
    }
    fn reset(&mut self) {
        self.window = Window::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_and_radius_boundaries() -> Result<(), ConfigError> {
        for (x, w) in [(0, 0), (0, 65), (4, 2)] {
            assert!(SyncWord::new(x, w).is_err());
        }
        assert!(SyncDetector::new(&[], 0, false).is_err());
        let w = SyncWord::new(u64::MAX, 64)?;
        assert_eq!(w.width(), 64);
        assert!(SyncDetector::new(&[w], 32, true).is_err());
        assert!(SyncDetector::new(&[w], 64, false).is_err());
        let mut out = vec![];
        SyncDetector::new(&[w], 0, true)?.process(&[2; 65], &mut out);
        assert_eq!(out.len(), 2);
        assert!(out[1].inverted);
        Ok(())
    }
}
