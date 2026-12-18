//! Text over a 31.25-baud BPSK loop using PSK31 Varicode and NRZ-S.
//! The matched RRC waveform is synthetic. The two clocks are aligned.
//! Run with `cargo run -p modlib --example varicode`.

use modlib::{
    Bit, Block, ConfigError, Hz, SampleRate,
    bits::BitOrder,
    charset::{Varicode, VaricodeEncoder},
    digital::{Linear, LinearDemod},
    line::{Nrzi, SymbolToBits},
};

fn loopback(text: &str) -> Result<String, ConfigError> {
    let line = Nrzi::space(0);
    let mut bits = Vec::new();
    for ch in text.chars() {
        VaricodeEncoder::encode(ch, &mut bits)?;
    }
    let mut levels = Vec::new();
    line.encoder().process(&bits, &mut levels);
    let mut symbols = Vec::new();
    SymbolToBits::new(2, BitOrder::MsbFirst)?
        .joiner()
        .process(&levels, &mut symbols);

    let link = LinearDemod::builder()
        .preset(Linear::Bpsk)
        .sample_rate(SampleRate::new(1000)?)
        .symbol_rate(Hz(31.25));
    let mut tx = link.modulator()?;
    let mut iq = Vec::new();
    tx.process(&symbols, &mut iq);
    tx.drain(&mut iq);

    let mut demod = link.build()?;
    let mut changes = line.soft();
    let mut decoder = Varicode::default();
    let mut output = Vec::new();
    let mut llr = Vec::new();
    let mut data = Vec::new();
    for chunk in iq.chunks(97) {
        llr.clear();
        demod.process(chunk, &mut llr);
        data.clear();
        changes.process(&llr, &mut data);
        bits.clear();
        bits.extend(data.iter().map(|&l| Bit::from(l < 0.0)));
        decoder.process(&bits, &mut output);
    }
    decoder.finish()?;
    Ok(output.into_iter().collect())
}

fn main() -> Result<(), ConfigError> {
    let message = "CQ MODLIB 73";
    let received = loopback(message)?;
    assert_eq!(received, message);
    println!("{received}");
    Ok(())
}

#[test]
fn full_ascii_over_iq() -> Result<(), ConfigError> {
    let message: String = (0..=127).map(char::from).collect();
    assert_eq!(loopback(&message)?, message);
    assert!(loopback("é").is_err());
    main()
}
