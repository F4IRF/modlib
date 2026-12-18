//! In-memory public broadcast waveforms. No external radio input is needed.
use modlib::{Block, Complex32, SampleRate, digital::Cpfsk, frame::Hdlc, line::Nrzi};
use modlib_protocols::{Message, ais::AisMessage};

fn run<B: Block>(mut block: B, samples: &[B::In]) -> Vec<B::Out> {
    let mut out = vec![];
    for part in samples.chunks(31) {
        block.process(part, &mut out);
    }
    out
}

fn noise(iq: &mut [Complex32]) {
    let mut seed = 0x6a15u32;
    for z in iq {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *z += Complex32::new(seed as i16 as f32, (seed >> 16) as i16 as f32) * (0.01 / 32768.0);
    }
}

#[test]
fn ais_gmsk_position_to_nmea() -> Result<(), Box<dyn std::error::Error>> {
    let line = "!AIVDM,1,1,,B,177KQJ5000G?tO`K>RA1wUbN0TKH,0*5C";
    let p = AisMessage::from_nmea(&[line])?;
    let (mut tx, rx) = Cpfsk::msk()
        .gaussian(0.4)
        .link(SampleRate::new(76800)?, 8)?;
    let hdlc = Hdlc::new(21, 53)?;
    let nrzi = Nrzi::space(0);
    let mut wire = [0, 1].repeat(12);
    hdlc.encode(&p.encode()?, &mut wire)?;
    let symbols = run(nrzi.encoder(), &wire)
        .into_iter()
        .map(u16::from)
        .collect::<Vec<_>>();
    let mut iq = vec![];
    tx.process(&symbols, &mut iq);
    tx.drain(&mut iq);
    noise(&mut iq);
    let mut packet = modlib::frame::PacketReceiver::ais()?;
    // A small residual from the LO blocker rotates during quiet periods.
    // It must not steer the frequency estimate for the following preamble.
    for hz in [-19200., 19200.] {
        let mut spur = modlib::dsp::Nco::new(SampleRate::new(76800)?, hz)?;
        let mut frames = vec![];
        for gap in [511, 1024, 517] {
            let guard: Vec<_> = (0..gap).map(|_| spur.next_sample() * 0.0001).collect();
            packet.process(&guard, &mut frames);
            for chunk in iq.chunks(37) {
                packet.process(chunk, &mut frames);
            }
        }
        packet.finish(&mut frames);
        assert_eq!(
            frames.len(),
            3,
            "{hz} Hz, starts {:?}",
            frames.iter().map(|f| f.meta.start).collect::<Vec<_>>()
        );
        for f in &frames {
            assert_eq!(AisMessage::decode(f)?, p);
        }
    }
    for hz in [-2000., 2000.] {
        let mut carrier = modlib::dsp::Nco::new(SampleRate::new(76800)?, hz)?;
        for skip in 0..8 {
            let mut frames = vec![];
            let shifted: Vec<_> = iq[skip..]
                .iter()
                .map(|z| *z * carrier.next_sample())
                .collect();
            for chunk in shifted.chunks(19) {
                packet.process(chunk, &mut frames);
            }
            packet.finish(&mut frames);
            packet.finish(&mut frames);
            assert_eq!(frames.len(), 1, "{hz} Hz, {skip} samples");
            assert_eq!(AisMessage::decode(&frames[0])?, p);
        }
    }
    let levels: Vec<_> = run(rx, &iq).into_iter().map(|s| s as u8).collect();
    let frames = run(hdlc, &run(nrzi, &levels));
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].meta.start, 24);
    let got = AisMessage::decode(&frames[0])?;
    assert_eq!(got, p);
    assert_eq!(got.to_nmea('B', 0)?[0].trim_end(), line);
    Ok(())
}

#[test]
fn rds_biphase_subcarrier_in_wideband_fm() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::{
        analog::Analog,
        digital::{Linear, LinearDemod},
        dsp::Nco,
        frame::BlockSync,
        line::Manchester,
    };
    use modlib_protocols::rds::{Group, GroupDecoder, StationText};
    let mut groups = Group::station_name(0x1234, *b"TEST FM ", true).to_vec();
    groups.extend(Group::radio_text(0x1234, b"Radio test", false, true)?);
    let mut bits = vec![];
    for group in &groups {
        group.encode(&mut bits)?;
    }
    let rate = SampleRate::new(228000)?;
    let diff = Nrzi::mark(0);
    let biphase = Manchester::Ieee8023;
    let chips = run(biphase.encoder(), &run(diff.encoder(), &bits));
    let labels: Vec<_> = chips.into_iter().map(u16::from).collect();
    // Two half-cells at 2375 chips/s, 96 samples per chip. Common
    // transmitter and receiver clock and phase for this baseband test.
    let link = LinearDemod::builder()
        .preset(Linear::Bpsk)
        .sample_rate(rate);
    let symbols = run(link.modulator()?, &labels);
    let mut tone = Nco::new(rate, 57000.0)?;
    let mut pilot = Nco::new(rate, 19000.0)?;
    let mut mpx = Vec::with_capacity(symbols.len() * 96);
    for s in symbols {
        for _ in 0..96 {
            mpx.push(0.06 * (s * tone.next_sample()).re + 0.08 * pilot.next_sample().re);
        }
    }
    let (fm, demod) = Analog::Fm {
        deviation: 75000.0,
        emphasis: None,
    }
    .link(rate)?;
    let mut iq = run(fm, &mpx);
    noise(&mut iq);
    check_pilot_tracking(&iq, &groups)?;
    tone.reset();
    let multiplex = run(demod, &iq);
    let received: Vec<_> = multiplex
        .chunks_exact(96)
        .map(|p| {
            p.iter()
                .map(|&x| tone.next_sample().conj() * x)
                .sum::<Complex32>()
                * (2.0 / (0.06 * 96.0))
        })
        .collect();
    let llr = run(link.build()?, &received);
    let levels: Vec<_> = run(biphase.soft(), &llr)
        .into_iter()
        .map(|x| u8::from(x < 0.0))
        .collect();
    let blocks = run(BlockSync::rds(), &run(diff, &levels));
    let mut reader = GroupDecoder::default();
    let mut station = StationText::default();
    let mut decoded = vec![];
    for f in &blocks {
        if let Some(g) = reader.push(f)? {
            decoded.push(g);
            station.push(g);
        }
    }
    assert_eq!(decoded, groups);
    assert_eq!(station.name(), Some(b"TEST FM "));
    assert_eq!(station.radio_text(), Some(b"Radio test".as_slice()));
    Ok(())
}

fn check_pilot_tracking(
    iq: &[Complex32],
    groups: &[modlib_protocols::rds::Group],
) -> Result<(), Box<dyn std::error::Error>> {
    use modlib_protocols::rds::{RdsEvent, RdsReceiver};
    let mut rx = RdsReceiver::new()?;
    for ppm in [-100., 0., 100.] {
        let mut shifted = vec![];
        for n in 0..iq.len() {
            let t = n as f64 * (1. + ppm * 1e-6);
            let j = t as usize;
            if j + 1 >= iq.len() {
                break;
            }
            shifted.push(iq[j] + (iq[j + 1] - iq[j]) * t.fract() as f32);
        }
        let mut events = vec![];
        for chunk in shifted.chunks(37) {
            rx.process(chunk, &mut events);
        }
        assert!((rx.clock_ppm() - ppm).abs() < 5., "{}", rx.clock_ppm());
        rx.finish(&mut events);
        rx.finish(&mut events);
        let expected: Vec<_> = groups
            .iter()
            .enumerate()
            .map(|(i, &g)| RdsEvent::Group(104 * i as u64, g))
            .collect();
        assert_eq!(events, expected);
        rx.reset();
        assert_eq!(rx.clock_ppm(), 0.);
    }
    Ok(())
}

#[test]
fn bell_202_with_arbitrary_start_and_no_tail_padding() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::{analog::Analog, digital::Afsk, frame::PacketReceiver};
    use modlib_protocols::ax25::{Address, Ax25Frame};
    let packet = Ax25Frame::ui(
        Address::new("APRS", 0, true)?,
        Address::new("N0CALL", 0, false)?,
        b">TEST",
    )?;
    let mut wire = [0, 1, 1, 1, 1, 1, 1, 0].repeat(12);
    Hdlc::new(16, 328)?.encode(&packet.encode()?, &mut wire)?;
    let symbols: Vec<_> = run(Nrzi::space(0).encoder(), &wire)
        .into_iter()
        .map(u16::from)
        .collect();
    let rate = SampleRate::new(48_000)?;
    let audio = run(Afsk::BELL_202.link(rate, 40)?.0, &symbols);
    let mut iq = run(Analog::nbfm().link(rate)?.0, &audio);
    noise(&mut iq);
    let mut rx = PacketReceiver::bell202()?;
    for skip in [0, 7, 13, 20, 33, 39] {
        let mut frames = vec![];
        for part in iq[skip..].chunks(23) {
            rx.process(part, &mut frames);
        }
        rx.finish(&mut frames);
        rx.finish(&mut frames);
        assert_eq!(frames.len(), 1, "skip {skip}");
        assert_eq!(Ax25Frame::decode(&frames[0])?, packet);
    }
    Ok(())
}
