//! Standard wire formats via the optional serde feature.
#![cfg(feature = "serde")]

use modlib_protocols::{Location, aprs::Position};
use serde_json::{json, to_value};

#[test]
fn geographic_order_and_validation() -> Result<(), Box<dyn std::error::Error>> {
    let report = Position::parse("!4900.00N/07230.00W>")?;
    assert_eq!(to_value(&report)?["longitude"], -72.5);
    assert_eq!(
        to_value(report.location()?.geojson()?)?,
        json!({"type":"Point","coordinates":[-72.5,49.0]})
    );
    for latitude in [91.0, f64::NAN, f64::INFINITY] {
        assert!(
            Location {
                latitude,
                longitude: 10.0
            }
            .geojson()
            .is_err()
        );
    }
    Ok(())
}

use modlib_protocols::{export::Timestamp, rds::Group};
#[test]
fn utc_message_timestamp() -> Result<(), Box<dyn std::error::Error>> {
    let group = Group::new([0xabcd, 0, 0, 0])?;
    let timestamp = Timestamp::utc(2000, 2, 29, 12, 30, 1, 7)?;
    assert_eq!(
        to_value(timestamp.at(&group))?,
        json!({
            "timestamp":"2000-02-29T12:30:01.000000007Z","message":{"words":[43981,0,0,0]}
        })
    );
    assert_eq!(
        to_value(Timestamp::utc(1970, 1, 1, 0, 0, 0, 0)?)?,
        "1970-01-01T00:00:00Z"
    );
    for (year, month, day) in [
        (0, 1, 1),
        (1900, 2, 29),
        (2400, 4, 31),
        (2001, 13, 1),
        (2020, 1, 0),
    ] {
        assert!(Timestamp::utc(year, month, day, 0, 0, 0, 0).is_err());
    }
    for (h, m, s, n) in [
        (24, 0, 0, 0),
        (0, 60, 0, 0),
        (0, 0, 60, 0),
        (0, 0, 0, 1_000_000_000),
    ] {
        assert!(Timestamp::utc(2026, 1, 1, h, m, s, n).is_err());
    }
    Ok(())
}

#[test]
fn sigmf_sample_interval() -> Result<(), Box<dyn std::error::Error>> {
    use modlib_protocols::{
        Message,
        export::{annotation, capture},
    };
    let msg = Group::new([1, 0, 0, 0])?;
    let timestamp = Timestamp::utc(2026, 1, 15, 12, 30, 4, 12)?;
    let segment = to_value(capture(0, &timestamp)?)?;
    assert_eq!(
        segment,
        json!({"core:sample_start":0,"core:datetime":"2026-01-15T12:30:04.000000012Z"})
    );
    assert_eq!(
        to_value(annotation(12, 19968, "RDS", &msg)?)?,
        json!({
            "core:sample_start":12,"core:sample_count":19968,
            "core:label":"RDS","core:comment":msg.summary()
        })
    );
    assert!(capture(u64::MAX, &timestamp).is_err());
    for (start, count) in [(0, 0), (0, u64::MAX), (i64::MAX as u64, 2), (u64::MAX, 1)] {
        assert!(annotation(start, count, "RDS", &msg).is_err());
    }
    Ok(())
}
