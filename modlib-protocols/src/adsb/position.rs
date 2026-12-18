use crate::ProtoError;
use modlib::proto::fields::Field;

/// Altitude field with its original unit or unresolved legacy code.
///
/// ```
/// use modlib_protocols::adsb::Altitude;
/// assert_ne!(Altitude::Feet(1000), Altitude::Metres(1000));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Altitude {
    /// Pressure altitude with 25-foot resolution.
    Feet(i32),
    /// Height above the ellipsoid.
    Metres(u16),
    /// Legacy Q=0 encoding, retained without interpreting it as feet.
    Gillham(u16),
    /// Missing barometric reading.
    Unavailable,
}

/// Airborne compact position report. Latitude and longitude are fractions
/// of a CPR cell, each stored in 17 bits.
///
/// ```
/// use modlib_protocols::adsb::{AirbornePosition, Altitude};
/// let fix = AirbornePosition::from_degrees(49.0, -72.0, 38000, false)?;
/// assert_eq!(fix.altitude(), Altitude::Feet(38000));
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AirbornePosition {
    /// 9..=18 for pressure altitude, 20..=22 for GNSS height.
    pub type_code: u8,
    /// Two surveillance status bits and the supplementary flag.
    pub status: u8,
    /// Twelve transmitted altitude bits.
    pub altitude_code: u16,
    /// UTC synchronization flag.
    pub utc: bool,
    /// Odd grid if true, even grid otherwise.
    pub odd: bool,
    /// Latitude cell fraction in units of 1/131072.
    pub lat_cpr: u32,
    /// Longitude cell fraction in units of 1/131072.
    pub lon_cpr: u32,
}

const ALT: Field = Field::new("altitude", 8, 12);
const LAT: Field = Field::new("CPR latitude", 22, 17);
const LON: Field = Field::new("CPR longitude", 39, 17);
const SCALE: f64 = 131072.0;

fn zones(lat: f64) -> i32 {
    let lat = lat.abs();
    if lat > 87.0 {
        return 1;
    }
    if lat == 87.0 {
        return 2;
    }
    let c = lat.to_radians().cos();
    let a = 1.0 - (1.0 - (std::f64::consts::PI / 30.0).cos()) / (c * c);
    ((std::f64::consts::TAU / a.acos()).floor() as i32).clamp(2, 59)
}

fn cell(angle: f64, n: i32) -> u32 {
    let d = 360.0 / f64::from(n);
    ((angle.rem_euclid(d) / d * SCALE).round() as u32) & 0x1ffff
}

impl AirbornePosition {
    pub(super) fn parse(me: [u8; 7]) -> Result<Self, ProtoError> {
        Ok(Self {
            type_code: me[0] >> 3,
            status: me[0] & 7,
            altitude_code: ALT.read(&me)? as u16,
            utc: me[2] & 8 != 0,
            odd: me[2] & 4 != 0,
            lat_cpr: LAT.read(&me)? as u32,
            lon_cpr: LON.read(&me)? as u32,
        })
    }
    pub(super) fn encode(self) -> Result<[u8; 7], ProtoError> {
        if !matches!(self.type_code,9..=18|20..=22) || self.status > 7 {
            return Err(ProtoError::Field("airborne status"));
        }
        let mut me = [0; 7];
        me[0] = self.type_code << 3 | self.status;
        me[2] = (u8::from(self.utc) << 3) | (u8::from(self.odd) << 2);
        ALT.write(&mut me, u64::from(self.altitude_code))?;
        LAT.write(&mut me, u64::from(self.lat_cpr))?;
        LON.write(&mut me, u64::from(self.lon_cpr))?;
        Ok(me)
    }
    /// Encodes a synthetic TC 11 report. Altitude must be exactly
    /// representable in 25-foot steps.
    pub fn from_degrees(lat: f64, lon: f64, feet: i32, odd: bool) -> Result<Self, ProtoError> {
        if !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
            || !(-1000..=50175).contains(&feet)
            || feet % 25 != 0
        {
            return Err(ProtoError::Field("airborne position"));
        }
        let n = ((feet + 1000) / 25) as u16;
        Ok(Self {
            type_code: 11,
            status: 0,
            altitude_code: ((n & !15) << 1) | 16 | (n & 15),
            utc: false,
            odd,
            lat_cpr: cell(lat, 60 - i32::from(odd)),
            lon_cpr: cell(lon, (zones(lat) - i32::from(odd)).max(1)),
        })
    }
    /// Interprets the altitude independently of the position pair.
    pub fn altitude(self) -> Altitude {
        let raw = self.altitude_code;
        if self.type_code >= 20 {
            Altitude::Metres(raw)
        } else if raw == 0 {
            Altitude::Unavailable
        } else if raw & 16 == 0 {
            Altitude::Gillham(raw)
        } else {
            Altitude::Feet(i32::from(((raw >> 1) & !15) | (raw & 15)) * 25 - 1000)
        }
    }
}

impl super::AdsbMessage {
    /// Globally resolves the newer of two airborne positions. Supply the
    /// older message and their elapsed time. Rejects pairs over ten seconds
    /// apart, mismatched addresses, grid zones or altitude sources.
    pub fn location(
        &self,
        older: &Self,
        elapsed: std::time::Duration,
    ) -> Result<crate::Location, ProtoError> {
        use super::Payload;
        let (Payload::Airborne(new), Payload::Airborne(old)) = (&self.payload, &older.payload)
        else {
            return Err(ProtoError::Unsupported("non-airborne pair"));
        };
        new.encode()?;
        old.encode()?;
        if self.icao != older.icao
            || self.icao > 0xffffff
            || new.odd == old.odd
            || (new.type_code >= 20) != (old.type_code >= 20)
            || elapsed > std::time::Duration::from_secs(10)
        {
            return Err(ProtoError::Field("CPR pair"));
        }
        let (even, odd) = if new.odd { (old, new) } else { (new, old) };
        let y0 = f64::from(even.lat_cpr) / SCALE;
        let y1 = f64::from(odd.lat_cpr) / SCALE;
        let j = (59.0 * y0 - 60.0 * y1 + 0.5).floor();
        let latitude = |n: f64, y: f64| {
            let lat = 360.0 / n * (j.rem_euclid(n) + y);
            if lat >= 270.0 { lat - 360.0 } else { lat }
        };
        let lat0 = latitude(60.0, y0);
        let lat1 = latitude(59.0, y1);
        let nl = zones(lat0);
        if lat0.abs() > 90.0 || lat1.abs() > 90.0 || nl != zones(lat1) {
            return Err(ProtoError::Field("CPR zone"));
        }
        let x0 = f64::from(even.lon_cpr) / SCALE;
        let x1 = f64::from(odd.lon_cpr) / SCALE;
        let m = (x0 * f64::from(nl - 1) - x1 * f64::from(nl) + 0.5).floor();
        let n = f64::from((nl - i32::from(new.odd)).max(1));
        let (lat, x) = if new.odd { (lat1, x1) } else { (lat0, x0) };
        let lon = 360.0 / n * (m.rem_euclid(n) + x);
        crate::Location::new(lat, if lon >= 180.0 { lon - 360.0 } else { lon })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_and_extremes() -> Result<(), ProtoError> {
        for lat in [91.0, f64::NAN] {
            assert!(AirbornePosition::from_degrees(lat, 0.0, 0, false).is_err());
        }
        assert!(AirbornePosition::from_degrees(42.0, 0.0, 1, false).is_err());
        let mut a = AirbornePosition::from_degrees(87.0, 180.0, -1000, true)?;
        assert_eq!(a.altitude(), Altitude::Feet(-1000));
        a.altitude_code = 0;
        assert_eq!(a.altitude(), Altitude::Unavailable);
        a.altitude_code = 8;
        assert_eq!(a.altitude(), Altitude::Gillham(8));
        a.type_code = 22;
        assert_eq!(a.altitude(), Altitude::Metres(8));
        a.type_code = 23;
        assert!(a.encode().is_err());
        assert_eq!(zones(-89.5), 1);
        Ok(())
    }
}
