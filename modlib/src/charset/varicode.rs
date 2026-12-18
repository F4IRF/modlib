use crate::{Bit, Block, ConfigError};

// P. Martinez, "PSK31: A New Radio-Teletype Mode", QEX July/August 1999,
// Table 1. Numeric codewords in ASCII order, excluding the two zero bits.
const WORDS: [u16; 128] = [
    // ASCII 0 to 15
    683, 731, 749, 887, 747, 863, 751, 765, 767, 239, 29, 879, 733, 31, 885, 939,
    // ASCII 16 to 31
    759, 757, 941, 943, 859, 875, 877, 855, 891, 893, 951, 853, 861, 955, 763, 895,
    // ASCII 32 to 47
    1, 511, 351, 501, 475, 725, 699, 383, 251, 247, 367, 479, 117, 53, 87, 431,
    // ASCII 48 to 63
    183, 189, 237, 255, 375, 347, 363, 429, 427, 439, 245, 445, 493, 85, 471, 687,
    // ASCII 64 to 79
    701, 125, 235, 173, 181, 119, 219, 253, 341, 127, 509, 381, 215, 187, 221, 171,
    // ASCII 80 to 95
    213, 477, 175, 111, 109, 343, 437, 349, 373, 379, 685, 503, 495, 507, 703, 365,
    // ASCII 96 to 111
    735, 11, 95, 47, 45, 3, 61, 91, 43, 13, 491, 191, 27, 59, 15, 7, // ASCII 112 to 127
    63, 447, 21, 23, 5, 55, 123, 107, 223, 93, 469, 695, 443, 693, 727, 949,
];

const INVALID: u8 = 255;
const LOOKUP: [u8; 1024] = {
    let mut table = [INVALID; 1024];
    let mut ascii = 0;
    while ascii < WORDS.len() {
        table[WORDS[ascii] as usize] = ascii as u8;
        ascii += 1;
    }
    table
};

/// PSK31 Varicode receiver for seven-bit ASCII. Idle zeros are ignored.
/// A pair of zeros ends a character. An invalid or overlong word emits
/// one U+FFFD at its delimiter and the next word starts normally.
///
/// ```
/// use modlib::{Block, charset::Varicode};
/// let mut y = Vec::new();
/// Varicode::default().process(&[1, 1, 0, 0, 1, 0, 0], &mut y);
/// assert_eq!(y, ['e', ' ']);
/// ```
#[derive(Clone, Debug, Default)]
pub struct Varicode {
    word: u16,
    zero: bool,
}

impl Varicode {
    /// Requires a complete delimiter after the last nonempty word.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.word == 0 {
            Ok(())
        } else {
            Err(ConfigError("unterminated Varicode character"))
        }
    }
}

impl Block for Varicode {
    type In = Bit;
    type Out = char;
    fn process(&mut self, input: &[Bit], out: &mut Vec<char>) {
        for &bit in input {
            if bit & 1 == 1 {
                // Commit a single pending zero only when followed by a one.
                // Saturate on overflow until the next complete delimiter.
                let shift = 1 + u8::from(self.zero);
                self.word = ((self.word << shift) | 1).min(1024);
                self.zero = false;
            } else if self.zero {
                let code = LOOKUP
                    .get(usize::from(self.word))
                    .copied()
                    .unwrap_or(INVALID);
                out.push(if code == INVALID {
                    char::REPLACEMENT_CHARACTER
                } else {
                    char::from(code)
                });
                self.reset();
            } else {
                self.zero = self.word != 0;
            }
        }
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// PSK31 transmitter for all 128 ASCII characters, most significant
/// code bit first. Each character ends with two zeros. [Block::process]
/// replaces non-ASCII input with a question mark.
///
/// ```
/// use modlib::{Block, charset::VaricodeEncoder};
/// let mut y = Vec::new();
/// VaricodeEncoder::default().process(&['t'], &mut y);
/// assert_eq!(y, [1, 0, 1, 0, 0]);
/// ```
#[derive(Clone, Debug, Default)]
pub struct VaricodeEncoder {
    replacements: usize,
}

impl VaricodeEncoder {
    /// Number of unsupported characters replaced since reset.
    pub fn replacements(&self) -> usize {
        self.replacements
    }

    /// Appends one character including its delimiter. Non-ASCII input
    /// leaves the output untouched.
    pub fn encode(ch: char, out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        let &word = WORDS
            .get(ch as usize)
            .ok_or(ConfigError("non-ASCII Varicode character"))?;
        Self::emit(word, out);
        Ok(())
    }

    fn emit(word: u16, out: &mut Vec<Bit>) {
        for i in (0..=word.ilog2()).rev() {
            out.push(((word >> i) & 1) as Bit);
        }
        out.extend([0, 0]);
    }
}

impl Block for VaricodeEncoder {
    type In = char;
    type Out = Bit;
    fn process(&mut self, input: &[char], out: &mut Vec<Bit>) {
        for &ch in input {
            if Self::encode(ch, out).is_err() {
                self.replacements = self.replacements.saturating_add(1);
                Self::emit(WORDS[usize::from(b'?')], out);
            }
        }
    }
    fn reset(&mut self) {
        self.replacements = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_recovery_after_invalid_words() -> Result<(), ConfigError> {
        let mut rx = Varicode::default();
        let mut y = Vec::new();
        rx.process(&[1; 4096], &mut y);
        rx.process(&[0], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&[0, 0, 0], &mut y);
        rx.process(&[1; 10], &mut y);
        rx.process(&[0, 0, 1, 0, 1, 0, 0], &mut y);
        rx.finish()?;
        assert_eq!(y, ['�', '�', 't']);
        Ok(())
    }

    #[test]
    fn ascii_is_bijective_and_delimiter_free() {
        for (code, &word) in WORDS.iter().enumerate() {
            assert_eq!(LOOKUP[usize::from(word)], code as u8);
            assert_eq!(word & 1, 1);
            let mut bits = vec![];
            VaricodeEncoder::encode(char::from(code as u8), &mut bits).expect("ASCII");
            assert_eq!(bits.windows(2).filter(|pair| *pair == [0, 0]).count(), 1);
        }
        let mut y = vec![];
        let mut tx = VaricodeEncoder::default();
        tx.process(&['Ω'], &mut y);
        assert_eq!(tx.replacements(), 1);
        let mut text = vec![];
        Varicode::default().process(&y, &mut text);
        assert_eq!(text, ['?']);
        tx.reset();
        assert_eq!(tx.replacements(), 0);
    }
}
