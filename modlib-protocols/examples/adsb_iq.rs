//! Scan an interleaved unsigned IQ recording at 2 MS/s. Print verified
//! DF17 messages with their sample indices, without one-bit repair.
use modlib::{Block, io::IqFormat};
use modlib_protocols::{Message, adsb::AdsbReceiver};
use std::io::{self, BufRead, BufReader, Write};

fn scan(mut stream: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut decoder = IqFormat::Cu8.decoder();
    let mut receiver = AdsbReceiver::new(false);
    let mut iq = Vec::new();
    let mut hits = Vec::new();
    loop {
        let bytes = stream.fill_buf()?;
        if bytes.is_empty() {
            return decoder.finish();
        }
        let count = bytes.len();
        iq.clear();
        decoder.process(bytes, &mut iq);
        stream.consume(count);
        receiver.process(&iq, &mut hits);
        for hit in hits.drain(..) {
            writeln!(output, "{}\t{}", hit.start, hit.message.summary())?;
        }
    }
}

fn main() -> io::Result<()> {
    let path = std::env::args_os().nth(1).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "usage: adsb_iq recording.cu8")
    })?;
    scan(
        BufReader::new(std::fs::File::open(path)?),
        io::stdout().lock(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use modlib::Complex32;
    use modlib_protocols::adsb::AdsbMessage;
    #[test]
    fn short_reads_keep_absolute_offsets() -> Result<(), Box<dyn std::error::Error>> {
        let message = AdsbMessage::parse(&[
            0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x98,
        ])?;
        let mut iq = vec![Complex32::default(); 5];
        message.synthesize(&mut iq)?;
        message.synthesize(&mut iq)?;
        let mut bytes = Vec::new();
        IqFormat::Cu8.encode(&iq, &mut bytes);
        let mut text = Vec::new();
        scan(BufReader::with_capacity(17, bytes.as_slice()), &mut text)?;
        assert_eq!(text, b"5\t4840D6  KLM1023\n245\t4840D6  KLM1023\n");
        bytes.push(128);
        let error = scan(bytes.as_slice(), io::sink()).expect_err("truncated pair");
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        Ok(())
    }
}

#[test]
fn independent_cu8_fixture() -> io::Result<()> {
    let bytes = include_bytes!("../tests/fixtures/df17.cu8");
    let expected = include_bytes!("../tests/fixtures/df17.txt");
    for capacity in [1, 33, 480, 8192] {
        let mut output = Vec::new();
        scan(
            BufReader::with_capacity(capacity, bytes.as_slice()),
            &mut output,
        )?;
        assert_eq!(output, expected);
    }
    Ok(())
}
