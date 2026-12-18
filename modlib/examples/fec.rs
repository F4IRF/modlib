//! Spread a burst of 32 corrupt bytes over four Reed–Solomon words.
//! Run with `cargo run -p modlib --example fec`.

use modlib::{
    Block,
    fec::{BlockCode, Interleaver, ReedSolomon},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rs = ReedSolomon::dvb();
    let payload: Vec<_> = (0..4 * rs.k()).map(|i| (i * 13 + 5) as u8).collect();
    let mut words = Vec::new();
    for piece in payload.chunks_exact(rs.k()) {
        words.extend(rs.encode(piece)?);
    }

    // Write codewords by rows and transmit one column at a time.
    let mut tx = Interleaver::block(4, rs.n())?;
    let mut wire = Vec::new();
    tx.process(&words, &mut wire);
    tx.finish()?;
    for byte in &mut wire[111..143] {
        *byte ^= 0x7d;
    }

    let mut rx = tx.inverse();
    let mut received = Vec::new();
    for chunk in wire.chunks(31) {
        rx.process(chunk, &mut received);
    }
    rx.finish()?;

    let mut recovered = Vec::new();
    let mut counts = Vec::new();
    for word in received.chunks_exact(rs.n()) {
        let corrected = rs.decode(word)?;
        counts.push(corrected.errors_fixed);
        recovered.extend(corrected.data);
    }
    assert_eq!(counts, [8, 8, 8, 8]);
    assert_eq!(recovered, payload);
    println!(
        "Recovered {} bytes. Repairs per word {counts:?}",
        recovered.len()
    );
    Ok(())
}

#[test]
fn burst_at_the_correction_limit() -> Result<(), Box<dyn std::error::Error>> {
    main()
}
