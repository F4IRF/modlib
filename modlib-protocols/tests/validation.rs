//! A successful transport checksum cannot validate application fields.
use modlib::{
    frame::{Frame, FrameMeta},
    proto::fields::Field,
};
use modlib_protocols::{
    Message, ProtoError,
    adsb::AdsbMessage,
    ais::{AisMessage, Position, Report},
    aprs::{self, AprsMessage},
    ax25::{Address, Ax25Frame},
    rds::{Group, GroupDecoder},
};

fn checked(bytes: &[u8], bits: usize) -> Frame {
    Frame::from_slice(bytes, bits, Some(true), FrameMeta::default())
        .expect("storage")
        .into_owned()
}

#[test]
fn malformed_but_checked_frames() {
    let short = checked(&[0; 2], 15);
    assert_eq!(Ax25Frame::decode(&short), Err(ProtoError::Length));
    assert_eq!(AdsbMessage::decode(&short), Err(ProtoError::Length));
    assert_eq!(AisMessage::decode(&short), Err(ProtoError::Length));
    assert_eq!(Group::decode(&short), Err(ProtoError::Length));
    let mut decoder = GroupDecoder::default();
    assert_eq!(decoder.push(&short), Err(ProtoError::Length));
    let mut bad = checked(&[0; 2], 16);
    assert!(decoder.push(&bad).is_err());
    bad.meta.block_index = Some(5);
    assert!(decoder.push(&bad).is_err());
    decoder.finish().expect("bad blocks discarded");
}

#[test]
fn ais_bad_coordinates_and_heading() -> Result<(), ProtoError> {
    let mut msg = AisMessage {
        repeat: 0,
        mmsi: 1,
        report: Report::Position(Position::new(1)?),
    };
    assert!(msg.summary().contains("unavailable"));
    for (offset, width, value) in [
        (0, 6, 6),
        (8, 30, 0),
        (61, 28, 110_000_000),
        (116, 12, 3601),
        (128, 9, 360),
    ] {
        let mut raw = msg.encode()?;
        Field::new("corrupt", offset, width).write(&mut raw, value)?;
        assert!(AisMessage::decode(&checked(&raw, 168)).is_err());
    }
    assert_eq!(
        AisMessage::parse(&msg.encode()?[..20]),
        Err(ProtoError::Length)
    );
    msg.repeat = 4;
    assert!(msg.encode().is_err());
    Ok(())
}

#[test]
fn wrong_pid_status_and_truncated_path() -> Result<(), ProtoError> {
    let mut frame = Ax25Frame::ui(
        Address::new("APRS", 0, true)?,
        Address::new("N0CALL", 2, false)?,
        b">OK",
    )?;
    frame.pid = 0xcc;
    assert!(AprsMessage::parse(frame.clone()).is_err());
    frame.pid = 0xf0;
    frame.info = b">\x00".to_vec();
    assert!(AprsMessage::parse(frame.clone()).is_err());
    frame.path.push(Address::new("WIDE1", 1, true)?);
    let wire = frame.encode()?;
    assert_eq!(
        Ax25Frame::decode(&checked(&wire[..22], 176)),
        Err(ProtoError::Length)
    );

    let timed = "/111213h4903.50N/07201.75W>";
    let mut p = aprs::Position::parse(timed)?;
    assert_eq!(p.encode()?, timed);
    p.comment = "a".repeat(230);
    assert_eq!(p.encode(), Err(ProtoError::Length));
    for raw in [
        "?unknown",
        "/111213x4903.50N/07201.75W>",
        "!4903.50N*07201.75W>",
    ] {
        assert!(aprs::Position::parse(raw).is_err());
    }
    Ok(())
}
