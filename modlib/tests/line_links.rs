//! Line codes through matched layer-2 modems. Inputs contain no packet framing.
use modlib::{
    Block, ConfigError, SampleRate,
    analog::Analog,
    bits::{BitOrder, Pack, Unpack},
    digital::{Afsk, Cpfsk},
    line::{Gray, Nrzi, SymbolToBits},
};

fn run<B: Block>(mut block: B, input: &[B::In]) -> Vec<B::Out> {
    let mut output = Vec::new();
    for piece in input.chunks(13) {
        block.process(piece, &mut output);
    }
    output
}

#[test]
fn lsb_first_nrzi_through_fm_audio() -> Result<(), ConfigError> {
    let rate = SampleRate::new(48_000)?;
    let (audio_tx, audio_rx) = Afsk::BELL_202.link(rate, 40)?;
    let (radio_tx, radio_rx) = Analog::nbfm().link(rate)?;
    let bits = SymbolToBits::new(2, BitOrder::LsbFirst)?;
    let nrzi = Nrzi::space(0);
    let bytes: Vec<_> = (0..=255).collect();

    let data = run(Unpack::new(BitOrder::LsbFirst), &bytes);
    let levels = run(nrzi.encoder(), &data);
    let symbols = run(bits.joiner(), &levels);
    let audio = run(audio_tx, &symbols);
    let iq = run(radio_tx, &audio);

    let demodulated = run(radio_rx, &iq);
    let received = run(audio_rx, &demodulated);
    let decoded = run(nrzi, &run(bits, &received));
    assert_eq!(decoded, data);
    assert_eq!(run(Pack::new(BitOrder::LsbFirst), &decoded), bytes);
    Ok(())
}

#[test]
fn dmr_dibits_through_shaped_four_level_fsk() -> Result<(), ConfigError> {
    let (mut tx, rx) = Cpfsk::new(4, 0.27)
        .rrc(0.2)
        .link(SampleRate::new(48_000)?, 10)?;
    let map = Gray::custom(&Gray::DMR)?;
    let format = SymbolToBits::new(4, BitOrder::MsbFirst)?;
    let bytes: Vec<_> = (0..=255).collect();
    let data = run(Unpack::new(BitOrder::MsbFirst), &bytes);
    let tones = run(map.clone().inverse(), &run(format.joiner(), &data));
    let mut iq = vec![];
    tx.process(&tones, &mut iq);
    tx.drain(&mut iq);

    let labels = run(map, &run(rx, &iq));
    let decoded = run(format, &labels);
    assert_eq!(decoded, data);
    assert_eq!(run(Pack::new(BitOrder::MsbFirst), &decoded), bytes);
    Ok(())
}
