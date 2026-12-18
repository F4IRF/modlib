//! Send a short QPSK burst through a noiseless baseband loop.
//! Run with `cargo run -p modlib --example qpsk`.

use modlib::{
    Block, ConfigError, Hz, SampleRate, Symbol,
    digital::{Linear, LinearDemod},
};

fn loopback(labels: &[Symbol]) -> Result<Vec<Symbol>, ConfigError> {
    let link = LinearDemod::builder()
        .preset(Linear::Qpsk)
        .sample_rate(SampleRate::new(72_000)?)
        .symbol_rate(Hz(18_000.0))
        .rolloff(0.35);
    let mut tx = link.modulator()?;
    let mut rx = link.build()?;
    let mut iq = Vec::new();
    tx.process(labels, &mut iq);
    // Append the filter tail once, after the last input symbol.
    tx.drain(&mut iq);

    let mut llr = Vec::new();
    for piece in iq.chunks(37) {
        rx.process(piece, &mut llr);
    }
    // A negative log-likelihood ratio favors one. QPSK uses two bits.
    Ok(llr
        .chunks_exact(2)
        .map(|pair| 2 * Symbol::from(pair[0] < 0.0) + Symbol::from(pair[1] < 0.0))
        .collect())
}

fn main() -> Result<(), ConfigError> {
    let labels = [0, 1, 3, 2, 0, 3, 1, 2];
    let decoded = loopback(&labels)?;
    assert_eq!(decoded, labels);
    println!("Decoded QPSK symbols {decoded:?}");
    Ok(())
}

#[test]
fn short_burst_includes_last_symbol() -> Result<(), ConfigError> {
    main()
}
