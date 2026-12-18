#![no_main]
//! Exercise decoders even when a lower layer accepted malformed content.
use libfuzzer_sys::fuzz_target;
use modlib::{
    frame::{Frame, FrameMeta},
    proto::{bcd, fields::Field},
};
use modlib_protocols::{
    Message,
    adsb::AdsbMessage,
    ais::AisMessage,
    aprs::{AprsMessage, Position},
    ax25::Ax25Frame,
    rds::{Group, GroupDecoder, StationText},
};

fn verified(data: &[u8]) -> Frame {
    Frame::from_slice(data, data.len() * 8, Some(true), FrameMeta::default())
        .expect("aligned")
        .into_owned()
}

fuzz_target!(|data: &[u8]| {
    let frame = verified(data);
    let _ = Ax25Frame::decode(&frame);
    let _ = AprsMessage::decode(&frame);
    let _ = Group::decode(&frame);
    let _ = AdsbMessage::decode(&frame);
    if let Ok(msg) = AisMessage::decode(&frame) {
        let nmea = msg.to_nmea('A', 1).expect("valid AIS");
        let lines: Vec<_> = nmea.iter().map(String::as_str).collect();
        assert_eq!(AisMessage::from_nmea(&lines), Ok(msg));
    }
    if let Ok(text) = std::str::from_utf8(data) {
        let lines: Vec<_> = text.lines().take(10).collect();
        let _ = AisMessage::from_nmea(&lines);
        if let Ok(pos) = Position::parse(text) {
            assert_eq!(pos.encode().as_deref(), Ok(text));
        }
    }
    if let Ok(decimal) = bcd::decode(data) {
        assert_eq!(bcd::encode(&decimal).as_deref(), Ok(data));
    }
    if let [a, b, ..] = data {
        let _ = Field::new("field", usize::from(*a), *b).signed(data);
    }
    if let Some(raw) = data.get(..11) {
        let mut f = verified(raw);
        f.bytes[0] = 0x8d;
        if let Ok(msg) = AdsbMessage::decode(&f) {
            assert_eq!(
                AdsbMessage::parse(&msg.encode().expect("valid DF17")),
                Ok(msg)
            );
        }
    }
    let mut groups = GroupDecoder::default();
    let mut station = StationText::default();
    for (i, pair) in data.as_chunks::<2>().0.iter().enumerate() {
        let mut f = verified(pair);
        f.meta.start = i as u64 * 26;
        f.meta.block_index = Some([0, 1, 2, 4][i % 4]);
        if let Ok(Some(g)) = groups.push(&f) {
            station.push(g);
            let _ = station.radio_text();
        }
    }
});
