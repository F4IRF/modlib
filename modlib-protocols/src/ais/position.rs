use crate::{Location, ProtoError};
use modlib::proto::fields::Field;

/// Position reports of types 1, 2, 3 and 18. The class-specific bits are
/// retained to allow lossless round trips, including communications state.
///
/// ```
/// use modlib_protocols::ais::Position;
/// let mut p = Position::new(18)?;
/// p.latitude = Some(49.0);
/// p.longitude = Some(-2.0);
/// assert_eq!(p.location().expect("coordinates").longitude, -2.0);
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Position {
    /// 1, 2 or 3 for class A and 18 for class B.
    pub kind: u8,
    /// Class A status and signed turn code, or class B regional bits.
    pub class_header: u16,
    /// Speed in knots. 102.2 denotes at least that speed.
    pub speed: Option<f64>,
    /// High position accuracy flag.
    pub accurate: bool,
    /// Degrees east or unavailable.
    pub longitude: Option<f64>,
    /// Degrees north or unavailable.
    pub latitude: Option<f64>,
    /// Course over ground in degrees.
    pub course: Option<f64>,
    /// True heading in whole degrees.
    pub heading: Option<u16>,
    /// UTC second or special code 60..=63.
    pub second: u8,
    /// Class A maneuver/spare bits or class B regional/equipment flags.
    pub flags: u8,
    /// Receiver autonomous integrity monitoring flag.
    pub raim: bool,
    /// Communications state, including the selector on class B.
    pub radio: u32,
}

fn sample(x: i64, limit: i64) -> Result<Option<f64>, ProtoError> {
    if x == (limit + 1) * 600000 {
        return Ok(None);
    }
    if x.abs() > limit * 600000 {
        return Err(ProtoError::Field("AIS coordinate"));
    }
    Ok(Some(x as f64 / 600000.0))
}
fn quantize(
    x: Option<f64>,
    min: f64,
    max: f64,
    scale: f64,
    missing: i64,
) -> Result<i64, ProtoError> {
    match x {
        None => Ok(missing),
        Some(x) if (min..=max).contains(&x) => Ok((x * scale).round() as i64),
        _ => Err(ProtoError::Field("AIS measurement")),
    }
}

impl Position {
    /// Initializes a report with all measurements unavailable.
    pub fn new(kind: u8) -> Result<Self, ProtoError> {
        if !matches!(kind, 1..=3 | 18) {
            return Err(ProtoError::Unsupported("AIS position type"));
        }
        Ok(Self {
            kind,
            class_header: if kind == 18 { 0 } else { 0xf80 },
            speed: None,
            accurate: false,
            longitude: None,
            latitude: None,
            course: None,
            heading: None,
            second: 60,
            flags: 0,
            raim: false,
            radio: 0,
        })
    }
    /// Complete position if both coordinates are available.
    pub fn location(&self) -> Option<Location> {
        Location::new(self.latitude?, self.longitude?).ok()
    }
    /// Class A navigation status. Class B does not report it.
    pub fn navigation_status(&self) -> Option<u8> {
        (self.kind != 18).then_some((self.class_header >> 8) as u8)
    }
    /// Signed class A turn code. −128 denotes unavailable.
    pub fn turn_code(&self) -> Option<i8> {
        (self.kind != 18).then_some(self.class_header as i8)
    }
    pub(super) fn parse(kind: u8, b: &[u8]) -> Result<Self, ProtoError> {
        if b.len() != 21 {
            return Err(ProtoError::Length);
        }
        let prefix = if kind == 18 { 8 } else { 12 };
        let tail = if kind == 18 { 8 } else { 5 };
        let mut r = modlib::bits::BitReader::new(b, modlib::bits::BitOrder::MsbFirst);
        r.seek(38).map_err(|_| ProtoError::Length)?;
        let mut take = |w| r.read(w).map_err(|_| ProtoError::Length);
        let class_header = take(prefix)? as u16;
        let speed = take(10)?;
        let accurate = take(1)? != 0;
        let offset = 39 + usize::from(prefix) + 10;
        let longitude = sample(Field::new("longitude", offset, 28).signed(b)?, 180)?;
        let latitude = sample(Field::new("latitude", offset + 28, 27).signed(b)?, 90)?;
        take(55)?;
        let course = take(12)?;
        let heading = take(9)? as u16;
        if course > 3600 || (heading > 359 && heading != 511) {
            return Err(ProtoError::Field("course or heading"));
        }
        Ok(Self {
            kind,
            class_header,
            speed: (speed != 1023).then_some(speed as f64 / 10.0),
            accurate,
            latitude,
            longitude,
            course: (course != 3600).then_some(course as f64 / 10.0),
            heading: (heading != 511).then_some(heading),
            second: take(6)? as u8,
            flags: take(tail)? as u8,
            raim: take(1)? != 0,
            radio: take(if kind == 18 { 20 } else { 19 })? as u32,
        })
    }
    pub(super) fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        if !matches!(self.kind, 1..=3 | 18) || self.heading.is_some_and(|h| h > 359) {
            return Err(ProtoError::Field("AIS position"));
        }
        let mut b = vec![0; 21];
        b[0] = self.kind << 2;
        let class_b = self.kind == 18;
        let mut w = modlib::bits::BitWriter::new(&mut b, modlib::bits::BitOrder::MsbFirst);
        w.seek(38).map_err(|_| ProtoError::Length)?;
        let mut put = |n, x| w.write(n, x).map_err(|_| ProtoError::Field("AIS position"));
        put(if class_b { 8 } else { 12 }, u64::from(self.class_header))?;
        put(10, quantize(self.speed, 0.0, 102.2, 10.0, 1023)? as u64)?;
        put(1, u64::from(self.accurate))?;
        let lon = quantize(self.longitude, -180.0, 180.0, 600000.0, 181 * 600000)?;
        let lat = quantize(self.latitude, -90.0, 90.0, 600000.0, 91 * 600000)?;
        put(28, lon as u64 & 0xfffffff)?;
        put(27, lat as u64 & 0x7ffffff)?;
        put(12, quantize(self.course, 0.0, 359.9, 10.0, 3600)? as u64)?;
        put(9, u64::from(self.heading.unwrap_or(511)))?;
        put(6, u64::from(self.second))?;
        put(if class_b { 8 } else { 5 }, u64::from(self.flags))?;
        put(1, u64::from(self.raim))?;
        put(if class_b { 20 } else { 19 }, u64::from(self.radio))?;
        Ok(b)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_ranges() -> Result<(), ProtoError> {
        assert!(Position::new(5).is_err());
        assert!(sample(-91 * 600000, 90).is_err());
        let mut p = Position::new(1)?;
        p.speed = Some(f64::NAN);
        assert!(p.encode().is_err());
        p.heading = Some(360);
        assert!(p.encode().is_err());
        Ok(())
    }
}
