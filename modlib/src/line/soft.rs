use super::{SymbolToBits, clean};
use crate::{ConfigError, SoftBit};

// Collect LLRs indexed by significance, independently of wire order.
#[derive(Clone, Debug)]
pub(super) struct Word {
    pub format: SymbolToBits,
    pub bits: [f64; 16],
    used: u8,
}

impl Word {
    pub fn new(format: SymbolToBits) -> Self {
        Self {
            format,
            bits: [0.0; 16],
            used: 0,
        }
    }

    pub fn push(&mut self, value: SoftBit) -> bool {
        self.bits[self.format.shift(self.used) as usize] = f64::from(clean(value));
        self.used += 1;
        if self.used == self.format.width {
            self.used = 0;
            return true;
        }
        false
    }

    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(ConfigError("incomplete soft word"))
        }
    }

    pub fn emit(&self, llrs: &[f64; 16], out: &mut Vec<SoftBit>) {
        for i in 0..self.format.width {
            out.push(clean(llrs[self.format.shift(i) as usize] as f32));
        }
    }
}

// Penalties relative to the most likely bit.
pub(super) fn costs(llr: f64) -> [f64; 2] {
    [(-llr).max(0.0), llr.max(0.0)]
}
