//! Shared streaming contract, exercised with reproducible random partitions.
use modlib::{Block, Complex32, SampleRate, dsp::*};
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64, rng_seed: RngSeed::Fixed(0x5eed), ..ProptestConfig::default()
    })]
    #[test]
    fn streaming_contract(samples in prop::collection::vec(any::<i16>(), 0..400),
                          chunks in prop::collection::vec(0usize..32, 1..40)) {
        let real: Vec<_> = samples.iter().map(|&x| f32::from(x)/32768.0).collect();
        let iq: Vec<_> = real.iter().zip(real.iter().rev()).map(|(&i,&q)| Complex32::new(i,q)).collect();
        let rate = SampleRate::new(48_000).expect("positive");
        check(Mixer::new(rate, 12_345.0).expect("offset"), &iq, &chunks);
        #[cfg(feature="fft")] check(Channelizer::new(5,9).expect("bank"), &iq, &chunks);
        check(Goertzel::new(rate,1209.0,32).expect("tone"), &real, &chunks);
        check(Hilbert::new(31).expect("length"), &real, &chunks);
        check(Cic::new(7,3).expect("factor"), &iq, &chunks);
        check(Biquad::new([0.3,0.2,0.1],[-0.2,0.1]).expect("stable"), &real, &chunks);
        check(IqCorrection::new(1.1,-0.05).expect("calibration"), &iq, &chunks);
        check(Afc::new(rate,32).expect("length"), &iq, &chunks);
        check(NoiseBlanker::new(1.0,2).expect("limit"), &iq, &chunks);
        check(Squelch::new(rate,0.0001,-3.0,-6.0).expect("gate"), &iq, &chunks);
        check(Agc::new(rate,0.5,0.001,0.01,20.0).expect("gain"), &iq, &chunks);
        check(DcBlocker::new(rate,20.0).expect("corner"), &iq, &chunks);
        check(Correlator::new(&[1.0_f32,-1.0,1.0],0.8).expect("reference"), &real, &chunks);
        check(SnrEstimator::new(32).expect("window"), &iq, &chunks);
        check(PowerMeter::new(rate,0.001).expect("time"), &iq, &chunks);
        #[cfg(feature="fft")] check(Spectrum::new(rate,16,5,3,firdes::Window::Hamming).expect("PSD"), &iq, &chunks);
        #[cfg(feature="fft")] check(Fft::new(17).expect("length"), &iq, &chunks);
        check(Resampler::fractional(1.0001).expect("ratio"), &iq, &chunks);
        check(Resampler::new(2,5).expect("ratio"), &real, &chunks);
        check(Resampler::new(3,2).expect("ratio"), &iq, &chunks);
        check(FirDecimator::new(4,&[0.3,-0.2,0.1]).expect("finite"), &iq, &chunks);
        check(Fir::new(&[0.3,-0.2,0.1]).expect("finite"), &iq, &chunks);
        check(Fir::new(&[0.3,-0.2,0.1]).expect("finite"), &real, &chunks);
    }
}
