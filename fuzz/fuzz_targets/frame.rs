#![no_main]
//! Frame boundaries, truncated headers and damaged checksums.
use libfuzzer_sys::fuzz_target;
use modlib::{
    Block,
    bits::{BitOrder, BitReader, BitWriter, Unpack},
    frame::{self, crc::catalog::CRC16_X25, *},
};

fn partition<B: Block>(mut rx: B, bits: &[B::In], size: usize)
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut expected = vec![];
    rx.process(bits, &mut expected);
    rx.reset();
    let mut out = vec![];
    for part in bits.chunks(size) {
        rx.process(part, &mut out);
    }
    assert_eq!(out, expected);
}

fuzz_target!(|input: &[u8]| {
    let Some((&config, raw)) = input.split_first() else {
        return;
    };
    let size = usize::from(config / 10) + 1;
    let mut bits = vec![];
    Unpack::new(BitOrder::MsbFirst).process(raw, &mut bits);
    bits.truncate(bits.len().saturating_sub(size % 8));
    let word = SyncWord::new(0x7e, 8).expect("marker");
    match config % 10 {
        0 => partition(Hdlc::new(0, 256).expect("bounds"), &bits, size),
        1 => partition(
            FixedFramer::new(word, size)
                .expect("size")
                .sync(1, true)
                .expect("radius")
                .overlapping()
                .expect("bounded")
                .with_crc(CRC16_X25),
            &bits,
            size,
        ),
        2 => {
            let field = LengthField::new(1, 0, 8, BitOrder::MsbFirst).expect("length");
            partition(
                LengthFramer::new(word, field, 64)
                    .expect("bounds")
                    .with_crc(CRC16_X25),
                &bits,
                size,
            );
        }
        3 => partition(BlockSync::rds().tolerate_misses(1), &bits, size),
        4 => partition(BlockSync::mpeg_ts(), &bits, size),
        5 => {
            let _ = TmHeader::parse(raw);
            partition(
                Ccsds::new(16, Randomization::Long, true)
                    .expect("TM")
                    .sync(3, true)
                    .expect("radius"),
                &bits,
                size,
            );
        }
        6 => {
            let floats: Vec<_> = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&b| f32::from_le_bytes(b))
                .collect();
            partition(
                SoftSyncDetector::new(&[word], 0.5, true).expect("threshold"),
                &floats,
                size,
            );
        }
        7 => partition(BitStuffer::hdlc().inverse(), raw, size),
        8 => {
            let mut reader = BitReader::new(raw, BitOrder::MsbFirst);
            let mut buf = raw.to_vec();
            let mut writer = BitWriter::new(&mut buf, BitOrder::MsbFirst);
            for &width in raw {
                if let Ok(value) = reader.read(width) {
                    writer.write(width, value).expect("same bounds");
                }
            }
            assert_eq!(buf, raw);
        }
        _ => {
            let h = Hdlc::new(0, 65535).expect("bounds");
            if h.encode(raw, &mut bits).is_ok() {
                partition(h, &bits, size);
            }
            let _ = frame::Algorithm::new(config, 0x1021, 0, false, false, 0);
        }
    }
});
