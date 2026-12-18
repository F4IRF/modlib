use crate::{
    Bit, Block, ConfigError, Symbol,
    bits::BitOrder,
    line::{BitsToSymbol, SymbolToBits},
};

// ITU-T S.1 (03/1993), Table 1. Element one occupies the low bit.
// Zero entries denote shifts, NUL or nationally assigned positions.
const LETTERS: &[u8; 32] = b"\0E\nA SIU\rDRJNFCKTZLWHYPQOBG\0MXV\0";
const FIGURES: &[u8; 32] = b"\x003\n- '87\r\x054\x07,\0:(5+)2\x006019?\0\0./=\0";
const FIGS: Symbol = 27;
const LTRS: Symbol = 31;

/// ITA2 register before a five-bit character.
///
/// ```
/// use modlib::charset::{Ita2, Shift};
/// let receiver = Ita2::new(Shift::Figures);
/// assert_eq!(receiver.shift(), Shift::Figures);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shift {
    /// Uppercase Latin letters.
    #[default]
    Letters,
    /// Digits, punctuation and control signals.
    Figures,
}

impl Shift {
    fn table(self) -> &'static [u8; 32] {
        match self {
            Self::Letters => LETTERS,
            Self::Figures => FIGURES,
        }
    }
}

/// International Telegraph Alphabet No. 2, five data bits, least significant
/// first. Shifts and idle NULs produce no output. ENQ represents WRU, BEL
/// represents the audible signal. Nationally reserved figures for F/G/H
/// produce U+FFFD. See ITU-T S.1, sections 3 and 4.
///
/// ```
/// use modlib::{Block, charset::{Ita2, Shift}};
/// let mut rx = Ita2::new(Shift::Letters);
/// let mut text = vec![];
/// rx.process(&[1, 1, 0, 0, 0], &mut text);
/// assert_eq!(text, ['A']);
/// ```
#[derive(Clone, Debug)]
pub struct Ita2 {
    initial: Shift,
    shift: Shift,
    data: BitsToSymbol,
}

impl Ita2 {
    /// Selects the register restored by [Block::reset].
    pub fn new(initial: Shift) -> Self {
        Self {
            initial,
            shift: initial,
            data: Self::FORMAT.joiner(),
        }
    }

    const FORMAT: SymbolToBits = match SymbolToBits::new(32, BitOrder::LsbFirst) {
        Ok(format) => format,
        Err(_) => unreachable!(),
    };

    /// Register currently in use.
    pub fn shift(&self) -> Shift {
        self.shift
    }

    /// Rejects a partial five-bit character without discarding it.
    pub fn finish(&self) -> Result<(), ConfigError> {
        self.data.finish()
    }

    fn decode(&mut self, code: Symbol) -> Option<char> {
        match code {
            0 => (),
            FIGS => self.shift = Shift::Figures,
            LTRS => self.shift = Shift::Letters,
            _ => {
                let byte = self.shift.table()[usize::from(code)];
                return Some(if byte == 0 {
                    char::REPLACEMENT_CHARACTER
                } else {
                    char::from(byte)
                });
            }
        }
        None
    }
}

impl Default for Ita2 {
    fn default() -> Self {
        Self::new(Shift::Letters)
    }
}

impl Block for Ita2 {
    type In = Bit;
    type Out = char;
    fn process(&mut self, input: &[Bit], out: &mut Vec<char>) {
        for &bit in input {
            if let Some(code) = self.data.push(bit) {
                out.extend(self.decode(code));
            }
        }
    }
    fn reset(&mut self) {
        self.shift = self.initial;
        self.data.reset();
    }
}

/// ITA2 transmitter. Emits a shift before the first character and on
/// register changes. ASCII lowercase is normalized to uppercase. Shared
/// characters (space, CR, LF) preserve the current register.
/// Unsupported input becomes a question mark in [Block::process].
///
/// ```
/// use modlib::{Block, charset::Ita2Encoder};
/// let mut y = Vec::new();
/// Ita2Encoder::default().process(&['a'], &mut y);
/// assert_eq!(y, [1, 1, 1, 1, 1, 1, 1, 0, 0, 0]);
/// ```
#[derive(Clone, Debug, Default)]
pub struct Ita2Encoder {
    shift: Option<Shift>,
    replacements: usize,
}

impl Ita2Encoder {
    /// Number of unsupported characters replaced since reset.
    pub fn replacements(&self) -> usize {
        self.replacements
    }

    fn emit(&mut self, shift: Shift, code: Symbol, out: &mut Vec<Bit>) {
        let mut format = Ita2::FORMAT;
        if self.shift != Some(shift) {
            let prefix = match shift {
                Shift::Letters => LTRS,
                Shift::Figures => FIGS,
            };
            format.process(&[prefix], out);
            self.shift = Some(shift);
        }
        format.process(&[code], out);
    }

    /// Strict single-character encoding. An unsupported character leaves
    /// the register and output unchanged.
    pub fn encode(&mut self, ch: char, out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        if ch.is_ascii() && ch != '\0' {
            let byte = ch.to_ascii_uppercase() as u8;
            let first = self.shift.unwrap_or_default();
            let other = if first == Shift::Letters {
                Shift::Figures
            } else {
                Shift::Letters
            };
            for shift in [first, other] {
                if let Some(code) = shift.table().iter().position(|&b| b == byte) {
                    self.emit(shift, code as Symbol, out);
                    return Ok(());
                }
            }
        }
        Err(ConfigError("ITA2 character"))
    }
}

impl Block for Ita2Encoder {
    type In = char;
    type Out = Bit;
    fn process(&mut self, input: &[char], out: &mut Vec<Bit>) {
        for &ch in input {
            if self.encode(ch, out).is_err() {
                self.replacements = self.replacements.saturating_add(1);
                self.emit(Shift::Figures, 25, out);
            }
        }
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn national_positions_and_controls() -> Result<(), ConfigError> {
        let mut rx = Ita2::new(Shift::Figures);
        let mut bits = vec![];
        let mut format = Ita2::FORMAT;
        format.process(&[0, 13, 26, 20, 9, 11, LTRS, 9], &mut bits);
        let mut y = vec![];
        rx.process(&bits[..3], &mut y);
        assert!(rx.finish().is_err());
        rx.process(&bits[3..], &mut y);
        rx.finish()?;
        assert_eq!(y, ['�', '�', '�', '\x05', '\x07', 'D']);
        assert_eq!(rx.shift(), Shift::Letters);
        rx.reset();
        assert_eq!(rx.shift(), Shift::Figures);
        Ok(())
    }

    #[test]
    fn shift_only_when_required() -> Result<(), ConfigError> {
        let mut tx = Ita2Encoder::default();
        let mut y = vec![];
        tx.process(&['1', ' ', '2'], &mut y);
        assert!(tx.encode('é', &mut y).is_err());
        assert_eq!(y.len(), 20);
        tx.process(&['\0', 'e'], &mut y);
        assert_eq!(tx.replacements(), 1);
        let mut words = vec![];
        Ita2::FORMAT.joiner().process(&y, &mut words);
        assert_eq!(words, [FIGS, 23, 4, 19, 25, LTRS, 1]);
        tx.reset();
        assert_eq!(tx.replacements(), 0);
        Ok(())
    }
}
