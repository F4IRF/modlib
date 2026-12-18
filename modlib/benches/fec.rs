//! Decoder throughput measured in channel symbols, with reusable buffers.
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use modlib::{Block, fec::*};
use std::hint::black_box;

fn run<B: Block>(c: &mut Criterion, name: &str, mut block: B, samples: &[B::In]) {
    let mut group = c.benchmark_group("fec");
    group.throughput(Throughput::Elements(samples.len() as u64));
    let mut out = vec![];
    block.process(samples, &mut out);
    group.bench_function(name, |b| {
        b.iter(|| {
            block.reset();
            out.clear();
            block.process(black_box(samples), &mut out);
            black_box(&out);
        })
    });
    group.finish();
}

fn repair<C: BlockCode>(c: &mut Criterion, name: &str, code: C, errors: usize) {
    let mut damaged = code.encode(&vec![1; code.k()]).expect("payload");
    for bit in damaged.iter_mut().take(errors) {
        *bit ^= 1;
    }
    run(
        c,
        name,
        CodeStream::decoder(code).expect("decoder"),
        &damaged.repeat(16),
    );
}

fn throughput(c: &mut Criterion) {
    let bits: Vec<_> = (0..4096)
        .map(|k| ((k * 7 + k / 9 + k / 7) % 2) as u8)
        .collect();
    run(
        c,
        "lfsr",
        Lfsr::fibonacci(8, 0xa9, 255).expect("taps"),
        &[(); 4096],
    );
    run(c, "scramble", Scrambler::ccsds(), &bits);
    run(
        c,
        "descramble",
        Scrambler::g3ruh(0).expect("seed").inverse(),
        &bits,
    );
    run(c, "forney", Interleaver::dvb(), &bits);
    run(
        c,
        "matrix",
        Interleaver::block(64, 64).expect("dimensions"),
        &bits,
    );
    repair(c, "hamming", Hamming::new(16, 11, true).expect("SECDED"), 1);
    repair(c, "golay", Golay::new(true), 3);
    repair(c, "crc24", Crc::ads_b(), 1);
    repair(c, "bch", Bch::bch_31_21(), 2);
    repair(c, "rs204", ReedSolomon::dvb(), 8);
    repair(c, "rs255", ReedSolomon::ccsds(), 16);

    let code = ConvCode::ccsds();
    run(c, "conv_k7", code.encoder(), &bits);
    let mut wire = vec![];
    code.encoder().process(&bits, &mut wire);
    let llr: Vec<_> = wire
        .iter()
        .map(|&b| if b == 0 { 2.0 } else { -2.0 })
        .collect();
    run(
        c,
        "viterbi_k7",
        Viterbi::new(&code, 56).expect("depth"),
        &llr,
    );

    let ldpc = Ldpc::quasi_cyclic(32, &[vec![0, 1, -1], vec![2, -1, 0]], 8, 0.8).expect("matrix");
    let mut observations = vec![3.0; ldpc.n()];
    observations[0] = -0.5;
    run(c, "ldpc", ldpc, &observations.repeat(16));
}

criterion_group!(benches, throughput);
criterion_main!(benches);
