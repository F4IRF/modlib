use super::{BlockCode, Uncorrectable};
use crate::{Block, ConfigError};

/// Streaming adapter for fixed-length systematic codes. Buffers are
/// allocated at construction. A failed word emits one error per expected
/// output symbol, preserving alignment for the next word.
///
/// ```
/// use modlib::{Block, fec::{CodeStream, Hamming}};
/// let mut rx = CodeStream::decoder(Hamming::new(7, 4, false)?)?;
/// let mut out = Vec::new();
/// rx.process(&[0; 7], &mut out);
/// assert_eq!(out, [Ok(0); 4]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct CodeStream<C> {
    code: C,
    input: Vec<u8>,
    output: Vec<u8>,
    used: usize,
    decode: bool,
    last: Option<Result<usize, Uncorrectable>>,
}

impl<C: BlockCode> CodeStream<C> {
    fn new(code: C, decode: bool) -> Result<Self, ConfigError> {
        let (k, n) = (code.k(), code.n());
        if k == 0 || k >= n || n > 1 << 22 {
            return Err(ConfigError("stream code dimensions"));
        }
        Ok(Self {
            code,
            input: vec![0; if decode { n } else { k }],
            output: vec![0; if decode { 0 } else { n }],
            used: 0,
            decode,
            last: None,
        })
    }
    /// Collects k symbols and emits n per word.
    pub fn encoder(code: C) -> Result<Self, ConfigError> {
        Self::new(code, false)
    }
    /// Collects n symbols and emits k per word.
    pub fn decoder(code: C) -> Result<Self, ConfigError> {
        Self::new(code, true)
    }
    /// Correction count or error for the last complete word, zero for valid TX.
    pub fn last_result(&self) -> Option<Result<usize, Uncorrectable>> {
        self.last
    }
    /// Rejects a partial last word while retaining its symbols.
    pub fn finish(&self) -> Result<(), Uncorrectable> {
        if self.used == 0 {
            Ok(())
        } else {
            Err(Uncorrectable::Length)
        }
    }
}

impl<C: BlockCode> Block for CodeStream<C> {
    type In = u8;
    type Out = Result<u8, Uncorrectable>;
    fn process(&mut self, input: &[u8], out: &mut Vec<Self::Out>) {
        for &b in input {
            self.input[self.used] = b;
            self.used += 1;
            if self.used == self.input.len() {
                let (status, result) = if self.decode {
                    let k = self.code.k();
                    let status = self.code.correct(&mut self.input);
                    (status, &self.input[..k])
                } else {
                    let status = self
                        .code
                        .encode_into(&self.input, &mut self.output)
                        .map(|()| 0);
                    (status, self.output.as_slice())
                };
                self.last = Some(status);
                out.extend(result.iter().map(|&x| status.map(|_| x)));
                self.used = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.used = 0;
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fec::Hamming;
    #[test]
    fn failure_preserves_alignment() -> Result<(), ConfigError> {
        let mut rx = CodeStream::decoder(Hamming::new(8, 4, true)?)?;
        let mut out = vec![];
        rx.process(&[1, 1, 0], &mut out);
        assert!(rx.finish().is_err());
        rx.process(&[0; 13], &mut out);
        assert_eq!(&out[..4], &[Err(Uncorrectable::Capacity); 4]);
        assert_eq!(&out[4..], &[Ok(0); 4]);
        assert_eq!(rx.last_result(), Some(Ok(0)));
        assert!(rx.finish().is_ok());
        rx.reset();
        assert_eq!(rx.last_result(), None);
        Ok(())
    }
}
