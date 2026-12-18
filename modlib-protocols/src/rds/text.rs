use super::Group;
use crate::ProtoError;

impl Group {
    /// Builds four type 0 groups from eight RDS character codes. The
    /// minimal group A profile advertises no alternative frequencies.
    pub fn station_name(pi: u16, name: [u8; 8], version_b: bool) -> [Self; 4] {
        std::array::from_fn(|i| Self {
            words: [
                pi,
                (u16::from(version_b) << 11) | i as u16,
                if version_b { pi } else { 0xe0cd },
                u16::from_be_bytes([name[i * 2], name[i * 2 + 1]]),
            ],
        })
    }
    /// Builds 2A or 2B groups from unpadded RDS character codes. A carriage
    /// return terminates short texts. Toggle `ab` for each new message.
    pub fn radio_text(
        pi: u16,
        text: &[u8],
        version_b: bool,
        ab: bool,
    ) -> Result<Vec<Self>, ProtoError> {
        let width = if version_b { 2 } else { 4 };
        let max = 16 * width;
        if text.len() > max || text.contains(&13) {
            return Err(ProtoError::Field("RadioText"));
        }
        let mut bytes = [b' '; 64];
        bytes[..text.len()].copy_from_slice(text);
        if text.len() < max {
            bytes[text.len()] = 13;
        }
        let mut groups = Vec::new();
        for (i, p) in bytes[..max].chunks_exact(width).enumerate() {
            let control = 0x2000 | (u16::from(version_b) << 11) | (u16::from(ab) << 4) | i as u16;
            let c = if version_b {
                pi
            } else {
                u16::from_be_bytes([p[0], p[1]])
            };
            let d = u16::from_be_bytes([p[width - 2], p[width - 1]]);
            groups.push(Self {
                words: [pi, control, c, d],
            });
            if p.contains(&13) {
                break;
            }
        }
        Ok(groups)
    }
}

/// Reassembles station names (0A/0B) and RadioText (2A/2B) in arbitrary
/// segment order. Returns original RDS character codes, including extended
/// bytes. A station change clears both buffers. A text toggle or version
/// change clears RadioText.
///
/// ```
/// use modlib_protocols::rds::{Group, StationText};
/// let mut rx = StationText::default();
/// for g in Group::station_name(42, *b"RADIO FM", true) {
///     rx.push(g);
/// }
/// assert_eq!(rx.name(), Some(b"RADIO FM"));
/// ```
#[derive(Clone, Debug)]
pub struct StationText {
    pi: Option<u16>,
    name: [u8; 8],
    names: u8,
    text: [u8; 64],
    segments: u16,
    mode: Option<(bool, bool)>,
}
impl Default for StationText {
    fn default() -> Self {
        Self {
            pi: None,
            name: [0; 8],
            names: 0,
            text: [0; 64],
            segments: 0,
            mode: None,
        }
    }
}
impl StationText {
    /// Forgets the station and all pending segments.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// Most recently observed programme identifier.
    pub fn pi(&self) -> Option<u16> {
        self.pi
    }
    /// Returns the completed, space-padded service name.
    pub fn name(&self) -> Option<&[u8; 8]> {
        (self.names == 15).then_some(&self.name)
    }
    /// Returns only complete text, excluding its optional terminator.
    pub fn radio_text(&self) -> Option<&[u8]> {
        let width = if self.mode?.0 { 2 } else { 4 };
        let len = self.segments.trailing_ones() as usize * width;
        let known = &self.text[..len];
        if let Some(i) = known.iter().position(|&b| b == 13) {
            Some(&known[..i])
        } else {
            (self.segments == u16::MAX).then_some(known)
        }
    }
    /// Updates the display from a verified group.
    pub fn push(&mut self, g: Group) {
        if self.pi != Some(g.pi()) {
            self.reset();
            self.pi = Some(g.pi());
        }
        let [_, b, c, d] = g.words;
        match g.number() {
            0 => {
                let i = usize::from(b & 3);
                let bytes = d.to_be_bytes();
                if self.names & (1 << i) != 0 && self.name[2 * i..2 * i + 2] != bytes {
                    self.names = 0;
                }
                self.name[2 * i..2 * i + 2].copy_from_slice(&bytes);
                self.names |= 1 << i;
            }
            2 => {
                let version = g.version_b();
                let mode = (version, b & 16 != 0);
                if self.mode != Some(mode) {
                    self.segments = 0;
                    self.mode = Some(mode);
                }
                let i = usize::from(b & 15);
                let data = ((u32::from(c) << 16) | u32::from(d)).to_be_bytes();
                let fragment = if version { &data[2..] } else { &data[..] };
                let at = i * fragment.len();
                let slot = &mut self.text[at..at + fragment.len()];
                if self.segments & (1 << i) != 0 && slot != fragment {
                    self.segments = 0;
                }
                slot.copy_from_slice(fragment);
                self.segments |= 1 << i;
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_bounds_and_terminators() {
        assert!(Group::radio_text(0, &[b'x'; 65], false, false).is_err());
        assert!(Group::radio_text(0, &[b'x'; 33], true, false).is_err());
        assert!(Group::radio_text(0, b"bad\rtext", false, false).is_err());
    }
}
