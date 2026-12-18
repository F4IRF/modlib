//! Frame acquisition and checksums, using borrowed payloads.
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use modlib::{
    Block,
    bits::BitOrder,
    frame::{crc::catalog::CRC32C, *},
};
use std::hint::black_box;

fn measure(c: &mut Criterion, name: &str, wire: &[u8], mut f: impl FnMut(&[u8])) {
    let mut group = c.benchmark_group("frame");
    group.throughput(Throughput::Elements(wire.len() as u64));
    group.bench_function(name, |b| b.iter(|| f(black_box(wire))));
    group.finish();
}

fn consume(view: Frame<&[u8]>) {
    black_box(view);
}

fn throughput(c: &mut Criterion) {
    let data: Vec<_> = (0..=255).cycle().take(4096).collect();
    let mut crc = Crc::new(CRC32C);
    let mut group = c.benchmark_group("crc");
    group.throughput(Throughput::Bytes(data.len() as u64));
    group.bench_function("crc32c", |b| b.iter(|| crc.checksum(black_box(&data))));
    group.finish();
    measure(c, "serial_crc", &data, |bits| {
        crc.reset();
        crc.update_bits(bits);
        black_box(crc.value());
    });

    let marker = SyncWord::new(0x1acffc1d, 32).expect("ASM");
    let mut fixed = FixedFramer::new(marker, 2048)
        .expect("payload")
        .with_crc(CRC32C);
    let mut wire = vec![];
    fixed.encode(&data[..256], &mut wire).expect("fixed frame");
    measure(c, "fixed", &wire, |bits| fixed.process_with(bits, consume));
    let mut hard = SyncDetector::new(&[marker], 2, true).expect("detector");
    let mut out = vec![];
    measure(c, "hard", &wire, |bits| {
        out.clear();
        hard.process(bits, &mut out);
        black_box(&out);
    });
    let llr: Vec<_> = wire
        .iter()
        .map(|&b| if b == 0 { 3.0 } else { -3.0 })
        .collect();
    let mut soft = SoftSyncDetector::new(&[marker], 0.8, true).expect("detector");
    let mut group = c.benchmark_group("frame");
    group.throughput(Throughput::Elements(llr.len() as u64));
    group.bench_function("soft", |b| {
        b.iter(|| {
            out.clear();
            soft.process(black_box(&llr), &mut out);
            black_box(&out);
        })
    });
    group.finish();

    wire.clear();
    let field = LengthField::new(1, 0, 8, BitOrder::MsbFirst).expect("length");
    let mut variable = LengthFramer::new(marker, field, 255).expect("header");
    variable.encode(&data[255..511], &mut wire).expect("packet");
    measure(c, "length", &wire, |bits| {
        variable.process_with(bits, consume)
    });

    wire.clear();
    let mut h = Hdlc::new(1, 256).expect("bounds");
    h.encode(&data[..256], &mut wire).expect("packet");
    measure(c, "hdlc", &wire, |bits| h.process_with(bits, consume));
    wire.clear();
    let mut tm = Ccsds::new(223, Randomization::Long, true).expect("TM");
    tm.encode(&data[..221], &mut wire).expect("frame");
    measure(c, "ccsds", &wire, |bits| tm.process_with(bits, consume));

    wire.clear();
    let mut rds = BlockSync::rds();
    for i in 0..64 {
        rds.encode(i, [0, 1, 2, 4][i as usize % 4], &mut wire)
            .expect("block");
    }
    measure(c, "rds", &wire, |bits| rds.process_with(bits, consume));
    wire.clear();
    let mut ts = BlockSync::mpeg_ts();
    for _ in 0..5 {
        ts.encode(&data[..187], &mut wire).expect("body");
    }
    measure(c, "mpeg_ts", &wire, |bits| {
        ts.reset();
        ts.process_with(bits, consume);
    });
}
criterion_group!(benches, throughput);
criterion_main!(benches);
