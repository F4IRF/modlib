//! APRS 1.0.1 uncompressed positions and public station status reports.
use crate::{
    Message, ProtoError,
    ax25::{Address, Ax25Frame},
};
use modlib::frame::Frame;

fn printable(s: &str) -> bool {
    s.bytes().all(|b| (32..=126).contains(&b))
}

fn timestamp(s: &str) -> Result<(), ProtoError> {
    let b = s.as_bytes();
    if b.len() == 7 && b[..6].iter().all(u8::is_ascii_digit) {
        let n = |i: usize| (b[i] - 48) * 10 + (b[i + 1] - 48);
        if match b[6] {
            b'z' | b'/' => (1..=31).contains(&n(0)) && n(2) < 24 && n(4) < 60,
            b'h' => n(0) < 24 && n(2) < 60 && n(4) < 60,
            _ => false,
        } {
            return Ok(());
        }
    }
    Err(ProtoError::Field("APRS time"))
}

fn coordinate(raw: &[u8], lat: bool) -> Result<f64, ProtoError> {
    let deg = if lat { 2 } else { 3 };
    let mut value = 0;
    for (i, &c) in raw[..deg + 5].iter().enumerate() {
        if i == deg + 2 && c == b'.' {
            continue;
        }
        if !c.is_ascii_digit() || i == deg + 2 {
            return Err(ProtoError::Field("APRS minutes"));
        }
        value = value * 10 + u32::from(c - b'0');
    }
    let sign = match (lat, raw[deg + 5]) {
        (true, b'N') | (false, b'E') => 1.0,
        (true, b'S') | (false, b'W') => -1.0,
        _ => return Err(ProtoError::Field("hemisphere")),
    };
    let minutes = value % 10000;
    let angle = f64::from(value / 10000) + f64::from(minutes) / 6000.0;
    if minutes >= 6000 || angle > if lat { 90.0 } else { 180.0 } {
        return Err(ProtoError::Field("coordinate"));
    }
    Ok(sign * angle)
}

fn format_coord(value: f64, lat: bool) -> Result<String, ProtoError> {
    if !value.is_finite() || value.abs() > if lat { 90.0 } else { 180.0 } {
        return Err(ProtoError::Field("coordinate"));
    }
    let n = (value.abs() * 6000.0).round() as u32;
    let dir = match (lat, value.is_sign_negative()) {
        (true, false) => 'N',
        (true, true) => 'S',
        (false, false) => 'E',
        (false, true) => 'W',
    };
    let width = if lat { 2 } else { 3 };
    Ok(format!(
        "{:0width$}{:02}.{:02}{dir}",
        n / 6000,
        n % 6000 / 100,
        n % 100
    ))
}

/// Fixed precision position, in decimal degrees.
///
/// ```
/// use modlib_protocols::aprs::Position;
/// let report = Position::parse("!4903.50N/07201.75W>")?;
/// assert!(report.longitude < 0.0);
/// assert_eq!(report.encode()?, "!4903.50N/07201.75W>");
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Position {
    /// Degrees north.
    pub latitude: f64,
    /// Degrees east.
    pub longitude: f64,
    /// Symbol table identifier or overlay.
    pub table: char,
    /// Map symbol.
    pub symbol: char,
    /// Whether the station can receive messages.
    pub messaging: bool,
    /// Optional seven-character APRS timestamp.
    pub time: Option<String>,
    /// Uninterpreted printable extensions and comment.
    pub comment: String,
}

impl Position {
    /// Checks and extracts the coordinates for mapping.
    pub fn location(&self) -> Result<crate::Location, ProtoError> {
        crate::Location::new(self.latitude, self.longitude)
    }

    /// Parses an entire information field starting with !, =, / or @.
    pub fn parse(text: &str) -> Result<Self, ProtoError> {
        if !printable(text) || text.len() > 256 {
            return Err(ProtoError::Field("APRS text"));
        }
        let Some((&kind, rest)) = text.as_bytes().split_first() else {
            return Err(ProtoError::Length);
        };
        let start = match kind {
            b'!' | b'=' => 1,
            b'/' | b'@' => 8,
            _ => return Err(ProtoError::Unsupported("position format")),
        };
        if rest.len() < start + 18 {
            return Err(ProtoError::Length);
        }
        let time = if start == 8 {
            timestamp(&text[1..8])?;
            Some(text[1..8].to_owned())
        } else {
            None
        };
        let raw = &text.as_bytes()[start..];
        let pos = Self {
            latitude: coordinate(&raw[..8], true)?,
            longitude: coordinate(&raw[9..18], false)?,
            table: char::from(raw[8]),
            symbol: char::from(raw[18]),
            messaging: matches!(kind, b'=' | b'@'),
            time,
            comment: text[start + 19..].to_owned(),
        };
        pos.validate()?;
        Ok(pos)
    }
    fn validate(&self) -> Result<(), ProtoError> {
        if !matches!(self.table,'/'|'\\'|'0'..='9'|'A'..='Z')
            || !self.symbol.is_ascii_graphic()
            || !printable(&self.comment)
        {
            return Err(ProtoError::Field("APRS symbol or comment"));
        }
        if self.comment.len() > 236 - 7 * usize::from(self.time.is_some()) {
            return Err(ProtoError::Length);
        }
        Ok(())
    }
    /// Rounds to the nearest hundredth of an arcminute.
    pub fn encode(&self) -> Result<String, ProtoError> {
        self.validate()?;
        let prefix = match (self.time.is_some(), self.messaging) {
            (true, true) => '@',
            (true, false) => '/',
            (false, true) => '=',
            (false, false) => '!',
        };
        if let Some(t) = &self.time {
            timestamp(t)?;
        }
        Ok(format!(
            "{prefix}{}{}{}{}{}{}",
            self.time.as_deref().unwrap_or(""),
            format_coord(self.latitude, true)?,
            self.table,
            format_coord(self.longitude, false)?,
            self.symbol,
            self.comment
        ))
    }
}

/// Public position or station status.
///
/// ```
/// use modlib_protocols::aprs::Report;
/// assert_eq!(Report::Status("OK".into()).encode()?, ">OK");
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Report {
    /// Uncompressed, full-precision position.
    Position(Position),
    /// Printable status including any optional timestamp.
    Status(String),
}
impl Report {
    /// Builds the AX.25 information field.
    pub fn encode(&self) -> Result<String, ProtoError> {
        match self {
            Self::Position(pos) => pos.encode(),
            Self::Status(text) if printable(text) && text.len() <= 62 => Ok(format!(">{text}")),
            _ => Err(ProtoError::Field("APRS status")),
        }
    }
}

/// An APRS broadcast with its AX.25 route.
///
/// ```
/// use modlib_protocols::aprs::{AprsMessage, Report};
/// use modlib_protocols::ax25::Address;
/// let msg = AprsMessage {
///     source: Address::new("N0CALL", 0, false)?,
///     destination: Address::new("APRS", 0, true)?,
///     path: vec![],
///     report: Report::Status("OK".into()),
/// };
/// assert_eq!(msg.packet()?.info, b">OK");
/// # Ok::<(), modlib_protocols::ProtoError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AprsMessage {
    /// Sender.
    pub source: Address,
    /// Application or destination.
    pub destination: Address,
    /// Ordered path.
    pub path: Vec<Address>,
    /// Interpreted information field.
    pub report: Report,
}
impl AprsMessage {
    /// Interprets an already decoded UI frame.
    pub fn parse(frame: Ax25Frame) -> Result<Self, ProtoError> {
        if frame.pid != 0xf0 {
            return Err(ProtoError::Unsupported("APRS PID"));
        }
        let text = std::str::from_utf8(&frame.info).map_err(|_| ProtoError::Field("APRS text"))?;
        let report = if let Some(s) = text.strip_prefix('>') {
            if !printable(s) || s.len() > 62 {
                return Err(ProtoError::Field("APRS status"));
            }
            Report::Status(s.to_owned())
        } else {
            Report::Position(Position::parse(text)?)
        };
        Ok(Self {
            source: frame.source,
            destination: frame.destination,
            path: frame.path,
            report,
        })
    }
    /// Builds a UI frame for [Ax25Frame::encode].
    pub fn packet(&self) -> Result<Ax25Frame, ProtoError> {
        if self.path.len() > 8 {
            return Err(ProtoError::Length);
        }
        let mut frame = Ax25Frame::ui(
            self.destination.clone(),
            self.source.clone(),
            self.report.encode()?.as_bytes(),
        )?;
        frame.path.clone_from(&self.path);
        Ok(frame)
    }
}
impl Message for AprsMessage {
    fn decode(frame: &Frame) -> Result<Self, ProtoError> {
        Self::parse(Ax25Frame::decode(frame)?)
    }
    fn summary(&self) -> String {
        match &self.report {
            Report::Status(s) => format!("{}  {s}", self.source),
            Report::Position(p) => format!(
                "{}  {:.5}, {:.5}  {}",
                self.source, p.latitude, p.longitude, p.comment
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_coordinates_and_time() {
        for s in [
            "",
            "!",
            "!9060.00N/00000.00E>",
            "!9000.01N/00000.00E>",
            "!0000.00S/18000.01W>",
            "!4903.50A/07201.75W>",
            "!49x3.50N/07201.75W>",
            "!é",
            "/992345z4903.50N/07201.75W>",
            "@235960h4903.50N/07201.75W>",
        ] {
            assert!(Position::parse(s).is_err(), "{s}");
        }
        assert!(format_coord(f64::NAN, true).is_err());
        assert!(Report::Status("line\n".into()).encode().is_err());
    }
}
