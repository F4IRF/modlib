//! Public AIS broadcasts and transport conversions.
use modlib_protocols::{
    Message, ProtoError,
    ais::{AisMessage, Position, Report},
};

#[test]
fn gpsd_position_vector() -> Result<(), ProtoError> {
    let b = [
        0x04, 0x71, 0xdb, 0x85, 0xa1, 0x40, 0x00, 0x05, 0xcf, 0xf1, 0xfa, 0x1b, 0x3a, 0x24, 0x41,
        0xfe, 0x5a, 0x9e, 0x02, 0x46, 0xd8,
    ];
    let m = AisMessage::parse(&b)?;
    assert_eq!(m.mmsi, 477553000);
    assert_eq!(m.encode()?, b);
    assert!(m.summary().contains("47.58283, -122.34583"));
    Ok(())
}
#[test]
fn classes_and_unavailable_readings() -> Result<(), ProtoError> {
    for kind in [1, 2, 3, 18] {
        let mut p = Position::new(kind)?;
        assert_eq!(p.navigation_status(), (kind != 18).then_some(15));
        assert_eq!(p.turn_code(), (kind != 18).then_some(-128));
        for full in [false, true] {
            if full {
                p.longitude = Some(135.125);
                p.latitude = Some(-13.25);
                p.heading = Some(359);
                p.speed = Some(12.4);
                p.course = Some(10.2);
                p.raim = true;
            }
            let m = AisMessage {
                repeat: 1,
                mmsi: 123456789,
                report: Report::Position(p.clone()),
            };
            assert_eq!(AisMessage::parse(&m.encode()?)?, m);
        }
    }
    Ok(())
}

use modlib_protocols::ais::Voyage;
#[test]
fn voyage_text_and_offsets() -> Result<(), ProtoError> {
    let v = Voyage {
        version: 1,
        imo: 1234567,
        callsign: "N0CALL".into(),
        name: "TEST SHIP".into(),
        destination: "PORT".into(),
        vessel_type: 70,
        dimensions: [75, 20, 5, 6],
        fix_type: 3,
        eta: [12, 1, 14, 30],
        draught_dm: 42,
        ready: true,
        spare: false,
    };
    let msg = AisMessage {
        repeat: 0,
        mmsi: 123456789,
        report: Report::Voyage(v),
    };
    let b = msg.encode()?;
    assert_eq!(b.len(), 53);
    assert_eq!(b[29], 70);
    assert!(msg.summary().contains("TEST SHIP"));
    assert_eq!(AisMessage::parse(&b)?, msg);
    Ok(())
}

#[test]
fn gpsd_nmea_position_and_voyage() -> Result<(), ProtoError> {
    let single = "!AIVDM,1,1,,B,177KQJ5000G?tO`K>RA1wUbN0TKH,0*5C";
    let p = AisMessage::from_nmea(&[single])?;
    assert_eq!(p.mmsi, 477553000);
    assert_eq!(p.to_nmea('B', 0)?[0].trim_end(), single);
    let lines = [
        "!AIVDM,2,1,3,B,55P5TL01VIaAL@7WKO@mBplU@<PDhh000000001S;AJ::4A80?4i@E53,0*3E",
        "!AIVDM,2,2,3,B,1@0000000000000,2*55",
    ];
    let v = AisMessage::from_nmea(&lines)?;
    assert_eq!(v.mmsi, 369190000);
    let Report::Voyage(trip) = &v.report else {
        return Err(ProtoError::Field("type"));
    };
    assert_eq!(
        (&trip.callsign[..], &trip.name[..], &trip.destination[..]),
        ("WDA9674", "MT.MITCHELL", "SEATTLE")
    );
    let encoded = v.to_nmea('A', 1)?;
    assert_eq!(AisMessage::from_nmea(&[&encoded[0], &encoded[1]])?, v);
    assert!(AisMessage::from_nmea(&[lines[1], lines[0]]).is_err());
    assert!(AisMessage::from_nmea(&[lines[0], &encoded[1]]).is_err());
    assert!(AisMessage::from_nmea(&[lines[0]]).is_err());
    assert!(v.to_nmea('Z', 0).is_err());
    assert_eq!(
        AisMessage::from_nmea(&["!AIVDM,1,1,,B,0000,0*FF"]),
        Err(ProtoError::Integrity)
    );
    Ok(())
}
