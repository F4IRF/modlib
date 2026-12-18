//! Deterministic round trips and stream contracts for line codes.
use modlib::{
    Bit, Block, SoftBit,
    bits::{BitOrder, Pack, Unpack},
    line::*,
};
use proptest::{prelude::*, test_runner::RngSeed};

/// Compare contiguous and fragmented calls, including a reset mid-word.
#[track_caller]
fn stream<B: Block>(mut block: B, input: &[B::In], chunk: usize) -> Vec<B::Out>
where
    B::Out: PartialEq + std::fmt::Debug,
{
    let mut expected = Vec::new();
    block.process(input, &mut expected);
    block.reset();
    // Discard a partial prefix. A reset must clear buffered state as well
    // as the running phase or register.
    let mut got = Vec::new();
    block.process(&input[..input.len().min(chunk)], &mut got);
    block.reset();
    got.clear();
    let mut rest = input;
    let mut size = chunk;
    while !rest.is_empty() {
        let (piece, tail) = rest.split_at(size.min(rest.len()));
        block.process(&[], &mut got);
        block.process(piece, &mut got);
        rest = tail;
        size = size % chunk + 1;
    }
    assert_eq!(got, expected, "{}", std::any::type_name::<B>());
    block.reset();
    block.process(input, &mut got);
    assert_eq!(&got[expected.len()..], expected);
    assert_eq!(&got[..expected.len()], expected);
    expected
}

const ORDERS: [BitOrder; 2] = [BitOrder::MsbFirst, BitOrder::LsbFirst];

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(0xB173), ..ProptestConfig::default() })]
    #[test]
    fn bytes_round_trip(bytes in prop::collection::vec(any::<u8>(), 0..120), chunk in 1usize..24) {
        for order in ORDERS {
            for invert in [true, false] {
                let (pack, unpack) = (Pack::new(order), Unpack::new(order));
                let bits = stream(if invert { unpack.inverted() } else { unpack }, &bytes, chunk);
                let result = stream(if invert { pack.inverted() } else { pack }, &bits, chunk);
                prop_assert_eq!(&result, &bytes);
            }
        }
    }
}

fn soft(bits: &[Bit]) -> Vec<SoftBit> {
    bits.iter()
        .enumerate()
        .map(|(i, &b)| {
            let confidence = (i % 7 + 1) as f32;
            if b == 0 { confidence } else { -confidence }
        })
        .collect()
}

fn hard(input: &[SoftBit]) -> Vec<Bit> {
    input.iter().map(|&x| u8::from(x < 0.0)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(0xB174), ..ProptestConfig::default() })]
    #[test]
    fn recover_nrz(bits in prop::collection::vec(0u8..2, 1..129), chunk in 1usize..17) {
        for p in [Nrz::Normal, Nrz::Inverted] {
            let wire = stream(p, &bits, chunk);
            let llr = soft(&wire);
            prop_assert_eq!(Polarity::detect(&bits, &wire, 0), Some(p));
            prop_assert_eq!(Polarity::detect_soft(&bits, &llr, 1.0), Some(p));
            prop_assert_eq!(stream(p, &wire, chunk), &bits[..]);
            prop_assert_eq!(hard(&stream(p.soft(), &llr, chunk)), &bits[..]);
        }
    }

    #[test]
    fn nrzi_decisions(bits in prop::collection::vec(0u8..2, 0..129), chunk in 1usize..19, start in 0u8..2) {
        for rx in [Nrzi::space(start), Differential::binary(start)] {
            let wire = stream(rx.encoder(), &bits, chunk);
            prop_assert_eq!(stream(rx, &wire, chunk), &bits[..]);
            prop_assert_eq!(hard(&stream(rx.soft(), &soft(&wire), chunk)), &bits[..]);
        }
    }

    #[test]
    fn phase_increments(raw in prop::collection::vec(any::<u16>(), 0..96), chunk in 1usize..18, order in 2u32..=65536) {
        let data: Vec<_> = raw.iter().map(|&x| (u32::from(x) % order) as u16).collect();
        let rx = Differential::new(order, (order - 1) as u16).expect("alphabet");
        let levels = stream(rx.encoder(), &data, chunk);
        prop_assert_eq!(stream(rx, &levels, chunk), data);
    }

    #[test]
    fn serial_words(raw in prop::collection::vec(any::<u16>(), 0..60), width in 1u32..=16, chunk in 1usize..19) {
        let mask = ((1u32 << width) - 1) as u16;
        let expected: Vec<_> = raw.iter().map(|x| x & mask).collect();
        for order in ORDERS {
            let format = SymbolToBits::new(1 << width, order).expect("alphabet");
            let bits = stream(format, &raw, chunk);
            prop_assert_eq!(stream(format.joiner(), &bits, chunk), &expected[..]);
        }
    }

    #[test]
    fn soft_phase_decisions(raw in prop::collection::vec(any::<u16>(), 0..40), width in 1u32..=16, chunk in 1usize..23) {
        let alphabet = 1 << width;
        let rx = Differential::new(alphabet, (alphabet / 2) as u16).expect("alphabet");
        for order in ORDERS {
            let format = SymbolToBits::new(alphabet, order).expect("alphabet");
            let input = soft(&stream(format, &raw, chunk));
            let out = stream(rx.soft(order).expect("binary"), &input, chunk);
            let expected = stream(format, &stream(rx, &raw, chunk), chunk);
            prop_assert_eq!(hard(&out), expected);
        }
    }

    #[test]
    fn gray_inverse(x in any::<u32>(), raw in prop::collection::vec(any::<u16>(), 0..100), chunk in 1usize..18) {
        prop_assert_eq!(gray::decode(gray::encode(x)), x);
        for (alphabet, map) in [(65536u32, Gray::new(65536)), (4, Gray::custom(&Gray::DMR)),
                                (8, Gray::custom(&Gray::DVB_S2_8PSK))] {
            let map = map.expect("table");
            let input: Vec<_> = raw.iter().map(|n| n & (alphabet - 1) as u16).collect();
            let labels = stream(map.clone(), &input, chunk);
            prop_assert_eq!(stream(map.inverse(), &labels, chunk), input);
        }
    }

    #[test]
    fn confidence_from_scores(labels in prop::collection::vec(0u16..4, 0..80), chunk in 1usize..18) {
        let scores: Vec<_> = labels.iter().flat_map(|&x| (0..4).map(move |y| if x == y { 0.0 } else { -2.0 })).collect();
        let map = Gray::custom(&Gray::DMR).expect("DMR");
        for order in ORDERS {
            let fmt = SymbolToBits::new(4, order).expect("dibits");
            let raw = stream(fmt.soft(), &scores, chunk);
            let custom = stream(map.clone().scores(order), &scores, chunk);
            prop_assert_eq!(hard(&raw), stream(fmt, &labels, chunk));
            prop_assert_eq!(hard(&custom), stream(fmt, &stream(map.clone(), &labels, chunk), chunk));
        }
    }

    #[test]
    fn soft_relabeling(raw in prop::collection::vec(0u16..8, 0..48), chunk in 1usize..13) {
        for order in ORDERS {
            let fmt = SymbolToBits::new(8, order).expect("8-PSK");
            let input = soft(&stream(fmt, &raw, chunk));
            for map in [Gray::new(8), Gray::custom(&Gray::DVB_S2_8PSK)] {
                let map = map.expect("table");
                for direction in [map.clone(), map.inverse()] {
                    let output = stream(direction.clone().soft(order), &input, chunk);
                    let expected = stream(fmt, &stream(direction, &raw, chunk), chunk);
                    prop_assert_eq!(hard(&output), expected);
                }
            }
        }
    }

    #[test]
    fn biphase(bits in prop::collection::vec(0u8..2, 0..96), chunk in 1usize..15, initial in 0u8..2) {
        for mode in [Manchester::Ieee8023, Manchester::Thomas, Manchester::Differential { initial }] {
            let levels = stream(mode.encoder(), &bits, chunk);
            let got: Option<Vec<_>> = stream(mode.decoder(), &levels, chunk).into_iter().collect();
            prop_assert_eq!(got.as_deref(), Some(bits.as_slice()));
            prop_assert_eq!(hard(&stream(mode.soft(), &soft(&levels), chunk)), &bits[..]);
        }
    }

    #[test]
    fn teletype_round_trip(text in "[A-Z0-9 ?+():/='.,\\-]{0,80}", chunk in 1usize..21) {
        use modlib::charset::{Ita2, Ita2Encoder};
        let chars: Vec<_> = text.chars().collect();
        let bits = stream(Ita2Encoder::default(), &chars, chunk);
        prop_assert_eq!(stream(Ita2::default(), &bits, chunk), chars);
    }

    #[test]
    fn varicode_ascii(raw in prop::collection::vec(0u8..128, 0..96), chunk in 1usize..21) {
        use modlib::charset::{Varicode, VaricodeEncoder};
        let chars: Vec<_> = raw.into_iter().map(char::from).collect();
        let bits = stream(VaricodeEncoder::default(), &chars, chunk);
        prop_assert_eq!(stream(Varicode::default(), &bits, chunk), chars);
    }
}

#[test]
fn ax25_flag_with_low_initial_level() {
    let bits = stream(Unpack::new(BitOrder::LsbFirst), &[0x7e], 1);
    let levels = [1, 1, 1, 1, 1, 1, 1, 0];
    assert_eq!(stream(Nrzi::space(0).encoder(), &bits, 3), levels);
    assert_eq!(stream(Nrzi::space(0), &levels, 3), bits);
}

#[test]
fn standard_tone_and_phase_labels() -> Result<(), modlib::ConfigError> {
    let dmr = Gray::custom(&Gray::DMR)?;
    assert_eq!(stream(dmr, &[3, 2, 1, 0], 3), [0b01, 0b00, 0b10, 0b11]);
    let dvb = Gray::custom(&Gray::DVB_S2_8PSK)?;
    // Phase positions in units of π/4, ordered by bit label.
    assert_eq!(
        stream(dvb.inverse(), &[0, 1, 2, 3, 4, 5, 6, 7], 2),
        [1, 0, 4, 5, 2, 7, 3, 6]
    );
    Ok(())
}

#[test]
fn ita2_letter_and_figure_shifts() {
    // ITU-T S.1 Table 1, data elements 1 through 5 in transmission order.
    use modlib::charset::Ita2;
    let bits = b"110001101111101001001111110011".map(|b| b - b'0');
    assert_eq!(stream(Ita2::default(), &bits, 3), ['A', '1', ' ', 'B']);
}

#[test]
fn psk31_idle_and_single_internal_zeros() {
    use modlib::charset::Varicode;
    let bits = b"00010110011000010010100".map(|b| b - b'0');
    assert_eq!(stream(Varicode::default(), &bits, 3), ['a', 'e', ' ', 't']);
}

#[test]
fn confidence_breaks_hard_tie_without_guessing_on_erasures() {
    let reference = [1, 0, 0, 1];
    let obs = [-4.0, -0.5, 5.0, 0.25];
    assert_eq!(Polarity::detect(&reference, &hard(&obs), 2), None);
    assert_eq!(
        Polarity::detect_soft(&reference, &obs, 0.8),
        Some(Polarity::Normal)
    );
    assert_eq!(Polarity::detect_soft(&reference, &obs, 0.9), None);
    assert_eq!(Polarity::detect_soft(&reference, &obs, f64::NAN), None);
    assert_eq!(Polarity::detect_soft(&reference, &[0.0; 4], 0.0), None);
}

#[test]
fn ita2_all_five_bit_patterns() -> Result<(), modlib::ConfigError> {
    use modlib::charset::{Ita2, Shift};
    let format = SymbolToBits::new(32, BitOrder::LsbFirst)?;
    // Read each position from a fresh register, including NUL and shifts.
    for (shift, expected) in [
        (Shift::Letters, "E\nA SIU\rDRJNFCKTZLWHYPQOBGMXV"),
        (Shift::Figures, "3\n- '87\r\x054\x07,�:(5+)2�6019?�./="),
    ] {
        let mut text = String::new();
        for code in 0..32 {
            let input = stream(format, &[code], 1);
            text.extend(stream(Ita2::new(shift), &input, 2));
        }
        assert_eq!(text, expected);
    }
    Ok(())
}
