#![no_main]
//! Invalid lengths, random syndromes, erasures and partial soft inputs.
use libfuzzer_sys::fuzz_target;
use modlib::{Block, fec::*};

fn word<C: BlockCode>(mut code: C, input: &[u8]) {
    let _ = code.decode(input);
    let mut damaged = vec![0; code.n()];
    for (x, &b) in damaged.iter_mut().zip(input) {
        *x = b;
    }
    let original = damaged.clone();
    if let Ok(count) = code.correct(&mut damaged) {
        assert_eq!(
            count,
            original
                .iter()
                .zip(&damaged)
                .filter(|(a, b)| a != b)
                .count()
        );
        assert_eq!(
            code.encode(&damaged[..code.k()]).expect("systematic"),
            damaged
        );
    }
}

fuzz_target!(|input: &[u8]| {
    let Some((&config, raw)) = input.split_first() else {
        return;
    };
    let bits: Vec<_> = raw.iter().map(|&x| x & 1).collect();
    match config % 10 {
        0 => word(Hamming::new(16, 11, true).expect("fixed"), &bits),
        1 => word(Golay::new(config & 16 != 0), &bits),
        2 => word(Crc::ads_b(), &bits),
        3 => word(Bch::bch_31_21().extended(), &bits),
        4 => word(ReedSolomon::dvb(), raw),
        5 => {
            let mut rs = ReedSolomon::new(31, 21, 0x11d, 3, 2).expect("fixed");
            let mut data = [0; 31];
            for (p, &x) in data.iter_mut().zip(raw) {
                *p = x;
            }
            let erased: Vec<_> = raw
                .iter()
                .rev()
                .take(usize::from(config % 13))
                .map(|&x| usize::from(x & 31))
                .collect();
            if rs.correct_erasures(&mut data, &erased).is_ok() {
                assert_eq!(rs.encode(&data[..21]).expect("systematic"), data);
            }
        }
        6 => {
            let mut rx = CodeStream::decoder(Bch::bch_31_21()).expect("fixed");
            let mut out = vec![];
            for chunk in raw.chunks(7) {
                rx.process(chunk, &mut out);
            }
            assert_eq!(out.len(), raw.len() / 31 * 21);
        }
        _ => {
            let values: Vec<_> = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&x| f32::from_le_bytes(x))
                .collect();
            let mut out = Vec::new();
            if config % 10 == 7 {
                let mut code = Ldpc::quasi_cyclic(3, &[vec![0, 1, -1], vec![2, -1, 0]], 8, 0.8)
                    .expect("fixed");
                for part in values.chunks(5) {
                    code.process(part, &mut out);
                }
                assert_eq!(out.len(), values.len() / 9 * 3);
            } else {
                let code = ConvCode::dvb(Puncture::R56);
                let mut rx = Viterbi::new(&code, 15).expect("fixed");
                let mut data = vec![];
                rx.process(&values, &mut data);
                let _ = rx.finish_terminated(&mut data);
                assert!(data.iter().all(|&b| b <= 1));
                if config == 9 {
                    let _ = Viterbi::tail_biting(&ConvCode::k5(), &values[..values.len().min(20)]);
                }
            }
        }
    }
});
