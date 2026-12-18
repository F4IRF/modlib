//! Two HDLC frames over NRZ-S, Bell 202 audio and narrowband FM.
//! Run with `cargo run --locked -p modlib --example hdlc`.
use modlib::{
    Block, ConfigError, SampleRate,
    analog::Analog,
    bits::BitOrder,
    digital::Afsk,
    frame::Hdlc,
    line::{Nrzi, SymbolToBits},
};

fn run<B: Block>(mut block: B, samples: &[B::In]) -> Vec<B::Out> {
    let mut out = vec![];
    for chunk in samples.chunks(37) {
        block.process(chunk, &mut out);
    }
    out
}

fn main() -> Result<(), ConfigError> {
    let fs = SampleRate::new(48000)?;
    let (audio_tx, audio_rx) = Afsk::BELL_202.link(fs, 40)?;
    let (radio_tx, radio_rx) = Analog::nbfm().link(fs)?;
    let hdlc = Hdlc::new(1, 256)?;
    let nrzi = Nrzi::space(0);
    let tones = SymbolToBits::new(2, BitOrder::LsbFirst)?;

    let mut bits = vec![];
    let message = b"modlib \x7e\xff";
    let all: Vec<_> = (0..=255).collect();
    hdlc.encode(message, &mut bits)?;
    hdlc.append(&all, &mut bits)?;
    let levels = run(nrzi.encoder(), &bits);
    let audio = run(audio_tx, &run(tones.joiner(), &levels));
    let iq = run(radio_tx, &audio);

    let received = run(audio_rx, &run(radio_rx, &iq));
    let serial = run(nrzi, &run(tones, &received));
    let frames = run(hdlc, &serial);
    assert_eq!(frames.len(), 2);
    for (frame, expected) in frames.iter().zip([message.as_slice(), &all]) {
        assert!(frame.crc_ok);
        assert_eq!(frame.bytes, expected);
        println!(
            "Fanion au bit {}, {} octets, FCS valide",
            frame.meta.start,
            frame.bytes.len()
        );
    }
    Ok(())
}

#[test]
fn recovers_both_payloads() -> Result<(), ConfigError> {
    main()
}
