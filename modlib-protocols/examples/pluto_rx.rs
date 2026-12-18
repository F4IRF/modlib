//! Receive-only CS16 LE IQ from stdin. Set the hardware RX LO to the
//! frequency printed by --plan before starting the capture.
use modlib::{
    Block, Complex32, SampleRate,
    dsp::OffsetChannel,
    frame::PacketReceiver,
    io::{Endian, IqFormat},
};
use modlib_protocols::{
    Message,
    adsb::AdsbReceiver,
    ais::AisMessage,
    aprs::AprsMessage,
    ax25::Ax25Frame,
    rds::{RdsEvent, RdsReceiver, StationText, decode_text},
};
use std::io::{self, Read, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read_iq(
    mut channel: OffsetChannel,
    mut consume: impl FnMut(&[Complex32], bool) -> Result<()>,
) -> Result<()> {
    let mut reader = io::stdin().lock();
    let mut decoder = IqFormat::Cs16(Endian::Little).decoder();
    let mut buf = [0; 32768];
    let (mut iq, mut baseband) = (vec![], vec![]);
    loop {
        let n = reader.read(&mut buf)?;
        iq.clear();
        baseband.clear();
        if n == 0 {
            decoder.finish()?;
            channel.finish(&mut baseband);
            return consume(&baseband, true);
        }
        decoder.process(&buf[..n], &mut iq);
        channel.process(&iq, &mut baseband);
        consume(&baseband, false)?;
    }
}

fn display(w: &mut impl Write, start: u64, bytes: &[u8], text: &str) -> io::Result<()> {
    write!(w, "{start}\t")?;
    for b in bytes {
        write!(w, "{b:02X}")?;
    }
    writeln!(w, "\t{text}")
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    let plan = args.next_if(|s| s == "--plan").is_some();
    let rest = args.collect::<Vec<_>>();
    let [mode, rate, target, extra @ ..] = rest.as_slice() else {
        return Err("pluto_rx [--plan] MODE IQ_RATE_HZ SIGNAL_HZ [SIGNED_OFFSET_HZ]".into());
    };
    let input = SampleRate::new(rate.parse()?)?;
    let output = SampleRate::new(match mode.as_str() {
        "aprs" | "ax25" => 48000,
        "ais" => 76800,
        "rds" => 228000,
        "adsb" => 2000000,
        _ => return Err("select aprs, ax25, ais, rds or adsb".into()),
    })?;
    let channel = match extra {
        [] => OffsetChannel::pluto(input, output)?,
        [hz] => OffsetChannel::new(input, output, hz.parse()?)?,
        _ => return Err("too many arguments".into()),
    };
    let lo = channel.lo_hz(target.parse()?)?;
    if plan {
        println!("{lo}");
        return Ok(());
    }
    eprintln!(
        "rx_lo_hz={lo} offset_hz={} output_hz={}",
        channel.offset_hz(),
        output.hz()
    );
    let mut w = io::stdout().lock();
    match mode.as_str() {
        "adsb" => {
            let mut rx = AdsbReceiver::new(false);
            let mut hits = vec![];
            read_iq(channel, |iq, _| {
                hits.clear();
                rx.process(iq, &mut hits);
                for hit in &hits {
                    display(
                        &mut w,
                        hit.start,
                        &hit.message.encode()?,
                        &hit.message.summary(),
                    )?;
                }
                Ok(())
            })
        }
        "rds" => {
            let mut rx = RdsReceiver::new()?;
            let mut events = vec![];
            let mut station = StationText::default();
            read_iq(channel, |iq, end| {
                events.clear();
                rx.process(iq, &mut events);
                if end {
                    rx.finish(&mut events);
                }
                for event in &events {
                    if let RdsEvent::Group(start, group) = *event {
                        station.push(group);
                        let bytes: Vec<_> = group
                            .words()
                            .into_iter()
                            .flat_map(u16::to_be_bytes)
                            .collect();
                        let name = decode_text(station.name().map_or(&[][..], |a| a.as_slice()))
                            .unwrap_or_default();
                        let text = decode_text(station.radio_text().unwrap_or_default())
                            .unwrap_or_default();
                        display(
                            &mut w,
                            start,
                            &bytes,
                            &format!("{} {name:?} {text:?}", group.summary()),
                        )?;
                    }
                }
                Ok(())
            })
        }
        _ => {
            let mut rx = if mode == "ais" {
                PacketReceiver::ais()?
            } else {
                PacketReceiver::bell202()?
            };
            let mut frames = vec![];
            read_iq(channel, |iq, end| {
                frames.clear();
                rx.process(iq, &mut frames);
                if end {
                    rx.finish(&mut frames);
                }
                for f in &frames {
                    let text = match mode.as_str() {
                        "ais" => AisMessage::decode(f).map(|m| m.summary()),
                        "ax25" => Ax25Frame::decode(f).map(|m| m.summary()),
                        _ => AprsMessage::decode(f).map(|m| m.summary()),
                    };
                    if let Ok(summary) = text {
                        display(&mut w, f.meta.start, &f.bytes, &summary)?;
                    }
                }
                Ok(())
            })
        }
    }
}
