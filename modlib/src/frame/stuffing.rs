use crate::{Bit, Block, ConfigError};

/// Inserts a zero after each run of N transmitted ones, including at the
/// very end of a payload. Delimiters must bypass the stuffer.
///
/// ```
/// use modlib::{Block,frame::BitStuffer};
/// let mut y=vec![];
/// BitStuffer::hdlc().process(&[1;5],&mut y);
/// assert_eq!(y,[1,1,1,1,1,0]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct BitStuffer {
    run: u8,
    ones: u8,
}

impl BitStuffer {
    /// Sets a nonzero run length.
    pub fn new(run: u8) -> Result<Self, ConfigError> {
        if run == 0 {
            return Err(ConfigError("stuffing interval"));
        }
        Ok(Self { run, ones: 0 })
    }
    /// Inserts one zero after five ones.
    pub fn hdlc() -> Self {
        Self { run: 5, ones: 0 }
    }
    /// Fresh receiver with the same run length.
    pub fn inverse(self) -> BitUnstuffer {
        BitUnstuffer(Self {
            run: self.run,
            ones: 0,
        })
    }
    pub(super) fn write(&mut self, bit: Bit, out: &mut Vec<Bit>) {
        let b = bit & 1;
        out.push(b);
        self.ones = if b == 1 { self.ones + 1 } else { 0 };
        if self.ones == self.run {
            out.push(0);
            self.ones = 0;
        }
    }
}

impl Block for BitStuffer {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &bit in input {
            self.write(bit, out);
        }
    }
    fn reset(&mut self) {
        self.ones = 0;
    }
}

/// Drops the mandatory zero in a delimited stuffed body. An unexpected
/// one emits an error and resets the run. Check [Self::finish] at the end.
///
/// ```
/// use modlib::{Block,frame::BitStuffer};
/// let mut y=vec![];
/// let mut rx=BitStuffer::hdlc().inverse();
/// rx.process(&[1,1,1,1,1,0],&mut y);
/// assert_eq!(y,[Ok(1);5]);
/// rx.finish()?;
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct BitUnstuffer(BitStuffer);
impl BitUnstuffer {
    /// Reports a missing stuffing zero without consuming it.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.0.ones == self.0.run {
            Err(ConfigError("missing stuffed zero"))
        } else {
            Ok(())
        }
    }
    pub(super) fn read(&mut self, bit: Bit) -> Result<Option<Bit>, ConfigError> {
        let b = bit & 1;
        if self.0.ones == self.0.run {
            self.reset();
            return if b == 0 {
                Ok(None)
            } else {
                Err(ConfigError("invalid stuffed bit"))
            };
        }
        self.0.ones = if b == 1 { self.0.ones + 1 } else { 0 };
        Ok(Some(b))
    }
}
impl Block for BitUnstuffer {
    type In = Bit;
    type Out = Result<Bit, ConfigError>;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Self::Out>) {
        for &bit in input {
            if let Some(value) = self.read(bit).transpose() {
                out.push(value);
            }
        }
    }
    fn reset(&mut self) {
        self.0.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_invalid_stuffing() {
        assert!(BitStuffer::new(0).is_err());
        let mut rx = BitStuffer::hdlc().inverse();
        let mut out = vec![];
        rx.process(&[1; 5], &mut out);
        assert!(rx.finish().is_err());
        rx.process(&[1], &mut out);
        assert!(out[5].is_err());
        assert!(rx.finish().is_ok());
    }
}
