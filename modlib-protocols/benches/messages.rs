//! One decoded report per iteration, excluding RF processing.
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use modlib_protocols::{
    adsb::AdsbMessage,
    ais::AisMessage,
    aprs::Position,
    rds::{Group, StationText},
};
use std::hint::black_box;

fn messages(c: &mut Criterion) {
    let mut group = c.benchmark_group("messages");
    group.throughput(Throughput::Elements(1));
    group.bench_function("aprs_position", |b| {
        b.iter(|| Position::parse(black_box("!4903.50N/07201.75W>")).expect("position"))
    });
    let nmea = ["!AIVDM,1,1,,B,177KQJ5000G?tO`K>RA1wUbN0TKH,0*5C"];
    group.bench_function("ais_nmea", |b| {
        b.iter(|| AisMessage::from_nmea(black_box(&nmea)).expect("position"))
    });
    let df17 = [
        0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x98,
    ];
    group.bench_function("df17", |b| {
        b.iter(|| AdsbMessage::parse(black_box(&df17)).expect("identification"))
    });
    let names = Group::station_name(42, *b"RADIO FM", true);
    group.bench_function("rds_name", |b| {
        b.iter(|| {
            let mut text = StationText::default();
            for g in black_box(names) {
                text.push(g);
            }
            text.name().copied().expect("complete")
        })
    });
    group.finish();
}
criterion_group!(benches, messages);
criterion_main!(benches);
