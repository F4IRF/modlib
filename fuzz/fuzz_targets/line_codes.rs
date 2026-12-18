#![no_main]
//! Check fragmented and contiguous decoding on arbitrary bits and LLRs.
use libfuzzer_sys::fuzz_target;
use modlib::{
    Block,
    bits::{BitOrder, Pack},
    charset::{Ita2, Varicode},
    line::{Differential, Gray, Manchester, Nrzi, Polarity, SymbolToBits},
};

fn compare<B: Block>(mut block: B, input: &[B::In], size: usize) -> Vec<B::Out>
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut split = Vec::new();
    let mut single = Vec::new();
    for piece in input.chunks(size) {
        block.process(piece, &mut split);
        block.process(&[], &mut split);
    }
    block.reset();
    block.process(input, &mut single);
    assert_eq!(split, single);
    split
}

fuzz_target!(|bytes: &[u8]| {
    let Some((&config, data)) = bytes.split_first() else {
        return;
    };
    let size = usize::from(config % 17) + 1;
    let order = if config & 1 == 0 {
        BitOrder::MsbFirst
    } else {
        BitOrder::LsbFirst
    };
    let initial = config >> 7;
    let alphabet = 1u32 << (1 + config % 16);
    let biphase = Manchester::Differential { initial };
    let format = SymbolToBits::new(alphabet, order).expect("power of two");
    let phase = Differential::new(alphabet, u16::from(initial)).expect("phase");
    let labels = compare(format.joiner(), data, size);
    compare(phase, &labels, size);
    compare(Pack::new(order), data, size);
    compare(biphase.decoder(), data, size);
    compare(Ita2::default(), data, size);
    compare(Varicode::default(), data, size);

    let llr: Vec<_> = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&p| f32::from_le_bytes(p))
        .collect();
    let map = Gray::custom(&Gray::DVB_S2_8PSK).expect("mapping");
    for out in [
        compare(Polarity::Inverted.soft(), &llr, size),
        compare(phase.soft(order).expect("binary"), &llr, size),
        compare(Nrzi::space(initial).soft(), &llr, size),
        compare(biphase.soft(), &llr, size),
        compare(format.soft(), &llr, size),
        compare(map.clone().soft(order), &llr, size),
        compare(map.scores(order), &llr, size),
    ] {
        assert!(out.iter().all(|x| x.is_finite()));
    }
});
