use crate::ProtoError;
use modlib::proto::{fields::Field, sixbit::Alphabet};

/// AIS type 5 static and voyage information. Dimensions are measured
/// from the positioning antenna. Zero size fields denote unavailable data.
///
/// ```
/// use modlib_protocols::ais::Voyage;
/// let trip = Voyage {
///     name: "TEST".into(),
///     ..Default::default()
/// };
/// assert_eq!(trip.eta, [0, 0, 24, 60]);
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Voyage {
    /// AIS version.
    pub version: u8,
    /// IMO identifier, zero if absent.
    pub imo: u32,
    /// Seven six-bit characters at most.
    pub callsign: String,
    /// Ship name, up to 20 characters.
    pub name: String,
    /// Vessel or cargo type code.
    pub vessel_type: u8,
    /// Bow, stern, port and starboard distances in metres.
    pub dimensions: [u16; 4],
    /// Electronic positioning device code.
    pub fix_type: u8,
    /// UTC month, day, hour and minute, with 0, 0, 24 and 60 for unknown.
    pub eta: [u8; 4],
    /// Draught in decimetres, 255 for 25.5 metres or more.
    pub draught_dm: u8,
    /// Destination, up to 20 characters.
    pub destination: String,
    /// Data terminal ready.
    pub ready: bool,
    /// Final spare bit.
    pub spare: bool,
}
impl Default for Voyage {
    fn default() -> Self {
        Self {
            version: 0,
            imo: 0,
            callsign: String::new(),
            name: String::new(),
            vessel_type: 0,
            dimensions: [0; 4],
            fix_type: 0,
            eta: [0, 0, 24, 60],
            draught_dm: 0,
            destination: String::new(),
            ready: false,
            spare: false,
        }
    }
}
fn text<const N: usize>(b: &[u8], start: usize) -> Result<String, ProtoError> {
    let mut codes = [0; N];
    for (i, c) in codes.iter_mut().enumerate() {
        *c = Field::new("AIS text", start + 6 * i, 6).read(b)? as u8;
    }
    Alphabet::Ais.decode(&codes)
}
fn put<const N: usize>(b: &mut [u8], start: usize, s: &str) -> Result<(), ProtoError> {
    let mut codes = [0; N];
    Alphabet::Ais.encode(s, &mut codes)?;
    for (i, c) in codes.into_iter().enumerate() {
        Field::new("AIS text", start + 6 * i, 6).write(b, u64::from(c))?;
    }
    Ok(())
}

impl Voyage {
    fn validate(&self) -> Result<(), ProtoError> {
        let [m, d, h, min] = self.eta;
        if m > 12 || d > 31 || h > 24 || min > 60 {
            return Err(ProtoError::Field("AIS ETA"));
        }
        Ok(())
    }
    pub(super) fn parse(b: &[u8]) -> Result<Self, ProtoError> {
        if b.len() != 53 {
            return Err(ProtoError::Length);
        }
        let get = |at, w| Field::new("voyage", at, w).read(b);
        let voyage = Self {
            version: get(38, 2)? as u8,
            imo: get(40, 30)? as u32,
            callsign: text::<7>(b, 70)?,
            name: text::<20>(b, 112)?,
            vessel_type: b[29],
            dimensions: [
                get(240, 9)? as u16,
                get(249, 9)? as u16,
                get(258, 6)? as u16,
                get(264, 6)? as u16,
            ],
            fix_type: get(270, 4)? as u8,
            eta: [
                get(274, 4)? as u8,
                get(278, 5)? as u8,
                get(283, 5)? as u8,
                get(288, 6)? as u8,
            ],
            draught_dm: get(294, 8)? as u8,
            destination: text::<20>(b, 302)?,
            ready: b[52] & 2 == 0,
            spare: b[52] & 1 != 0,
        };
        voyage.validate()?;
        Ok(voyage)
    }
    pub(super) fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        self.validate()?;
        let mut b = vec![0; 53];
        b[0] = 5 << 2;
        b[29] = self.vessel_type;
        b[52] = (u8::from(!self.ready) << 1) | u8::from(self.spare);
        let mut set = |at, w, x| Field::new("voyage", at, w).write(&mut b, x);
        set(38, 2, u64::from(self.version))?;
        set(40, 30, u64::from(self.imo))?;
        for ((at, w), v) in [(240, 9), (249, 9), (258, 6), (264, 6)]
            .into_iter()
            .zip(self.dimensions)
        {
            set(at, w, u64::from(v))?;
        }
        set(270, 4, u64::from(self.fix_type))?;
        for ((at, w), v) in [(274, 4), (278, 5), (283, 5), (288, 6)]
            .into_iter()
            .zip(self.eta)
        {
            set(at, w, u64::from(v))?;
        }
        set(294, 8, u64::from(self.draught_dm))?;
        put::<7>(&mut b, 70, &self.callsign)?;
        put::<20>(&mut b, 112, &self.name)?;
        put::<20>(&mut b, 302, &self.destination)?;
        Ok(b)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_time_and_text() {
        assert!(Voyage::parse(&[]).is_err());
        let mut v = Voyage {
            eta: [13, 1, 1, 1],
            ..Default::default()
        };
        assert!(v.encode().is_err());
        v.eta[0] = 12;
        v.callsign = "TOO LONG".into();
        assert!(v.encode().is_err());
    }
}
