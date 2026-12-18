//! Frame boundaries, synchronization and integrity on synthetic streams.
use modlib::{
    ConfigError,
    bits::{BitOrder, BitReader},
};

#[test]
fn unaligned_wide_fields() -> Result<(), ConfigError> {
    let bytes = [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x12];
    for (order, expected) in [
        (BitOrder::MsbFirst, 0x23456789abcdef01),
        (BitOrder::LsbFirst, 0x2f0debc9a7856341),
    ] {
        let mut r = BitReader::new(&bytes, order);
        r.seek(4)?;
        assert_eq!(r.read(64)?, expected);
    }
    Ok(())
}

use modlib::bits::BitWriter;
use proptest::{prelude::*, test_runner::RngSeed};
proptest! {
    #![proptest_config(ProptestConfig { cases: 256, rng_seed: RngSeed::Fixed(0xB175), ..ProptestConfig::default() })]
    #[test]
    fn fields_round_trip(mut bytes in any::<[u8;12]>(), pos in 0usize..=32, width in 1u8..=64, raw in any::<u64>()) {
        for order in [BitOrder::MsbFirst, BitOrder::LsbFirst] {
            let initial = bytes;
            let value = raw & (u64::MAX >> (64-width));
            let mut w = BitWriter::new(&mut bytes, order);
            w.seek(pos)?;
            w.write(width,value)?;
            prop_assert_eq!(w.position(), pos+usize::from(width));
            let mut r = BitReader::new(&bytes, order);
            let mut before = BitReader::new(&initial,order);
            if pos>0 { prop_assert_eq!(r.read(pos as u8)?,before.read(pos as u8)?); }
            prop_assert_eq!(r.read(width)?,value);
            before.seek(r.position())?;
            while r.position()<96 { prop_assert_eq!(r.read(1)?,before.read(1)?); }
        }
    }
}

use modlib::frame::{Algorithm, Crc};

#[test]
fn non_octet_crc_agrees_with_plain_syndrome() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::fec::{self, BlockCode};
    let msg = [1, 0, 1, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1];
    let word = fec::Crc::new(18, 0x25)?.encode(&msg)?;
    let mut crc = Crc::new(Algorithm::new(5, 5, 0, false, false, 0)?);
    for chunk in msg.chunks(3) {
        crc.update_bits(chunk);
    }
    assert_eq!(
        crc.value(),
        word[13..].iter().fold(0, |acc, &b| acc * 2 + u64::from(b))
    );
    crc.update_bits(&word[13..]);
    assert_eq!(crc.value(), 0);
    Ok(())
}

#[test]
fn table_chunks_match_ieee_check() -> Result<(), ConfigError> {
    let mut crc = Crc::new(Algorithm::new(
        32, 0x04c11db7, 0xffffffff, true, true, 0xffffffff,
    )?);
    for chunk in b"123456789".chunks(2) {
        crc.update(chunk);
    }
    assert_eq!(crc.value(), 0xcbf43926);
    assert_eq!(crc.checksum(b"123456789"), 0xcbf43926);
    Ok(())
}

use modlib::{
    Block,
    frame::{SyncDetector, SyncWord},
};

#[track_caller]
fn stream<B: Block>(mut block: B, input: &[B::In]) -> Vec<B::Out>
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut expected = vec![];
    block.process(input, &mut expected);
    block.reset();
    block.process(&input[..input.len().min(9)], &mut vec![]);
    block.reset();
    let mut rest = input;
    let mut out = vec![];
    for size in [1, 7, 3, 13, 2, 41, 12].into_iter().cycle() {
        if rest.is_empty() {
            break;
        }
        let (part, tail) = rest.split_at(size.min(rest.len()));
        block.process(&[], &mut out);
        block.process(part, &mut out);
        rest = tail;
    }
    assert_eq!(out, expected);
    out
}

#[test]
fn parallel_markers_preserve_ties_and_overlaps() -> Result<(), ConfigError> {
    let words = [SyncWord::new(0b10101, 5)?, SyncWord::new(0b101, 3)?];
    let hits = stream(SyncDetector::new(&words, 0, true)?, &[1, 0, 1, 0, 1, 0, 1]);
    let found: Vec<_> = hits
        .iter()
        .map(|h| (h.start, h.index, h.inverted))
        .collect();
    assert_eq!(
        found,
        [
            (0, 1, false),
            (1, 1, true),
            (0, 0, false),
            (2, 1, false),
            (1, 0, true),
            (3, 1, true),
            (2, 0, false),
            (4, 1, false)
        ]
    );
    for errors in 0..=4 {
        let marker = SyncWord::new(0x91fe2c83, 32)?;
        let mut bits = vec![];
        marker.write(&mut bits);
        for b in &mut bits[..errors] {
            *b ^= 1;
        }
        let found = stream(SyncDetector::new(&[marker], 3, false)?, &bits);
        assert_eq!(found.len(), usize::from(errors <= 3));
    }
    Ok(())
}

use modlib::frame::SoftSyncDetector;
#[test]
fn reliability_dominates_a_weak_bit_across_wraps() -> Result<(), ConfigError> {
    let w = SyncWord::new(0x1acffc1d1acffc1d, 64)?;
    let mut bits = vec![];
    w.write(&mut bits);
    let mut wire = vec![0.0; 79];
    wire.extend(bits.iter().map(|&bit| if bit == 0 { -3.0 } else { 3.0 }));
    wire[92] *= -0.01;
    let hits = stream(SoftSyncDetector::new(&[w], 0.99, true)?, &wire);
    let h = hits.last().expect("soft hit");
    assert_eq!((h.start, h.errors, h.inverted), (79, 1, true));
    Ok(())
}

use modlib::frame::{FixedFramer, Reception, SyncState};

#[test]
fn fixed_consecutive_inverted_non_octet_frames() -> Result<(), ConfigError> {
    let f = FixedFramer::new(SyncWord::new(0, 5)?, 11)?.sync(0, true)?;
    let mut wire = vec![];
    f.encode(&[0, 0x9f], &mut wire)?;
    wire.iter_mut().for_each(|b| *b ^= 1);
    f.encode(&[0xa6, 0xff], &mut wire)?;
    let frames = stream(f, &wire);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].bytes, [0, 0x80]);
    assert!(frames[0].meta.inverted);
    assert_eq!(frames[1].meta.start, 16);
    assert_eq!(frames[1].bytes, [0xa6, 0xe0]);
    assert_eq!(frames[1].check(), None);
    Ok(())
}

#[test]
fn all_overlaps_preserve_snapshot() -> Result<(), ConfigError> {
    let mut f = FixedFramer::new(SyncWord::new(7, 3)?, 4)?.overlapping()?;
    let frames = stream(f.clone(), &[1; 12]);
    assert_eq!(frames.len(), 6);
    let mut out = vec![];
    f.set_reception(Reception {
        snr_db: Some(5.0),
        ..Default::default()
    });
    f.process(&[1; 3], &mut out);
    f.set_reception(Reception::default());
    f.process(&[1; 5], &mut out);
    assert_eq!(out[0].meta.reception.snr_db, Some(5.0));
    assert_eq!(out[1].meta.reception.snr_db, None);
    Ok(())
}

#[test]
fn missed_markers_and_recovery() -> Result<(), ConfigError> {
    let mut f = FixedFramer::new(SyncWord::new(0xa6, 8)?, 8)?.tolerate_misses(1);
    let mut bits = vec![];
    f.encode(&[0], &mut bits)?;
    for (wire, state) in [
        (&bits[..], SyncState::Locked),
        (&[0; 16], SyncState::Locked),
        (&[0; 16], SyncState::Lost),
        (&bits, SyncState::Locked),
    ] {
        f.process(wire, &mut vec![]);
        assert_eq!(f.tracking().state(), state);
    }
    Ok(())
}

use modlib::frame::crc::catalog::*;
#[test]
fn damaged_payload_retained_and_crc_tail_excluded() -> Result<(), ConfigError> {
    for model in [
        CRC16_X25,
        CRC32_MPEG2,
        CRC64_XZ,
        Algorithm::new(1, 1, 0, false, false, 0)?,
    ] {
        let f = FixedFramer::new(SyncWord::new(0xab, 8)?, 13)?.with_crc(model);
        let mut bits = vec![];
        f.encode(&[0x25, 0xbb], &mut bits)?;
        assert_eq!(bits.len(), 21 + usize::from(model.width()));
        bits[10] ^= 1;
        f.encode(&[0x25, 0xb8], &mut bits)?;
        let frames = stream(f, &bits);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].check(), Some(false));
        assert_eq!(frames[0].bytes, [0x05, 0xb8]);
        assert!(frames[1].crc_ok);
        assert_eq!(frames[1].bytes, [0x25, 0xb8]);
    }
    Ok(())
}

use modlib::frame::{LengthField, LengthFramer};
#[test]
fn variable_frames_zero_length_to_limit() -> Result<(), ConfigError> {
    for order in [BitOrder::MsbFirst, BitOrder::LsbFirst] {
        let field = LengthField::new(2, 5, 9, order)?.bias(-2);
        let f = LengthFramer::new(SyncWord::new(0xc3b9, 16)?, field, 300)?
            .sync(1, true)?
            .with_crc(CRC16_CCITT_FALSE);
        let mut wire = vec![];
        let mut expected = vec![];
        for n in [0, 1, 13, 300, 0] {
            let mut packet = vec![0x55; n + 2];
            field.write(&mut packet[..2], n)?;
            let pos = wire.len();
            f.encode(&packet, &mut wire)?;
            wire[pos + 3] ^= 1;
            if n == 13 {
                *wire.last_mut().expect("trailer") ^= 1;
            }
            expected.push(packet);
        }
        wire.iter_mut().for_each(|x| *x ^= 1);
        let frames = stream(f, &wire);
        assert_eq!(frames.len(), expected.len());
        for (frame, packet) in frames.iter().zip(expected) {
            assert_eq!(frame.bytes, packet);
            assert_eq!(frame.crc_ok, packet.len() != 15);
            assert_eq!((frame.meta.sync_errors, frame.meta.inverted), (1, true));
        }
    }
    Ok(())
}

#[test]
fn stuffing_boundaries() -> Result<(), ConfigError> {
    for n in [1, 5, 6, 255] {
        let tx = modlib::frame::BitStuffer::new(n)?;
        let mut data = vec![1; 1020];
        data.extend([0, 1, 1, 0, 1, 1, 1, 1, 1]);
        let wire = stream(tx, &data);
        let got: Vec<_> = stream(tx.inverse(), &wire)
            .into_iter()
            .collect::<Result<_, _>>()?;
        assert_eq!(got, data);
    }
    Ok(())
}

use modlib::frame::Hdlc;
#[test]
fn hdlc_flags_body_fcs_and_shared_delimiters() -> Result<(), ConfigError> {
    let h = Hdlc::new(0, 512)?.tolerate_misses(1);
    let mut wire = vec![];
    h.encode(&[0x7e, 0xff, 0xf8, 0x1f], &mut wire)?;
    let start = wire.len() - 8;
    h.append(&[0, 0], &mut wire)?;
    wire[start + 10] ^= 1;
    h.encode(&[], &mut wire)?;
    let frames = stream(h, &wire);
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].bytes, [0x7e, 0xff, 0xf8, 0x1f]);
    assert!(frames[0].crc_ok);
    assert_eq!(frames[1].meta.start, start as u64);
    assert_eq!(frames[1].bytes, [4, 0]);
    assert_eq!(frames[1].check(), Some(false));
    assert!(frames[2].crc_ok);
    assert!(frames[2].bytes.is_empty());
    Ok(())
}

#[test]
fn hdlc_x25_check_wire_order() -> Result<(), ConfigError> {
    // "123456789" has FCS 0x906e. No stuffing is needed for this vector.
    use modlib::bits::Unpack;
    let mut octets = vec![0x7e];
    octets.extend(b"123456789");
    octets.extend([0x6e, 0x90, 0x7e]);
    let expected = stream(Unpack::new(BitOrder::LsbFirst), &octets);
    let h = Hdlc::new(9, 9)?;
    let mut wire = vec![];
    h.encode(b"123456789", &mut wire)?;
    assert_eq!(wire, expected);
    Ok(())
}

#[test]
fn whitening_restarts_after_each_marker() -> Result<(), ConfigError> {
    let mut pn = modlib::fec::Lfsr::fibonacci(3, 3, 7)?;
    pn.next_bit();
    let f = FixedFramer::new(SyncWord::new(0xa6, 8)?, 8)?
        .with_whitening(pn)
        .with_crc(CRC16_X25);
    let mut bits = vec![];
    for _ in 0..2 {
        f.encode(&[0], &mut bits)?;
    }
    assert_eq!(bits[..32], bits[32..]);
    assert_eq!(bits[8..11], [1; 3]);
    let frames = stream(f, &bits);
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|f| f.crc_ok && f.bytes == [0]));
    Ok(())
}

use modlib::frame::{Ccsds, Randomization};
#[test]
fn ccsds_asm_randomizer_prefix_and_fecf() -> Result<(), ConfigError> {
    use modlib::bits::Pack;
    for (pn, prefix) in [
        (Randomization::Long, [0x1c, 0x71, 0xb9, 0x1b, 0xa9]),
        (Randomization::Short, [0xff, 0x48, 0x0e, 0xc0, 0x9a]),
    ] {
        let rx = Ccsds::new(223, pn, true)?.sync(1, true)?;
        let mut wire = vec![];
        rx.encode(&[0; 221], &mut wire)?;
        let bytes = stream(Pack::new(BitOrder::MsbFirst), &wire);
        assert_eq!(bytes[..4], [0x1a, 0xcf, 0xfc, 0x1d]);
        assert_eq!(bytes[4..9], prefix);
        wire[7] ^= 1;
        wire.iter_mut().for_each(|b| *b ^= 1);
        rx.encode(&[0; 221], &mut wire)?;
        *wire.last_mut().expect("FECF") ^= 1;
        let frames = stream(rx, &wire);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].bytes, [0; 221]);
        assert!(frames[0].crc_ok && frames[0].meta.inverted);
        assert_eq!(frames[0].meta.sync_errors, 1);
        assert_eq!(frames[1].check(), Some(false));
    }
    Ok(())
}

#[test]
fn marker_before_reed_solomon() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::fec::{BlockCode, ReedSolomon};
    let mut rs = ReedSolomon::ccsds();
    let payload: Vec<_> = (0..223).collect();
    let word = rs.encode(&payload)?;
    let link = Ccsds::codeblock(255, Randomization::Short)?;
    let mut wire = vec![];
    link.encode(&word, &mut wire)?;
    for i in 0..16 {
        wire[32 + i * 43] ^= 1;
    }
    let frames = stream(link, &wire);
    let repaired = rs.decode(&frames[0].bytes)?;
    assert_eq!(repaired.errors_fixed, 16);
    assert_eq!(repaired.data, payload);
    Ok(())
}

use modlib::frame::BlockSync;
#[test]
fn cyclic_lock_and_invalid_syndrome() -> Result<(), ConfigError> {
    let mut rx = BlockSync::new(31, 0x11021, &[0x0, 0x17])?.tolerate_misses(1);
    let mut bits = vec![0, 1, 1];
    for i in [1, 0, 1] {
        rx.encode(0x1234, i, &mut bits)?;
    }
    bits[64] ^= 1;
    let frames = stream(rx.clone(), &bits);
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].meta.start, 3);
    assert_eq!(frames[0].bytes, [0x24, 0x68]);
    assert_eq!(frames[0].meta.block_index, Some(1));
    assert!(!frames[1].crc_ok);
    assert!(frames[2].crc_ok);
    rx.process(&bits, &mut vec![]);
    assert_eq!(rx.tracking().failures(), 1);
    Ok(())
}

#[test]
fn rds_offsets_acquire_validate_and_reacquire() -> Result<(), ConfigError> {
    let mut rx = BlockSync::rds();
    let mut wire = vec![];
    rx.encode(0x1234, 0, &mut wire)?;
    assert_eq!(
        wire.iter().fold(0u32, |a, &b| a * 2 + u32::from(b)),
        0x048d06a
    );
    let mut frames = vec![];
    rx.process(&wire, &mut frames);
    assert!(frames.is_empty());
    assert_eq!(rx.tracking().state(), SyncState::Searching);
    wire.clear();
    for i in [1, 3, 4, 0, 1, 2, 4, 1, 0, 1] {
        rx.encode(0x1234, i, &mut wire)?;
    }
    rx.process(&wire, &mut frames);
    assert_eq!(frames.len(), 11);
    for (i, f) in frames.iter().enumerate() {
        assert_eq!(f.meta.start, i as u64 * 26);
        assert_eq!(f.bytes, [0x12, 0x34]);
        assert_eq!(f.crc_ok, i != 8);
    }
    assert_eq!(rx.tracking().failures(), 1);
    let found = stream(BlockSync::rds(), &wire);
    assert_eq!(found.len(), 10);
    assert_eq!(found[1].meta.block_index, Some(3));
    Ok(())
}

#[test]
fn transport_packets_unaligned_then_marker_loss() -> Result<(), ConfigError> {
    let mut rx = BlockSync::mpeg_ts();
    let mut bits = vec![0, 1, 1];
    let mut body = [0; 187];
    for i in 0..12 {
        let start = bits.len();
        body[usize::from(i)] = 0x47;
        body[186] = i;
        rx.encode(&body, &mut bits)?;
        if i == 5 || i == 6 {
            bits[start] ^= 1;
        }
    }
    let frames = stream(rx.clone(), &bits);
    assert_eq!(frames.len(), 12);
    for (i, f) in frames.iter().enumerate() {
        assert_eq!(f.bytes[187], i as u8);
        assert_eq!(f.meta.start, (3 + i * 188 * 8) as u64);
        assert_eq!(f.meta.sync_errors, u8::from(i == 5 || i == 6));
        assert_eq!(f.check(), None);
    }
    rx.process(&bits[..3 + 7 * 188 * 8], &mut vec![]);
    assert_eq!(rx.tracking().state(), SyncState::Lost);
    rx.process(&bits[3 + 7 * 188 * 8..], &mut vec![]);
    assert_eq!(rx.tracking().state(), SyncState::Locked);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: RngSeed::Fixed(0x5c5d5), ..ProptestConfig::default() })]
    #[test]
    fn random_shared_flags_and_partitions(
        payloads in prop::collection::vec(prop::collection::vec(any::<u8>(),0..=96),1..7),
        partition in 1usize..64
    ){
        let mut h=Hdlc::new(0,96)?;
        let mut bits=vec![];
        h.encode(&payloads[0],&mut bits)?;
        for p in &payloads[1..]{h.append(p,&mut bits)?;}
        let mut out=vec![];
        for part in bits.chunks(partition){h.process(part,&mut out);}
        h.finish()?;
        prop_assert_eq!(out.len(),payloads.len());
        for (frame,expected) in out.iter().zip(payloads){
            prop_assert!(frame.crc_ok);
            prop_assert_eq!(&frame.bytes,&expected);
        }
        prop_assert_eq!(h.tracking().failures(),0);
    }

    #[test]
    fn fixed_bit_lengths_and_crc_damage(
        bytes in prop::collection::vec(any::<u8>(),1..64),
        pad in 0usize..8,
        error in 0usize..512
    ){
        let length=bytes.len()*8-pad;
        let f=FixedFramer::new(SyncWord::new(0x1acffc1d,32)?,length)?.overlapping()?.with_crc(CRC32C);
        let mut wire=vec![];
        f.encode(&bytes,&mut wire)?;
        wire[32+error%length]^=1;
        let out=stream(f,&wire);
        prop_assert_eq!(out[0].bit_len,length);
        prop_assert_eq!(out[0].check(),Some(false));
        prop_assert_eq!(out[0].bytes[bytes.len()-1] & ((1u8<<pad)-1),0);
    }
}

#[test]
fn measurements_and_counters_survive_only_until_reset() -> Result<(), ConfigError> {
    let radio = Reception {
        level_db: Some(-12.0),
        frequency_hz: Some(1000.0),
        snr_db: Some(9.0),
        errors_fixed: Some(2),
    };
    let mut h = Hdlc::new(1, 32)?;
    h.set_reception(radio);
    let mut wire = vec![];
    h.encode(&[0x1f], &mut wire)?;
    h.process_with(&wire, |view| assert_eq!(view.meta.reception, radio));
    h.reset();
    h.process_with(&wire, |view| {
        assert_eq!(view.meta.reception, Reception::default())
    });

    let mut var = LengthFramer::new(
        SyncWord::new(0x14, 8)?,
        LengthField::new(1, 0, 8, BitOrder::MsbFirst)?,
        4,
    )?
    .tolerate_misses(1);
    var.set_reception(radio);
    wire.clear();
    var.encode(&[1, 0x1f], &mut wire)?;
    let mut out = vec![];
    var.process(&wire, &mut out);
    assert_eq!(out[0].meta.reception, radio);
    assert_eq!(var.tracking().state(), SyncState::Locked);
    let mut syndrome = BlockSync::rds();
    syndrome.set_reception(radio);
    wire.clear();
    for i in [0, 1] {
        syndrome.encode(0x1234, i, &mut wire)?;
    }
    syndrome.process(&wire, &mut out);
    assert_eq!(out[1].meta.reception, radio);
    Ok(())
}
