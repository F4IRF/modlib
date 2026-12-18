use super::{Algorithm, Crc, Frame, FrameMeta, Reception, SyncState, Tracking, detect::Window};
use crate::{Bit, Block, ConfigError};

// Two consecutive, correctly ordered offsets are required for RDS
// acquisition. Keep one candidate at every possible bit phase.
#[derive(Clone, Debug, Default)]
struct Rds {
    slots: [Option<([u8; 2], FrameMeta)>; 26],
    next: usize,
}

impl Rds {
    fn phase(index: usize) -> usize {
        // C and C-prime occupy the same position in the four-block group.
        [0, 1, 2, 2, 3][index]
    }

    fn observe(
        &mut self,
        locked: bool,
        bytes: [u8; 2],
        meta: FrameMeta,
        emit: &mut impl FnMut(Frame<&[u8]>),
    ) -> Option<bool> {
        let phase = meta.block_index.map(Self::phase);
        if locked {
            let valid = phase == Some(self.next);
            self.next = (self.next + 1) % 4;
            return Some(valid);
        }
        let slot = &mut self.slots[(meta.start % 26) as usize];
        let previous = slot.take();
        let phase = phase?;
        *slot = Some((bytes, meta));
        let (body, prior) = previous?;
        if (Self::phase(prior.block_index?) + 1) % 4 != phase {
            return None;
        }
        self.slots.fill(None);
        self.next = (phase + 1) % 4;
        emit(Frame::view(&body, 16, Some(true), prior));
        Some(true)
    }
}

/// Acquires a cyclic block by sliding one bit at a time until the
/// received parity XOR the computed parity matches a configured offset.
/// While locked, tests only aligned blocks and delivers failed checks too.
///
/// ```
/// use modlib::{Block,frame::BlockSync};
/// let mut rx=BlockSync::new(15,0x13,&[0])?;
/// let mut bits=vec![];
/// rx.encode(0x301,0,&mut bits)?;
/// let mut out=vec![];
/// rx.process(&bits,&mut out);
/// assert_eq!(out[0].bit_len,11);
/// assert!(out[0].crc_ok);
/// # Ok::<(),modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct BlockSync {
    width: u8,
    crc: Crc,
    offsets: Vec<u64>,
    rds: Option<Box<Rds>>,
    window: Window,
    remaining: u8,
    tracking: Tracking,
    reception: Reception,
}

impl BlockSync {
    /// Total width in 2..=64 bits. The generator includes the leading
    /// coefficient. The offset list must be nonempty and unambiguous.
    pub fn new(width: u8, generator: u64, offsets: &[u64]) -> Result<Self, ConfigError> {
        if !(2..=64).contains(&width)
            || generator < 3
            || generator & 1 == 0
            || generator.ilog2() >= u32::from(width)
        {
            return Err(ConfigError("cyclic block dimensions"));
        }
        let parity = generator.ilog2() as u8;
        let high = 1u64 << parity;
        if offsets.is_empty()
            || offsets.len() > 256
            || offsets
                .iter()
                .enumerate()
                .any(|(i, &s)| s >= high || offsets[..i].contains(&s))
        {
            return Err(ConfigError("cyclic offsets"));
        }
        let crc = Crc::new(Algorithm::new(
            parity,
            generator ^ high,
            0,
            false,
            false,
            0,
        )?);
        Ok(Self {
            width,
            crc,
            offsets: offsets.to_vec(),
            rds: None,
            window: Window::default(),
            remaining: 0,
            tracking: Tracking::default(),
            reception: Reception::default(),
        })
    }
    /// RDS 26-bit blocks, generator 0x5B9. The offsets are indexed
    /// A=0, B=1, C=2, C′=3 and D=4. Two adjacent matching offsets lock
    /// the receiver and release both blocks. A lone hit remains unconfirmed.
    ///
    /// ```
    /// use modlib::{Block,frame::BlockSync};
    /// let mut rds=BlockSync::rds();
    /// let mut bits=vec![];
    /// rds.encode(0x1234,0,&mut bits)?;
    /// rds.encode(0x5678,1,&mut bits)?;
    /// let mut frames=vec![];
    /// rds.process(&bits,&mut frames);
    /// assert_eq!(frames.len(),2);
    /// # Ok::<(),modlib::ConfigError>(())
    /// ```
    pub fn rds() -> Self {
        let mut rx =
            Self::new(26, 0x5b9, &[0x0fc, 0x198, 0x168, 0x350, 0x1b4]).expect("RDS offsets");
        rx.rds = Some(Box::default());
        rx
    }
    /// Allows this many failed blocks while locked.
    pub fn tolerate_misses(mut self, n: u32) -> Self {
        self.tracking = Tracking::new(n);
        self
    }
    /// Current lock and miss counters.
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }
    /// Measurements captured when a syndrome is tested.
    pub fn set_reception(&mut self, radio: Reception) {
        self.reception = radio;
    }
    /// Number of information bits in one block.
    pub fn data_bits(&self) -> u8 {
        self.width - self.crc.width()
    }
    /// Appends a systematic MSB-first block, selecting an offset by index.
    pub fn encode(&self, data: u64, index: usize, out: &mut Vec<Bit>) -> Result<(), ConfigError> {
        let offset = *self.offsets.get(index).ok_or(ConfigError("block index"))?;
        let bits = self.data_bits();
        if data >> bits != 0 {
            return Err(ConfigError("block data"));
        }
        let bytes = (data << (64 - bits)).to_be_bytes();
        let parity = self.crc.packed(&bytes, usize::from(bits)) ^ offset;
        let block = (data << self.crc.width()) | parity;
        out.extend((0..self.width).rev().map(|j| (block >> j) as u8 & 1));
        Ok(())
    }
    /// Reports an incomplete aligned block. Search noise has no boundary.
    pub fn finish(&self) -> Result<(), ConfigError> {
        if self.remaining != 0 && self.remaining != self.width {
            Err(ConfigError("incomplete cyclic block"))
        } else {
            Ok(())
        }
    }

    /// Calls `emit` with the packed information bits of each aligned block.
    pub fn process_with(&mut self, input: &[Bit], mut emit: impl FnMut(Frame<&[u8]>)) {
        let size = usize::from(self.data_bits());
        let mask = (1u64 << self.crc.width()) - 1;
        for &bit in input {
            self.window.push(bit);
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining != 0 || self.window.count < u64::from(self.width) {
                continue;
            }
            let word = self.window.bits << (64 - self.width);
            let mut bytes = word.to_be_bytes();
            let syndrome = (self.window.bits & mask) ^ self.crc.packed(&bytes, size);
            let index = self.offsets.iter().position(|&s| s == syndrome);
            if size % 8 != 0 {
                bytes[size / 8] &= 0xff << (8 - size % 8);
            }
            let meta = FrameMeta {
                start: self.window.count - u64::from(self.width),
                block_index: index,
                reception: self.reception,
                ..Default::default()
            };
            let locked = self.tracking.state() == SyncState::Locked;
            let valid = if let Some(rds) = &mut self.rds {
                let Some(valid) = rds.observe(locked, [bytes[0], bytes[1]], meta, &mut emit) else {
                    continue;
                };
                valid
            } else {
                if index.is_none() && !locked {
                    continue;
                }
                index.is_some()
            };
            self.tracking.record(valid);
            if self.tracking.state() == SyncState::Locked {
                self.remaining = self.width;
            }
            emit(Frame::view(
                &bytes[..size.div_ceil(8)],
                size,
                Some(valid),
                meta,
            ));
        }
    }
}

impl Block for BlockSync {
    type In = Bit;
    type Out = Frame;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Frame>) {
        self.process_with(input, |view| out.push(view.into_owned()));
    }
    fn reset(&mut self) {
        if let Some(rds) = self.rds.as_deref_mut() {
            *rds = Rds::default();
        }
        self.remaining = 0;
        self.window = Window::default();
        self.tracking.reset();
        self.reception = Reception::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_offsets_and_bounds() -> Result<(), ConfigError> {
        for g in [0, 2, 4, 0x101] {
            assert!(BlockSync::new(8, g, &[0]).is_err());
        }
        for offsets in [&[][..], &[0, 0], &[8]] {
            assert!(BlockSync::new(8, 0xb, offsets).is_err());
        }
        let mut rx = BlockSync::new(64, 0x8000000000000001, &[3])?;
        let mut bits = vec![];
        assert!(rx.encode(2, 0, &mut bits).is_err());
        assert!(rx.encode(1, 1, &mut bits).is_err());
        rx.encode(1, 0, &mut bits)?;
        let mut out = vec![];
        rx.process(&bits, &mut out);
        rx.finish()?;
        assert_eq!(out[0].bytes, [0x80]);
        rx.process(&[0], &mut out);
        assert!(rx.finish().is_err());
        Ok(())
    }
}
