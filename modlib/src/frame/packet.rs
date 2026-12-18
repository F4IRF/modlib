/// Receiver measurements supplied by the caller when a marker completes.
/// Missing measurements stay absent.
///
/// ```
/// use modlib::frame::Reception;
/// let radio=Reception { snr_db:Some(8.5), ..Default::default() };
/// assert_eq!(radio.frequency_hz,None);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reception {
    /// Estimated signal-to-noise ratio in dB.
    pub snr_db: Option<f64>,
    /// Received level in dB relative to the receiver reference.
    pub level_db: Option<f64>,
    /// Measured frequency in hertz.
    pub frequency_hz: Option<f64>,
    /// Number of symbols repaired by an upstream decoder.
    pub errors_fixed: Option<usize>,
}

/// Origin of a frame, preserved even on integrity failure.
///
/// ```
/// use modlib::frame::FrameMeta;
/// let meta=FrameMeta::default();
/// assert_eq!(meta.start,0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameMeta {
    /// Zero-based first bit of the marker, flag or synchronized block.
    pub start: u64,
    /// Incoming polarity was reversed.
    pub inverted: bool,
    /// Bit errors in the marker, excluding payload errors.
    pub sync_errors: u8,
    /// Index of the matching cyclic offset for syndrome-framed blocks.
    pub block_index: Option<usize>,
    /// Snapshot of upstream estimates.
    pub reception: Reception,
}

/// Payload with its exact bit length. Marker-based framers exclude the marker and
/// checksum. Unused low bits of a final partial octet are zero. The
/// default payload owns its bytes. Callbacks can borrow them instead.
///
/// ```
/// use modlib::frame::{Frame,FrameMeta};
/// let bytes = [0x80];
/// let view=Frame::from_slice(&bytes,1,None,FrameMeta::default())?;
/// assert_eq!(view.check(),None);
/// assert_eq!(view.into_owned().bytes,bytes);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Frame<B = Vec<u8>> {
    /// Payload, including any length or transfer header.
    pub bytes: B,
    /// Number of meaningful bits in `bytes`.
    pub bit_len: usize,
    /// True only when a configured check passed.
    pub crc_ok: bool,
    /// Distinguishes failed integrity from unchecked payloads.
    pub crc_checked: bool,
    /// Position, polarity and signal estimates.
    pub meta: FrameMeta,
}

impl<B> Frame<B> {
    /// `None` for an unchecked payload and `Some(false)` for a failed check.
    pub fn check(&self) -> Option<bool> {
        self.crc_checked.then_some(self.crc_ok)
    }
}

impl<'a> Frame<&'a [u8]> {
    /// Borrows a payload of exactly `bit_len.div_ceil(8)` bytes.
    pub fn from_slice(
        bytes: &'a [u8],
        bit_len: usize,
        check: Option<bool>,
        meta: FrameMeta,
    ) -> Result<Self, crate::ConfigError> {
        if bytes.len() != bit_len.div_ceil(8) {
            return Err(crate::ConfigError("frame length"));
        }
        Ok(Self::view(bytes, bit_len, check, meta))
    }

    pub(super) fn view(
        bytes: &'a [u8],
        bit_len: usize,
        check: Option<bool>,
        meta: FrameMeta,
    ) -> Self {
        Self {
            bytes,
            bit_len,
            crc_ok: check == Some(true),
            crc_checked: check.is_some(),
            meta,
        }
    }

    /// Copies a borrowed payload to retain it after the callback returns.
    pub fn into_owned(self) -> Frame {
        Frame {
            bytes: self.bytes.to_vec(),
            bit_len: self.bit_len,
            crc_ok: self.crc_ok,
            crc_checked: self.crc_checked,
            meta: self.meta,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrity_is_three_valued() -> Result<(), crate::ConfigError> {
        assert!(Frame::from_slice(&[], usize::MAX, None, FrameMeta::default()).is_err());
        for check in [None, Some(false), Some(true)] {
            let frame = Frame::from_slice(&[0x80], 1, check, FrameMeta::default())?;
            assert_eq!(frame.into_owned().check(), check);
        }
        Ok(())
    }
}
