//! Optional `serde` projections of decoded messages and coordinates.
use crate::{Location, ProtoError};
use serde::Serialize;

impl Location {
    /// Serializes as a two-dimensional GeoJSON Point (RFC 7946).
    /// Checks coordinates even when constructed from public fields.
    ///
    /// ```
    /// use modlib_protocols::Location;
    /// let point = Location::new(47.0, -1.0)?.geojson()?;
    /// let json = serde_json::to_value(point)?;
    /// assert_eq!(json["coordinates"][0], -1.0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn geojson(self) -> Result<impl Serialize, ProtoError> {
        #[derive(Serialize)]
        struct Point {
            #[serde(rename = "type")]
            kind: &'static str,
            coordinates: [f64; 2],
        }

        let position = Self::new(self.latitude, self.longitude)?;
        Ok(Point {
            kind: "Point",
            coordinates: [position.longitude, position.latitude],
        })
    }
}

/// Receiver time as a UTC RFC 3339 string, with nanosecond precision.
/// A receiver must supply a complete date. Partial on-air time fields
/// (for example an AIS UTC second) are insufficient.
///
/// ```
/// use modlib_protocols::export::Timestamp;
/// let ts = Timestamp::utc(2024, 2, 29, 23, 59, 59, 500_000_000)?;
/// assert_eq!(serde_json::to_value(ts)?, "2024-02-29T23:59:59.500000000Z");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Timestamp(String);

impl Timestamp {
    /// Validates a Gregorian date and UTC clock fields. Leap seconds
    /// are unsupported. A zero fraction is omitted.
    pub fn utc(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        nanos: u32,
    ) -> Result<Self, ProtoError> {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => 28 + u8::from(leap),
            _ => 0,
        };
        if !(1..=9999).contains(&year)
            || day == 0
            || day > days
            || hour > 23
            || minute > 59
            || second > 59
            || nanos >= 1_000_000_000
        {
            return Err(ProtoError::Field("UTC date or time"));
        }
        let base = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        Ok(Self(if nanos == 0 {
            format!("{base}Z")
        } else {
            format!("{base}.{nanos:09}Z")
        }))
    }

    /// Attaches this timestamp to a message without cloning the payload.
    pub fn at<'a, M: crate::Message + Serialize>(&'a self, message: &'a M) -> impl Serialize + 'a {
        #[derive(Serialize)]
        struct Received<'a, M> {
            timestamp: &'a Timestamp,
            message: &'a M,
        }
        Received {
            timestamp: self,
            message,
        }
    }
}

const MAX_SAMPLE: u64 = i64::MAX as u64;

/// Creates a SigMF `captures` entry with the UTC time at `start`.
///
/// ```
/// use modlib_protocols::export::{Timestamp, capture};
/// let time = Timestamp::utc(2026, 1, 1, 0, 0, 0, 1)?;
/// let entry = capture(0, &time)?;
/// assert_eq!(serde_json::to_value(entry)?["core:sample_start"], 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn capture(start: u64, time: &Timestamp) -> Result<impl Serialize + '_, ProtoError> {
    #[derive(Serialize)]
    struct Capture<'a> {
        #[serde(rename = "core:sample_start")]
        start: u64,
        #[serde(rename = "core:datetime")]
        time: &'a Timestamp,
    }
    if start > MAX_SAMPLE {
        return Err(ProtoError::Field("sample start"));
    }
    Ok(Capture { start, time })
}

/// Creates one SigMF `annotations` entry for a nonempty interval of
/// recorded IQ samples. Convert bit offsets to sample indices first.
/// The short label identifies the protocol and the comment describes
/// the message.
///
/// ```
/// use modlib_protocols::{export::annotation, rds::Group};
/// let group = Group::new([42, 0, 0, 0])?;
/// let entry = annotation(100, 19968, "RDS", &group)?;
/// assert_eq!(serde_json::to_value(entry)?["core:sample_count"], 19968);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn annotation<'a, M: crate::Message>(
    start: u64,
    count: u64,
    label: &'a str,
    message: &M,
) -> Result<impl Serialize + 'a + use<'a, M>, ProtoError> {
    #[derive(Serialize)]
    struct Annotation<'a> {
        #[serde(rename = "core:sample_start")]
        start: u64,
        #[serde(rename = "core:sample_count")]
        count: u64,
        #[serde(rename = "core:label")]
        label: &'a str,
        #[serde(rename = "core:comment")]
        comment: String,
    }
    if count == 0 || count > MAX_SAMPLE || start > MAX_SAMPLE - (count - 1) {
        return Err(ProtoError::Field("sample range"));
    }
    Ok(Annotation {
        start,
        count,
        label,
        comment: message.summary(),
    })
}
