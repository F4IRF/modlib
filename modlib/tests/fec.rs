//! Channel coding on reproducible, fragmented data streams.
use modlib::{Block, ConfigError, fec::*};

#[track_caller]
fn stream<B: Block>(mut block: B, input: &[B::In]) -> Vec<B::Out>
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut expected = Vec::new();
    block.process(input, &mut expected);
    block.reset();
    let mut out = Vec::new();
    block.process(&input[..input.len().min(3)], &mut out);
    block.reset();
    out.clear();
    let mut rest = input;
    for size in [1, 11, 2, 37, 5, 3].into_iter().cycle() {
        if rest.is_empty() {
            break;
        }
        block.process(&[], &mut out);
        let (part, tail) = rest.split_at(size.min(rest.len()));
        block.process(part, &mut out);
        rest = tail;
    }
    assert_eq!(out, expected);
    out
}

#[test]
fn ccsds_255_bit_sequence() -> Result<(), ConfigError> {
    use modlib::bits::{BitOrder, Pack};
    let pn = stream(Lfsr::fibonacci(8, 0xa9, 255)?, &[(); 510]);
    assert_eq!(&pn[..255], &pn[255..]);
    // CCSDS 131.0-B-5, section 10, first 40 bits of the short sequence.
    assert_eq!(
        stream(Pack::new(BitOrder::MsbFirst), &pn[..40]),
        [0xff, 0x48, 0x0e, 0xc0, 0x9a]
    );
    Ok(())
}

fn llr(bits: &[u8]) -> Vec<f32> {
    bits.iter()
        .map(|&b| if b == 0 { 4.0 } else { -4.0 })
        .collect()
}

#[test]
fn whitening_and_soft_signs() -> Result<(), ConfigError> {
    let data: Vec<_> = (0..523).map(|n| ((n * 17 + n / 5) % 2) as u8).collect();
    for tx in [
        Scrambler::ccsds(),
        Scrambler::dvb(),
        Scrambler::wlan(127)?,
        Scrambler::g3ruh(12345)?,
        Scrambler::multiplicative(1 << 63, u64::MAX)?,
    ] {
        let wire = stream(tx.clone(), &data);
        assert_eq!(stream(tx.clone().inverse(), &wire), data);
        assert_eq!(stream(tx.soft(), &llr(&wire)), llr(&data));
    }
    assert_eq!(stream(Scrambler::dvb(), &[0; 8]), [0, 0, 0, 0, 0, 0, 1, 1]);
    Ok(())
}

#[test]
fn burst_dispersion_and_forney_latency() -> Result<(), ConfigError> {
    let tx = Interleaver::<f32>::block(8, 16)?;
    let mut burst = [0.0; 128];
    burst[..16].fill(1.0);
    let spaced = stream(tx.clone(), &burst);
    assert!(
        spaced
            .chunks_exact(8)
            .all(|c| c[0] == 1.0 && c[1..] == [0.0; 7])
    );
    assert_eq!(stream(tx.inverse(), &spaced), burst);
    let tx = Interleaver::<u16>::dvb();
    let delay = tx.delay();
    assert_eq!(delay, 2244);
    let data: Vec<_> = (1..=3000).collect();
    let mut padded = data.clone();
    padded.resize(data.len() + delay, 0);
    let wire = stream(tx.clone(), &padded);
    assert_eq!(wire[0], 1);
    assert_eq!(wire[205], 2);
    assert_eq!(&stream(tx.inverse(), &wire)[delay..], data);
    Ok(())
}

use proptest::{prelude::*, test_runner::RngSeed};

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(0xFEC4), ..ProptestConfig::default() })]
    #[test]
    fn field_axioms(a in 0u16..256, b in 1u16..256, c in 0u16..256) {
        for polynomial in [0x11d, 0x187] {
            let field = Gf2m::new(8, polynomial).expect("primitive");
            let mul = |x,y| field.mul(x,y).expect("element");
            prop_assert_eq!(mul(a,b), mul(b,a));
            prop_assert_eq!(mul(a,b ^ c), mul(a,b) ^ mul(a,c));
            prop_assert_eq!(mul(a,mul(b,c)), mul(mul(a,b),c));
            prop_assert_eq!(field.div(mul(a,b),b), Some(a));
            prop_assert_eq!(field.alpha(field.log(b).expect("nonzero").into()), b);
        }
    }
}

#[test]
fn hamming_all_single_and_extended_double_errors() -> Result<(), Box<dyn std::error::Error>> {
    for (n, k, extended) in [
        (7, 4, false),
        (8, 4, true),
        (13, 9, false),
        (15, 11, false),
        (16, 11, true),
    ] {
        let mut code = Hamming::new(n, k, extended)?;
        let data: Vec<_> = (0..k).map(|i| (i % 2) as u8).collect();
        let mut word = code.encode(&data)?;
        assert_eq!(code.decode(&word)?.errors_fixed, 0);
        for i in 0..n {
            word[i] ^= 1;
            let result = code.decode(&word)?;
            assert_eq!(result.errors_fixed, 1);
            assert_eq!(result.data, data);
            if extended {
                for j in i + 1..n {
                    word[j] ^= 1;
                    assert_eq!(code.decode(&word), Err(Uncorrectable::Capacity));
                    word[j] ^= 1;
                }
            }
            word[i] ^= 1;
        }
    }
    Ok(())
}

fn block_loop<C: BlockCode + Clone>(
    code: C,
    payload: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut word = code.encode(payload)?;
    word[0] ^= 1;
    let data = payload.repeat(3);
    let mut expected = code.encode(payload)?.repeat(2);
    expected.extend_from_slice(&word);
    let mut encoded = stream(CodeStream::encoder(code.clone())?, &data)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    encoded[2 * code.n()] ^= 1;
    assert_eq!(encoded, expected);
    let got = stream(CodeStream::decoder(code)?, &encoded)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(got, data);
    Ok(())
}

#[test]
fn hamming_stream() -> Result<(), Box<dyn std::error::Error>> {
    block_loop(Hamming::new(7, 4, false)?, &[1, 0, 1, 1])
}

#[test]
fn golay_three_errors_and_four_bit_detection() -> Result<(), Box<dyn std::error::Error>> {
    let data = [1, 0, 1, 1, 0, 0, 1, 0, 1, 0, 1, 0];
    for ext in [false, true] {
        let mut code = Golay::new(ext);
        block_loop(code.clone(), &data)?;
        let mut wire = code.encode(&data)?;
        for i in 0..code.n() {
            for j in 0..i {
                for k in 0..j {
                    for p in [i, j, k] {
                        wire[p] ^= 1;
                    }
                    assert_eq!(code.decode(&wire)?.data, data);
                    if ext {
                        for l in 0..k {
                            wire[l] ^= 1;
                            assert_eq!(code.decode(&wire), Err(Uncorrectable::Capacity));
                            wire[l] ^= 1;
                        }
                    }
                    for p in [i, j, k] {
                        wire[p] ^= 1;
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn ads_b_plain_parity_known_word() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::bits::{BitOrder, Unpack};
    let raw = [
        0x8d, 0x40, 0x62, 0x1d, 0x58, 0xc3, 0x82, 0xd6, 0x90, 0xc8, 0xac, 0x28, 0x63, 0xa7,
    ];
    let mut bits = stream(Unpack::new(BitOrder::MsbFirst), &raw);
    let mut code = Crc::ads_b();
    assert_eq!(code.encode(&bits[..88])?, bits);
    block_loop(code.clone(), &bits[..88])?;
    for i in 0..112 {
        let mut damaged = bits.clone();
        damaged[i] ^= 1;
        assert_eq!(code.correct(&mut damaged)?, 1);
        assert_eq!(damaged, bits);
    }
    bits[0] ^= 1;
    bits[1] ^= 1;
    assert_eq!(code.correct(&mut bits), Err(Uncorrectable::Capacity));
    Ok(())
}

#[test]
fn binary_bch_error_radius() -> Result<(), Box<dyn std::error::Error>> {
    let mut code = Bch::bch_31_21().extended();
    let data: Vec<_> = (0..21).map(|i| (i % 2) as u8).collect();
    block_loop(code.clone(), &data)?;
    let wire = code.encode(&data)?;
    for i in 0..32 {
        for j in 0..i {
            let mut bad = wire.clone();
            bad[i] ^= 1;
            bad[j] ^= 1;
            assert_eq!(
                code.decode(&bad)?,
                Corrected {
                    data: data.clone(),
                    errors_fixed: 2
                }
            );
            for k in 0..j {
                bad[k] ^= 1;
                assert!(code.decode(&bad).is_err());
                bad[k] ^= 1;
            }
        }
    }
    let mut shortened = Bch::new(Gf2m::new(8, 0x11d)?, 147, 5)?;
    let data = vec![1; shortened.k()];
    let mut wire = shortened.encode(&data)?;
    for i in [3, 20, 48, 79, 146] {
        wire[i] ^= 1;
    }
    assert_eq!(shortened.decode(&wire)?.data, data);
    Ok(())
}

#[test]
fn reed_solomon_random_access_errors() -> Result<(), Box<dyn std::error::Error>> {
    for mut code in [
        ReedSolomon::dvb(),
        ReedSolomon::new(255, 223, 0x187, 112, 11)?,
        ReedSolomon::new(69, 54, 0x11d, 3, 2)?,
    ] {
        let data: Vec<_> = (0..code.k()).map(|i| (i * 37 + 3) as u8).collect();
        block_loop(code.clone(), &data)?;
        let mut bad = code.encode(&data)?;
        let t = (code.n() - code.k()) / 2;
        for errors in 1..=t {
            let pos = (errors * 11) % code.n();
            bad[pos] ^= (errors * 7) as u8;
            let corrected = code.decode(&bad)?;
            assert_eq!(corrected.errors_fixed, errors);
            assert_eq!(corrected.data, data);
        }
        bad[0] ^= 123;
        assert!(code.decode(&bad).is_err());
    }
    Ok(())
}

#[test]
fn reed_solomon_erasure_budget() -> Result<(), Box<dyn std::error::Error>> {
    let mut rs = ReedSolomon::dvb();
    let word = rs.encode(&[53; 188])?;
    for known in 0..=16 {
        let mut bad = word.clone();
        let count = known + (16 - known) / 2;
        for i in 0..count {
            bad[i * 13] ^= i as u8 + 1;
        }
        let positions: Vec<_> = (0..known).map(|i| i * 13).collect();
        assert_eq!(rs.correct_erasures(&mut bad, &positions)?, count);
        assert_eq!(bad, word);
    }
    let mut bad = word.clone();
    assert_eq!(
        rs.correct_erasures(&mut bad, &[0, 0]),
        Err(Uncorrectable::Value)
    );
    assert_eq!(
        rs.correct_erasures(&mut bad, &[204]),
        Err(Uncorrectable::Value)
    );
    assert_eq!(
        rs.correct_erasures(&mut bad, &[0; 17]),
        Err(Uncorrectable::Capacity)
    );
    Ok(())
}

#[test]
fn ccsds_dual_basis_errors_and_erasures() -> Result<(), Box<dyn std::error::Error>> {
    let mut rs = ReedSolomon::ccsds();
    let data: Vec<_> = (0..223).collect();
    block_loop(rs.clone(), &data)?;
    let wire = rs.encode(&data)?;
    assert_eq!(&wire[..223], data);
    let mut bad = wire.clone();
    for x in &mut bad[231..] {
        *x ^= 0x9b;
    }
    let erased: Vec<_> = (239..255).collect();
    assert_eq!(rs.correct_erasures(&mut bad, &erased)?, 24);
    assert_eq!(bad, wire);
    Ok(())
}

#[test]
fn impulse_and_puncture_order() {
    let impulse = [1, 0, 0, 0, 0, 0, 0];
    let full = [1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1, 1];
    let code = ConvCode::dvb(Puncture::R12);
    assert_eq!(stream(code.encoder(), &impulse), full);
    let mut tx = code.encoder();
    let mut y = vec![];
    tx.process(&[1], &mut y);
    tx.terminate(&mut y);
    assert_eq!(y, full);
    assert_eq!(
        stream(ConvCode::ccsds().encoder(), &impulse),
        [1, 0, 1, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0]
    );
    assert_eq!(
        stream(ConvCode::dvb(Puncture::R78).encoder(), &impulse),
        [1, 1, 0, 1, 1, 0, 1, 1]
    );
    assert_eq!(
        stream(ConvCode::dvb(Puncture::R34).encoder(), &impulse[..3]),
        [1, 1, 0, 1]
    );
}

#[test]
fn punctured_trellises_and_zero_termination() -> Result<(), Box<dyn std::error::Error>> {
    let data: Vec<_> = (0..783)
        .map(|k| ((k * 101 + k / 5 + k / 17) % 2) as u8)
        .collect();
    for code in [
        ConvCode::ccsds(),
        ConvCode::k5(),
        ConvCode::k9(),
        ConvCode::new(5, &[0o23, 0o35, 0o31])?.punctured(&[5, 7, 3])?,
        ConvCode::dvb(Puncture::R12),
        ConvCode::dvb(Puncture::R23),
        ConvCode::dvb(Puncture::R34),
        ConvCode::dvb(Puncture::R56),
        ConvCode::dvb(Puncture::R78),
    ] {
        let mut tx = code.encoder();
        let mut wire = vec![];
        tx.process(&data, &mut wire);
        let mut rx = Viterbi::new(&code, 72)?;
        let mut y = vec![];
        rx.process_hard(&wire, &mut y);
        rx.finish(&mut y)?;
        assert_eq!(y, data);
        tx.terminate(&mut wire);
        let values = llr(&wire);
        let prefix = stream(rx.clone(), &values);
        y.clear();
        for chunk in values.chunks(7) {
            rx.process(chunk, &mut y);
        }
        assert_eq!(y, prefix);
        rx.finish_terminated(&mut y)?;
        assert_eq!(y, data);
        y.clear();
        let quantized: Vec<_> = values.iter().map(|&x| x as i8).collect();
        rx.process_quantized(&quantized, &mut y);
        rx.finish_terminated(&mut y)?;
        assert_eq!(y, data);
    }
    Ok(())
}

#[test]
fn circular_trellises_and_ambiguous_frames() -> Result<(), Box<dyn std::error::Error>> {
    for code in [
        ConvCode::k5(),
        ConvCode::ccsds(),
        ConvCode::dvb(Puncture::R23),
    ] {
        for length in [0, 1, 3, 7, 67] {
            let data: Vec<_> = (0..length)
                .map(|k| ((k * 31 + k / 3 + 1) % 2) as u8)
                .collect();
            let encoded = code.tail_biting(&data);
            assert_eq!(Viterbi::tail_biting(&code, &llr(&encoded))?, data);
        }
    }
    let code = ConvCode::ccsds();
    assert_eq!(
        Viterbi::tail_biting(&code, &[0.0; 30]),
        Err(Uncorrectable::Ambiguous)
    );
    assert_eq!(
        Viterbi::tail_biting(&code, &[0.0; 11]),
        Err(Uncorrectable::Length)
    );
    assert_eq!(
        Viterbi::tail_biting(&ConvCode::k9(), &[0.0; 3000]),
        Err(Uncorrectable::Length)
    );
    Ok(())
}

#[test]
fn sparse_ldpc_soft_recovery() -> Result<(), Box<dyn std::error::Error>> {
    let rows = [
        vec![0, 1, 3],
        vec![1, 2, 4],
        vec![0, 2, 5],
        vec![0, 1, 2, 6],
    ];
    let mut code = Ldpc::new(7, &rows, 12, 0.8)?;
    for x in 0..8 {
        let data: Vec<_> = (0..3).map(|i| (x >> i) & 1).collect();
        let word = code.encode(&data)?;
        for i in 0..7 {
            let mut values = llr(&word);
            values[i] *= -0.1;
            assert_eq!(code.decode(&values)?.data, data);
            let got = stream(code.clone(), &values.repeat(5))
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(got, data.repeat(5));
        }
    }
    Ok(())
}

#[test]
fn quasi_cyclic_shifts_are_row_relative() -> Result<(), Box<dyn std::error::Error>> {
    let base = [vec![0, 1, -1], vec![2, -1, 0]];
    let mut code = Ldpc::quasi_cyclic(3, &base, 10, 0.8)?;
    let wire = code.encode(&[1, 0, 0])?;
    assert_eq!(wire, [1, 0, 0, 0, 1, 0, 0, 1, 0]);
    let mut values = llr(&wire);
    values[0] = 0.0;
    assert_eq!(code.decode(&values)?.data, [1, 0, 0]);
    assert!(Ldpc::quasi_cyclic(0, &base, 10, 0.8).is_err());
    assert!(Ldpc::quasi_cyclic(2, &base, 10, 0.8).is_err());
    assert!(Ldpc::quasi_cyclic(usize::MAX, &base, 10, 0.8).is_err());
    assert!(Ldpc::quasi_cyclic(3, &[vec![1, 0], vec![0]], 10, 0.8).is_err());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, rng_seed: RngSeed::Fixed(0x441A), ..ProptestConfig::default() })]
    #[test]
    fn permutation_inverses(keys in prop::collection::vec(any::<u32>(), 1..129)) {
        let mut table:Vec<_> = (0..keys.len()).collect();
        table.sort_by_key(|&i|keys[i]);
        let tx = Interleaver::permutation(&table).expect("permutation");
        prop_assert_eq!(tx.delay(), 0);
        let wire = stream(tx.clone(), &keys);
        prop_assert_eq!(stream(tx.inverse(), &wire), keys);
    }

    #[test]
    fn shortened_rs_mixed_damage(
        data in prop::collection::vec(any::<u8>(), 1..100),
        erased in 0usize..=16, seed in any::<usize>(),
        delta in 1u8..=255, first in any::<u8>(),
    ) {
        let n = data.len()+16;
        let mut rs = ReedSolomon::new(n, data.len(), 0x11d, first, 11).expect("code");
        let wire = rs.encode(&data).expect("payload");
        let mut bad = wire.clone();
        let count = erased + (16 - erased) / 2;
        let positions:Vec<_> = (0..count).map(|i|(seed%n+i)%n).collect();
        for &i in &positions { bad[i] ^= delta; }
        prop_assert_eq!(rs.correct_erasures(&mut bad, &positions[..erased]), Ok(count));
        prop_assert_eq!(bad, wire);
    }

    #[test]
    fn scrambler_and_viterbi_random_chunks(
        bits in prop::collection::vec(0u8..2, 0..250),
        seed in 0u64..131072, chunk in 1usize..23,
    ) {
        let whitener = Scrambler::g3ruh(seed).expect("17 bits");
        let whitened = stream(whitener.clone(), &bits);
        let code = ConvCode::dvb(Puncture::R34);
        let mut tx = code.encoder();
        let mut wire = vec![];
        for part in whitened.chunks(chunk) { tx.process(part,&mut wire); }
        tx.terminate(&mut wire);
        let mut rx = Viterbi::new(&code, 42).expect("depth");
        let mut decoded = vec![];
        for part in llr(&wire).chunks(chunk) { rx.process(part,&mut decoded); }
        rx.finish_terminated(&mut decoded).expect("tail");
        prop_assert_eq!(stream(whitener.inverse(),&decoded),bits);
    }
}
