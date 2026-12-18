//! Message validation and wire-format helpers.
use modlib::{
    frame::{Frame, FrameMeta},
    proto::{ProtoError, checked},
};

#[test]
fn frame_guard_rejects_bad_missing_and_inconsistent_checks() {
    for (status, expected) in [
        (Some(false), ProtoError::Integrity),
        (None, ProtoError::Unchecked),
    ] {
        let mut frame = Frame::from_slice(&[42], 8, status, FrameMeta::default())
            .expect("one byte")
            .into_owned();
        assert_eq!(checked(&frame), Err(expected));
        frame.bit_len = usize::MAX;
        assert_eq!(checked(&frame), Err(ProtoError::Length));
    }
}

use modlib::{bits::BitOrder, proto::fields::Field};
use proptest::{prelude::*, test_runner::RngSeed};
proptest! {
    #![proptest_config(ProptestConfig { cases: 256,rng_seed:RngSeed::Fixed(0x651d),..ProptestConfig::default()})]
    #[test]
    fn signed_fields_roundtrip(width in 1u8..=64, offset in 0usize..=16, raw in any::<i64>()){
        for order in [BitOrder::MsbFirst,BitOrder::LsbFirst]{
            let value=raw>>(64-width);
            let f=Field::new("longitude",offset,width).order(order);
            let mut buf=[0xaa;10];
            f.write_signed(&mut buf,value)?;
            prop_assert_eq!(f.signed(&buf)?,value);
        }
    }
}

#[test]
fn no_access_to_padding() {
    let frame =
        Frame::from_slice(&[0x87, 0x80], 9, Some(true), FrameMeta::default()).expect("9 bits");
    assert_eq!(Field::new("flag", 8, 1).read_frame(&frame), Ok(1));
    assert_eq!(
        Field::new("body", 7, 3).read_frame(&frame),
        Err(ProtoError::Field("body"))
    );
}

use modlib::proto::bcd;
proptest! {
    #![proptest_config(ProptestConfig { cases: 100,rng_seed:RngSeed::Fixed(0x6bcd),..Default::default()})]
    #[test]
    fn decimal_round_trip(text in "[0-9]{0,40}"){
        prop_assert_eq!(bcd::decode(&bcd::encode(&text)?)?,text);
    }
}

#[test]
fn checksums_on_nmea_and_binary() {
    use modlib::proto::checksum::*;
    assert_eq!(
        xor(b"GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,",),
        0x47
    );
    assert_eq!(sum8(&[0x01, 0x02, 0xff]), 2);
    assert_eq!(fletcher16(b"abcdefgh"), 0x0627);
}

#[test]
fn ais_alphabet_and_aircraft_callsign() -> Result<(), ProtoError> {
    use modlib::proto::sixbit::Alphabet;
    let mut codes = [0; 64];
    let text: String = (32..=95).map(char::from).collect();
    Alphabet::Ais.encode(&text, &mut codes)?;
    assert_eq!(Alphabet::Ais.decode(&codes)?, text);
    assert_eq!(Alphabet::Ais.decode(&[1, 2, 0, 0])?, "AB");
    assert_eq!(
        Alphabet::Adsb.decode(&[11, 12, 13, 49, 48, 50, 51, 32])?,
        "KLM1023"
    );
    Ok(())
}
