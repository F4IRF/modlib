//! AX.25 address and frame wire vectors.
use modlib_protocols::{ProtoError, ax25::Address};

#[test]
fn shifted_address_bytes() -> Result<(), ProtoError> {
    let a = Address::new("APRS", 0, true)?;
    let raw = [0x82, 0xa0, 0xa4, 0xa6, 0x40, 0x40, 0xe0];
    assert_eq!(a.encode(false), raw);
    assert_eq!(a.callsign(), "APRS");
    assert_eq!(a.ssid(), 0);
    assert_eq!(a.to_string(), "APRS");
    assert_eq!(Address::parse(&raw)?, (a, false));
    Ok(())
}

use modlib::{
    Block,
    frame::{Frame, FrameMeta, Hdlc},
};
use modlib_protocols::{Message, ax25::Ax25Frame};
#[test]
fn ui_frames_cross_hdlc() -> Result<(), Box<dyn std::error::Error>> {
    let mut tx = Ax25Frame::ui(
        Address::new("APRS", 0, true)?,
        Address::new("N0CALL", 15, false)?,
        &[0x7e; 256],
    )?;
    tx.poll_final = true;
    for n in 0..=8 {
        tx.path = vec![Address::new("WIDE1", 1, true)?; n];
        let mut h = Hdlc::new(16, 328)?;
        let mut bits = vec![];
        h.encode(&tx.encode()?, &mut bits)?;
        let mut frames = vec![];
        for part in bits.chunks(13) {
            h.process(part, &mut frames);
        }
        let msg = Ax25Frame::decode(&frames[0])?;
        assert_eq!(msg, tx);
        assert!(msg.summary().contains("N0CALL-15"));
        frames[0].crc_ok = false;
        assert_eq!(Ax25Frame::decode(&frames[0]), Err(ProtoError::Integrity));
    }
    Ok(())
}

#[test]
fn invalid_addresses_and_control() -> Result<(), Box<dyn std::error::Error>> {
    let tx = Ax25Frame::ui(
        Address::new("APRS", 0, true)?,
        Address::new("N0CALL", 1, false)?,
        &[],
    )?;
    for (i, bit) in [(6, 1), (13, 1), (14, 1), (15, 15)] {
        let mut b = tx.encode()?;
        b[i] ^= bit;
        let f = Frame::from_slice(&b, b.len() * 8, Some(true), FrameMeta::default())?;
        assert!(Ax25Frame::from_frame(&f).is_err());
    }
    Ok(())
}

use modlib_protocols::aprs::{AprsMessage, Position, Report};
#[test]
fn uncompressed_position_and_status() -> Result<(), Box<dyn std::error::Error>> {
    let text = "@092345z4903.50N/07201.75W>088/036";
    let p = Position::parse(text)?;
    assert!((p.latitude - 49.0583333).abs() < 1e-6);
    assert!((p.longitude + 72.0291667).abs() < 1e-6);
    assert_eq!(p.encode()?, text);
    for report in [Report::Position(p), Report::Status("ready".to_owned())] {
        let msg = AprsMessage {
            source: Address::new("N0CALL", 1, false)?,
            destination: Address::new("APRS", 0, true)?,
            path: vec![],
            report,
        };
        let body = msg.packet()?.encode()?;
        let frame = Frame::from_slice(&body, body.len() * 8, Some(true), FrameMeta::default())?
            .into_owned();
        assert_eq!(AprsMessage::decode(&frame)?, msg);
        assert!(msg.summary().starts_with("N0CALL-1"));
    }
    Ok(())
}
