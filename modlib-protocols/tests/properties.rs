//! Reproducible payload and transport round trips over the supported ranges.
use modlib::frame::{Frame, FrameMeta};
use modlib_protocols::{
    ais::{self, AisMessage, Report},
    aprs,
    ax25::{Address, Ax25Frame},
    rds::{Group, StationText},
};
use proptest::{prelude::*, test_runner::RngSeed};

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: RngSeed::Fixed(0x65),..ProptestConfig::default()})]

    #[test]
    fn ais_nmea_coordinates(lat in -54_000_000i32..=54_000_000, lon in -108_000_000i32..=108_000_000,
        mmsi in 1u32..=999_999_999, kind in prop::sample::select(vec![1u8,2,3,18]), radio in 0u32..524288,
        speed in 0u16..=1022, second in 0u8..=63)
    {
        let mut p=ais::Position::new(kind).expect("supported type");
        p.latitude=Some(f64::from(lat)/600000.0);
        p.longitude=Some(f64::from(lon)/600000.0);
        p.speed=Some(f64::from(speed)/10.0);
        p.radio=radio;
        p.second=second;
        let msg=AisMessage{repeat:0,mmsi,report:Report::Position(p)};
        let lines=msg.to_nmea('B',0).expect("representable");
        prop_assert_eq!(AisMessage::from_nmea(&[&lines[0]]), Ok(msg));
    }

    #[test]
    fn aprs_quantization(lat in -90f64..=90.0,lon in -180f64..=180.0, messaging in any::<bool>()){
        let position=aprs::Position{latitude:lat,longitude:lon,messaging,table:'/',symbol:'>',time:None,comment:String::new()};
        let wire=position.encode().expect("within range");
        let p=aprs::Position::parse(&wire).expect("valid");
        prop_assert_eq!(p.encode(),Ok(wire));
        prop_assert!((p.latitude-lat).abs()<=1.0/12000.0+1e-12);
        prop_assert!((p.longitude-lon).abs()<=1.0/12000.0+1e-12);
    }

    #[test]
    fn ax25_information_and_path(info in prop::collection::vec(any::<u8>(),0..=256),
        path in prop::collection::vec((0u8..=15,any::<bool>()),0..=8), poll in any::<bool>()){
        let addr=|call,ssid,flag|Address::new(call,ssid,flag).expect("legal address");
        let mut packet=Ax25Frame::ui(addr("APRS",0,true),addr("N0CALL",0,false),&info).expect("bounded");
        packet.path=path.iter().map(|&(ssid,flag)|addr("RELAY",ssid,flag)).collect();
        packet.poll_final=poll;
        let wire=packet.encode().expect("valid frame");
        let frame=Frame::from_slice(&wire,wire.len()*8,Some(true),FrameMeta::default()).expect("aligned");
        prop_assert_eq!(Ax25Frame::from_frame(&frame),Ok(packet));
    }

    #[test]
    fn radio_text_in_reverse(text in "[ -~]{0,64}",pi in any::<u16>(),version_b in any::<bool>()){
        let data=&text.as_bytes()[..text.len().min(if version_b {32}else{64})];
        let groups=Group::radio_text(pi,data,version_b,true).expect("bounded");
        let mut rx=StationText::default();
        for group in groups.into_iter().rev() {
            rx.push(group);
            rx.push(group);
        }
        prop_assert_eq!(rx.radio_text(),Some(data));
    }
}
