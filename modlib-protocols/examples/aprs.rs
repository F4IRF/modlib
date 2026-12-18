//! An APRS broadcast over a synthetic 1200-baud narrowband FM link.
use modlib::{
    Block, SampleRate,
    analog::Analog,
    bits::BitOrder,
    digital::Afsk,
    frame::{Hdlc, PacketReceiver},
    line::{Nrzi, SymbolToBits},
};
use modlib_protocols::{
    Message,
    aprs::{AprsMessage, Position, Report},
    ax25::Address,
};

fn run<B: Block>(mut b: B, input: &[B::In]) -> Vec<B::Out> {
    let mut out = vec![];
    for part in input.chunks(29) {
        b.process(part, &mut out);
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let msg = AprsMessage {
        source: Address::new("N0CALL", 7, false)?,
        destination: Address::new("APRS", 0, true)?,
        path: vec![Address::new("WIDE1", 1, false)?],
        report: Report::Position(Position::parse("!4903.50N/07201.75W>synthetic")?),
    };
    let fs = SampleRate::new(48000)?;
    let (a, _) = Afsk::BELL_202.link(fs, 40)?;
    let (fm, _) = Analog::nbfm().link(fs)?;
    let h = Hdlc::new(16, 328)?;
    let line = Nrzi::space(0);
    let tones = SymbolToBits::new(2, BitOrder::LsbFirst)?;
    let mut wire = vec![];
    h.encode(&msg.packet()?.encode()?, &mut wire)?;
    let symbols = run(tones.joiner(), &run(line.encoder(), &wire));
    let mut iq = run(fm, &run(a, &symbols));
    // Reproducible low-level complex noise.
    let mut seed = 0x6a25u32;
    for z in &mut iq {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        z.re += 0.01 * (seed as i16 as f32 / 32768.0);
        z.im += 0.01 * ((seed >> 16) as i16 as f32 / 32768.0);
    }
    let mut rx = PacketReceiver::bell202()?;
    let mut frames = vec![];
    for chunk in iq.chunks(29) {
        rx.process(chunk, &mut frames);
    }
    rx.finish(&mut frames);
    assert_eq!(frames.len(), 1);
    let received = AprsMessage::decode(&frames[0])?;
    assert_eq!(received, msg);
    println!("{}", received.summary());
    Ok(())
}

#[test]
fn position_over_noisy_fm() -> Result<(), Box<dyn std::error::Error>> {
    main()
}
