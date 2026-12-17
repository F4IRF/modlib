//! End-to-end raw IQ round trips, including partial reads.
use modlib::{
    Block,
    io::{Endian::*, IqFormat::*},
};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128, rng_seed: RngSeed::Fixed(0x1a), ..ProptestConfig::default()
    })]
    #[test]
    fn arbitrary_wire_bits(bytes in prop::collection::vec(any::<u8>(), 0..1024),
                           size in 1usize..32) {
        for format in [Cu8,Cs8,Cs16(Little),Cs16(Big),Cf32(Little),Cf32(Big)] {
            let complete = &bytes[..bytes.len() - bytes.len()%format.bytes_per_sample()];
            let mut samples = Vec::new();
            let mut decoder = format.decoder();
            decoder.process(&[0], &mut samples);
            decoder.reset();
            for chunk in complete.chunks(size) {
                decoder.process(chunk, &mut samples);
                decoder.process(&[], &mut samples);
            }
            decoder.finish().expect("aligned");
            let mut encoded = Vec::new();
            format.encode(&samples, &mut encoded);
            prop_assert_eq!(encoded, complete);
            samples.clear();
            format.decode(complete, &mut samples).expect("aligned");
            let mut encoded = Vec::new();
            format.encode(&samples, &mut encoded);
            prop_assert_eq!(encoded, complete);
        }
    }
}
