#![no_main]
//! Exercise partial CF32 input, non-finite samples, reset and modem state.
use libfuzzer_sys::fuzz_target;
use modlib::{
    Block, Complex32, Hz, SampleRate,
    analog::Analog,
    digital::*,
    io::{Endian, IqFormat},
    sync::TimingDetector,
};

fn run<B: Block<In = Complex32>>(mut rx: B, iq: &[Complex32], chunk: usize) {
    let mut out = Vec::new();
    for part in iq.chunks(chunk) {
        rx.process(part, &mut out);
    }
    let n = out.len();
    rx.reset();
    out.clear();
    rx.process(iq, &mut out);
    assert_eq!(out.len(), n);
}

fuzz_target!(|bytes: &[u8]| {
    let Some((&config, payload)) = bytes.split_first() else {
        return;
    };
    let size = usize::from(config % 31) + 1;
    let mut decoder = IqFormat::Cf32(Endian::Little).decoder();
    let mut iq = Vec::new();
    for part in payload.chunks(size) {
        decoder.process(part, &mut iq);
    }
    assert_eq!(decoder.finish().is_ok(), payload.len() % 8 == 0);
    let fs = SampleRate::new(48000).expect("constant");
    match config % 10 {
        0 => run(Analog::nbfm().link(fs).expect("FM").1, &iq, size),
        1 => run(Pulse::Ppm(4).link(fs, 8).expect("PPM").1, &iq, size),
        2 => run(
            Cpfsk::msk().gaussian(0.3).link(fs, 4).expect("GMSK").1,
            &iq,
            size,
        ),
        3 => run(MfskDemod::new(fs, 8, 4).expect("FSK"), &iq, size),
        4 => run(CssDemod::new(fs, 7).expect("CSS"), &iq, size),
        5 => {
            let plan = Ofdm::new(8, 2, &[0, 4], Constellation::qam(4).expect("QAM")).expect("plan");
            let _ = plan.synchronize(&iq, 0.9);
            run(plan.link(fs, 0.1).expect("OFDM").1, &iq, size);
        }
        6 => run(
            DsssDespreader::new(fs, &[1, -1, 1]).expect("code"),
            &iq,
            size,
        ),
        7 => run(Cpfsk::msk().coherent_msk(fs, 4).expect("MSK").1, &iq, size),
        8 => run(Analog::Pm(2.0).link(fs).expect("PM").1, &iq, size),
        _ => {
            let link = LinearDemod::builder()
                .preset(Linear::Qpsk)
                .sample_rate(fs)
                .symbol_rate(Hz(24000.0))
                .carrier(0.02, 0.0, 0.0)
                .timing(TimingDetector::Gardner, 0.1);
            run(link.build().expect("QPSK"), &iq, size);
        }
    }
});
