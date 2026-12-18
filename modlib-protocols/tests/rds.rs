//! Validate RDS offsets and four-block assembly.
use modlib::{
    Block,
    frame::{BlockSync, Frame, FrameMeta},
};
use modlib_protocols::{
    Message,
    rds::{Group, GroupDecoder},
};

#[test]
fn rds_assembly_handles_offsets_and_damage() -> Result<(), Box<dyn std::error::Error>> {
    let mut bits = vec![];
    let a = Group::new([0x1234, 0x0400, 0x0102, 0x4142])?;
    let b = Group::new([0x1234, 0x2820, 0x1234, 0x4344])?;
    assert!(a.traffic());
    assert_eq!(b.programme_type(), 1);
    assert!(b.summary().contains("2B"));
    for group in [a, b] {
        group.encode(&mut bits)?;
    }
    let mut rx = BlockSync::rds();
    let mut frames = vec![];
    for part in bits.chunks(7) {
        rx.process(part, &mut frames);
    }
    assert_eq!(frames.len(), 8);
    let mut d = GroupDecoder::default();
    let mut out = vec![];
    for frame in &frames {
        if let Some(g) = d.push(frame)? {
            out.push(g);
        }
    }
    assert_eq!(out, [a, b]);
    assert!(d.push(&frames[1])?.is_none());
    d.push(&frames[0])?;
    assert!(d.finish().is_err());
    assert!(d.push(&frames[2]).is_err());
    d.finish()?;
    frames[0].crc_ok = false;
    assert!(d.push(&frames[0]).is_err());
    let bytes: Vec<_> = a.words().into_iter().flat_map(u16::to_be_bytes).collect();
    let f = Frame::from_slice(&bytes, 64, Some(true), FrameMeta::default())?.into_owned();
    assert_eq!(Group::decode(&f)?, a);
    Ok(())
}

use modlib_protocols::rds::StationText;
#[test]
fn reordered_and_repeated_segments() -> Result<(), Box<dyn std::error::Error>> {
    for version in [true, false] {
        let mut d = StationText::default();
        for g in Group::station_name(1, *b"TEST FM ", version)
            .into_iter()
            .rev()
        {
            d.push(g);
            d.push(g);
        }
        assert_eq!(d.name(), Some(b"TEST FM "));
        let max = if version { 32 } else { 64 };
        for n in 0..=max {
            let text = vec![0x82; n];
            for g in Group::radio_text(1, &text, version, n % 2 != 0)?
                .into_iter()
                .rev()
            {
                d.push(g);
            }
            assert_eq!(d.radio_text(), Some(text.as_slice()));
        }
        let groups = Group::radio_text(1, b"new message", version, true)?;
        d.push(groups[1]);
        assert!(d.radio_text().is_none());
        d.push(Group::station_name(2, *b"NEW FM  ", version)[0]);
        assert_eq!(d.pi(), Some(2));
        assert!(d.name().is_none() && d.radio_text().is_none());
        d.reset();
        assert_eq!(d.pi(), None);
    }
    Ok(())
}

#[test]
fn accented_text_and_conflicting_repeats() -> Result<(), Box<dyn std::error::Error>> {
    use modlib_protocols::rds::{decode_text, encode_text};
    let mut station = StationText::default();
    for g in Group::station_name(42, *b"STATION ", false) {
        station.push(g);
    }
    station.push(Group::station_name(42, *b"FM TEST ", false)[0]);
    assert!(station.name().is_none());
    let codes = encode_text("Cœur d'été")?;
    for g in Group::radio_text(42, &codes, false, false)? {
        station.push(g);
    }
    station.push(Group::new([42, 0x1000, 0, 0])?);
    assert_eq!(
        decode_text(station.radio_text().expect("all segments"))?,
        "Cœur d'été"
    );
    station.push(Group::radio_text(42, b"new text", false, false)?[0]);
    assert!(station.radio_text().is_none());
    Ok(())
}
