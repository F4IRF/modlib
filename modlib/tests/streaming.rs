//! Shared streaming contract, exercised with reproducible random partitions.
use modlib::Block;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn check<B: Block>(mut block: B, input: &[B::In], chunks: &[usize])
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut reference = Vec::new();
    block.process(input, &mut reference);
    block.reset();

    let mut output = Vec::new();
    let mut rest = input;
    for &size in chunks {
        let (head, tail) = rest.split_at(size.min(rest.len()));
        block.process(head, &mut output);
        rest = tail;
    }
    block.process(rest, &mut output);
    block.process(&[], &mut output);
    assert_eq!(output, reference);
    block.reset();
    block.process(input, &mut output);
    assert_eq!(&output[reference.len()..], reference);
    assert_eq!(&output[..reference.len()], reference);
}

struct Accumulator(i32);

impl Block for Accumulator {
    type In = i16;
    type Out = i32;

    fn process(&mut self, input: &[i16], out: &mut Vec<i32>) {
        out.extend(input.iter().map(|&x| {
            self.0 += i32::from(x);
            self.0
        }));
    }

    fn reset(&mut self) {
        self.0 = 0;
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64, rng_seed: RngSeed::Fixed(0x5eed), ..ProptestConfig::default()
    })]
    #[test]
    fn streaming_contract(samples in prop::collection::vec(any::<i16>(), 0..400),
                          chunks in prop::collection::vec(0usize..32, 1..40)) {
        check(Accumulator(0), &samples, &chunks);
    }
}
