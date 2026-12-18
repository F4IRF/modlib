//! Line decoder throughput in input elements per second.
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use modlib::{
    Block,
    bits::{BitOrder, Pack, Unpack},
    charset::{Ita2, Ita2Encoder, Varicode, VaricodeEncoder},
    line::{Differential, Gray, Manchester, Nrzi, Polarity, SymbolToBits},
};
use std::hint::black_box;

fn measure<B: Block>(c: &mut Criterion, name: &str, mut block: B, input: &[B::In]) {
    let mut group = c.benchmark_group("line");
    group.throughput(Throughput::Elements(input.len() as u64));
    let mut out = Vec::new();
    block.process(input, &mut out);
    group.bench_function(name, |b| {
        b.iter(|| {
            block.reset();
            out.clear();
            block.process(black_box(input), &mut out);
            black_box(&out);
        });
    });
    group.finish();
}

fn receivers(c: &mut Criterion) {
    let order = BitOrder::MsbFirst;
    let bytes: Vec<_> = (0..=255).cycle().take(1024).collect();
    let mut bits = vec![];
    Unpack::new(order).process(&bytes, &mut bits);
    let mut labels = vec![];
    let fmt = SymbolToBits::new(4, order).expect("dibits");
    fmt.joiner().process(&bits, &mut labels);
    let levels: Vec<_> = bits
        .iter()
        .map(|&bit| if bit == 0 { 2.0 } else { -2.0 })
        .collect();

    measure(c, "unpack", Unpack::new(order), &bytes);
    measure(c, "pack", Pack::new(order), &bits);
    measure(c, "split", fmt, &labels);
    measure(c, "join", fmt.joiner(), &bits);
    measure(c, "symbol_scores", fmt.soft(), &levels);
    measure(c, "polarity", Polarity::Inverted, &bits);
    measure(c, "nrzi", Nrzi::space(0), &bits);
    measure(c, "soft_nrzi", Nrzi::space(0).soft(), &levels);
    let phase = Differential::new(4, 0).expect("phase");
    measure(c, "differential", phase, &labels);
    measure(
        c,
        "soft_differential",
        phase.soft(order).expect("binary"),
        &levels,
    );
    let gray = Gray::new(4).expect("Gray");
    measure(c, "gray", gray.clone(), &labels);
    measure(c, "soft_gray", gray.soft(order), &levels);
    measure(
        c,
        "soft_dmr",
        Gray::custom(&Gray::DMR).expect("DMR").soft(order),
        &levels,
    );
    let mode = Manchester::Differential { initial: 1 };
    let mut cells = vec![];
    mode.encoder().process(&bits, &mut cells);
    measure(c, "manchester", mode.decoder(), &cells);
    measure(c, "soft_manchester", mode.soft(), &levels);

    let text: Vec<_> = "CQ MODLIB 73\r\n".repeat(80).chars().collect();
    bits.clear();
    Ita2Encoder::default().process(&text, &mut bits);
    measure(c, "ita2", Ita2::default(), &bits);
    bits.clear();
    VaricodeEncoder::default().process(&text, &mut bits);
    measure(c, "varicode", Varicode::default(), &bits);
}

criterion_group!(benches, receivers);
criterion_main!(benches);
