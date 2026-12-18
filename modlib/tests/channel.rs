//! Reproducible additive white Gaussian noise checks, independent of the modems.
use modlib::{Block, Complex32, ConfigError, SampleRate, digital::*};
use std::f64::consts::{PI, TAU};

const SEED: u64 = 0x9acd_3221_a847_6513;
struct Source(u64);
impl Source {
    fn uniform(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (f64::from((self.0 >> 32) as u32) + 0.5) / 4294967296.0
    }
    fn add_noise(&mut self, iq: &mut [Complex32], n0: f64) {
        for z in iq {
            let r = (-n0 * self.uniform().ln()).sqrt();
            let (s, c) = (TAU * self.uniform()).sin_cos();
            *z += Complex32::new((r * c) as f32, (r * s) as f32);
        }
    }
}

// Numerical Gaussian tail integral for the reference curve. For 8-PSK
// and 16-QAM use the nearest-neighbor Gray approximation at high Eb/N0.
fn q(x: f64) -> f64 {
    let dx = (12.0 - x) / 4096.0;
    (0..4096)
        .map(|k| (-0.5 * (x + (f64::from(k) + 0.5) * dx).powi(2)).exp())
        .sum::<f64>()
        * dx
        / TAU.sqrt()
}

fn check_ber(name: &str, db: f64, errors: usize, count: usize, curve: impl Fn(f64) -> f64) {
    let measured = errors as f64 / count as f64;
    let theoretical = |eb: f64| curve(10.0_f64.powf(eb / 10.0));
    let range = theoretical(db + 1.0)..=theoretical(db - 1.0);
    eprintln!(
        "{name} at {db} dB: {errors}/{count} = {measured:.6}, expected {:.6}",
        theoretical(db)
    );
    assert!(
        range.contains(&measured),
        "{name} at {db} dB: {measured} outside {range:?}, seed {SEED:#x}"
    );
}

#[test]
fn gray_linear_ber_within_one_db() -> Result<(), ConfigError> {
    for (mode, levels) in [
        (Linear::Bpsk, [4.0, 6.0, 8.0]),
        (Linear::Qpsk, [4.0, 6.0, 8.0]),
        (Linear::Psk(8), [6.0, 8.0, 10.0]),
        (Linear::Qam(16), [6.0, 8.0, 10.0]),
    ] {
        let bits = mode.constellation()?.bits();
        let link = LinearDemod::builder()
            .preset(mode.clone())
            .sample_rate(SampleRate::new(48000)?);
        let mut rng = Source(SEED);
        let labels: Vec<_> = (0..100_000)
            .map(|_| (rng.uniform() * (1 << bits) as f64) as u16)
            .collect();
        let mut signal = Vec::new();
        link.modulator()?.process(&labels, &mut signal);
        for db in levels {
            let mut x = signal.clone();
            let n0 = 1.0 / (bits as f64 * 10.0_f64.powf(db / 10.0));
            rng.add_noise(&mut x, n0);
            let mut llr = Vec::new();
            link.clone()
                .noise_variance(n0 as f32)
                .build()?
                .process(&x, &mut llr);
            assert_eq!(llr.len(), labels.len() * bits);
            let errors = labels
                .iter()
                .zip(llr.chunks_exact(bits))
                .map(|(&sent, word)| {
                    let got = word
                        .iter()
                        .fold(0u16, |value, &b| value * 2 + u16::from(b < 0.0));
                    (sent ^ got).count_ones() as usize
                })
                .sum();
            check_ber(
                &format!("{mode:?}"),
                db,
                errors,
                llr.len(),
                |eb| match bits {
                    3 => 2.0 / 3.0 * q((6.0 * eb).sqrt() * (PI / 8.0).sin()),
                    4 => 0.75 * q((0.8 * eb).sqrt()),
                    _ => q((2.0 * eb).sqrt()),
                },
            );
        }
    }
    Ok(())
}

#[cfg(feature = "fft")]
#[test]
fn noncoherent_orthogonal_fsk_ber() -> Result<(), ConfigError> {
    let mut rng = Source(SEED);
    let fs = SampleRate::new(48000)?;
    let (mut tx, _) = Cpfsk::new(2, 1.0).link(fs, 4)?;
    let data: Vec<_> = (0..40000).map(|_| u16::from(rng.uniform() > 0.5)).collect();
    let mut x = Vec::new();
    tx.process(&data, &mut x);
    for db in [4.0, 6.0, 8.0] {
        let mut signal = x.clone();
        rng.add_noise(&mut signal, 4.0 / 10.0_f64.powf(db / 10.0));
        let mut labels = Vec::new();
        MfskDemod::new(fs, 4, 2)?.process(&signal, &mut labels);
        assert_eq!(labels.len(), data.len());
        let errors = data.iter().zip(labels).filter(|(a, b)| **a != *b).count();
        check_ber("BFSK", db, errors, data.len(), |eb| 0.5 * (-0.5 * eb).exp());
    }
    Ok(())
}

#[test]
fn measured_evm_tracks_noise_level() -> Result<(), ConfigError> {
    let mut rng = Source(SEED);
    let link = LinearDemod::builder()
        .sample_rate(SampleRate::new(48000)?)
        .preset(Linear::Qpsk);
    for db in [15.0, 20.0, 30.0] {
        let mut x = Vec::new();
        link.modulator()?.process(&[1; 10000], &mut x);
        rng.add_noise(&mut x, 10.0_f64.powf(-db / 10.0));
        let mut rx = link.build()?;
        rx.process(&x, &mut Vec::new());
        assert!((rx.snr_db().expect("signal") - db).abs() < 1.0);
        assert!((rx.evm_db().expect("signal") + db).abs() < 1.0);
    }
    Ok(())
}

#[test]
fn carrier_and_clock_stay_locked() -> Result<(), ConfigError> {
    use modlib::{Hz, sync::TimingDetector};
    // Keep a short drift test in debug. Release checks a million decisions
    // after acquisition for each direction, including the filter transients.
    let count = if cfg!(debug_assertions) {
        12_000
    } else {
        1_002_000
    };
    let mut rng = Source(SEED);
    let fs = SampleRate::new(48000)?;
    let link = LinearDemod::builder()
        .preset(Linear::Qpsk)
        .sample_rate(fs)
        .symbol_rate(Hz(12000.0))
        .span(8)
        .timing(TimingDetector::Gardner, 0.008)
        .carrier(0.03, 0.0, 0.0);
    let data: Vec<_> = (0..count).map(|_| (rng.uniform() * 4.0) as u16).collect();
    let mut tx = link.modulator()?;
    let mut source = Vec::new();
    tx.process(&data, &mut source);
    tx.drain(&mut source);
    for sign in [-1.0, 1.0] {
        let mut rx = link.build()?;
        let ratio = 1.0 + sign * 100e-6;
        // The initial phase is drawn within a QPSK quadrant. Larger
        // rotations need an external ambiguity reference.
        let phase = (rng.uniform() - 0.5) * 0.8;
        let mut chunk = Vec::with_capacity(257);
        let mut llr = Vec::new();
        let mut acquired = None;
        let mut n = 0;
        loop {
            let time = n as f64 / ratio + 0.2;
            let k = time as usize;
            if k + 1 >= source.len() {
                break;
            }
            let point = source[k] + (source[k + 1] - source[k]) * (time - k as f64) as f32;
            let (s, c) = (phase + sign * TAU * 0.0025 * n as f64 / 4.0).sin_cos();
            chunk.push(point * Complex32::new(c as f32, s as f32));
            n += 1;
            if chunk.len() == 257 {
                rx.process(&chunk, &mut llr);
                chunk.clear();
                if rx.locked() {
                    acquired.get_or_insert(llr.len() / 2);
                }
                if llr.len() > 4000 {
                    assert!(rx.locked(), "lost lock at symbol {}", llr.len() / 2);
                }
            }
        }
        rx.process(&chunk, &mut llr);
        assert!(acquired.is_some_and(|k| k < 1000));
        assert!(llr.len() / 2 >= count - 3);
        for (k, (&symbol, word)) in data.iter().zip(llr.chunks_exact(2)).enumerate().skip(1000) {
            let decoded = 2 * u16::from(word[0] < 0.0) + u16::from(word[1] < 0.0);
            assert_eq!(
                decoded, symbol,
                "clock sign {sign} symbol {k}, seed {SEED:#x}"
            );
        }
        eprintln!(
            "{} ppm: locked by {acquired:?}, {} decisions, EVM {:?} dB",
            sign * 100.0,
            llr.len() / 2,
            rx.evm_db()
        );
    }
    Ok(())
}

#[test]
fn line_codes_over_inverted_noisy_bpsk() -> Result<(), ConfigError> {
    use modlib::bits::BitOrder;
    use modlib::line::{Manchester, Nrzi, Polarity, SymbolToBits};

    // Keep energy per payload bit fixed when Manchester doubles the rate.
    let mut rng = Source(SEED);
    let payload: Vec<_> = (0..100_000)
        .map(|_| u8::from(rng.uniform() > 0.5))
        .collect();
    let db = 6.0;
    let rate = SampleRate::new(48000)?;
    for mode in [
        None,
        Some(Manchester::Ieee8023),
        Some(Manchester::Differential { initial: 1 }),
    ] {
        let mut levels = Vec::new();
        let nrzi = Nrzi::space(1);
        if let Some(code) = mode {
            code.encoder().process(&payload, &mut levels);
        } else {
            nrzi.encoder().process(&payload, &mut levels);
        }
        let n0 = (levels.len() as f64 / payload.len() as f64) / 10.0_f64.powf(db / 10.0);
        let link = LinearDemod::builder()
            .sample_rate(rate)
            .noise_variance(n0 as f32);
        let mut symbols = Vec::new();
        SymbolToBits::new(2, BitOrder::MsbFirst)?
            .joiner()
            .process(&levels, &mut symbols);
        let mut iq = Vec::new();
        link.modulator()?.process(&symbols, &mut iq);
        for z in &mut iq {
            *z = -*z;
        }
        rng.add_noise(&mut iq, n0);

        let mut llr = Vec::new();
        let mut demod = link.build()?;
        for chunk in iq.chunks(73) {
            demod.process(chunk, &mut llr);
        }
        let polarity = Polarity::detect_soft(&levels[..32], &llr[..32], 0.5).expect("known prefix");
        assert_eq!(polarity, Polarity::Inverted);
        let mut aligned = Vec::new();
        polarity.soft().process(&llr, &mut aligned);
        let mut recovered = Vec::new();
        if let Some(code) = mode {
            let mut rx = code.soft();
            for chunk in aligned.chunks(29) {
                rx.process(chunk, &mut recovered);
            }
            rx.finish()?;
        } else {
            nrzi.soft().process(&aligned, &mut recovered);
        }
        assert_eq!(recovered.len(), payload.len());
        let errors = recovered
            .iter()
            .zip(&payload)
            .filter(|&(l, b)| u8::from(*l < 0.0) != *b)
            .count();
        check_ber(
            &mode.map_or("NRZ-S".into(), |m| format!("{m:?}")),
            db,
            errors,
            payload.len(),
            |eb| {
                let p = q((2.0 * eb).sqrt());
                // With a transition decision exactly one of two levels must be wrong.
                if mode == Some(Manchester::Ieee8023) {
                    p
                } else {
                    2.0 * p * (1.0 - p)
                }
            },
        );
    }
    Ok(())
}

#[test]
fn viterbi_coding_gain() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::fec::{ConvCode, Viterbi};
    let n = if cfg!(debug_assertions) {
        12_000
    } else {
        1_000_000
    };
    let mut rng = Source(SEED);
    let data: Vec<_> = (0..n).map(|_| u8::from(rng.uniform() > 0.5)).collect();
    let code = ConvCode::ccsds();
    let mut tx = code.encoder();
    let mut encoded = Vec::new();
    tx.process(&data, &mut encoded);
    tx.terminate(&mut encoded);
    let rate = SampleRate::new(48000)?;
    let link = LinearDemod::builder().sample_rate(rate);
    let mut errors = Vec::new();
    // Equal energy per information bit, including the zero tail.
    for (db, wire) in [
        (3.6, &data),
        (3.6, &encoded),
        (4.4, &encoded),
        (5.5, &encoded),
        (9.6, &data),
    ] {
        let n0 = wire.len() as f64 / n as f64 / 10.0_f64.powf(db / 10.0);
        let labels: Vec<_> = wire.iter().copied().map(u16::from).collect();
        let mut iq = Vec::new();
        link.modulator()?.process(&labels, &mut iq);
        rng.add_noise(&mut iq, n0);
        let mut llr = Vec::new();
        link.clone()
            .noise_variance(n0 as f32)
            .build()?
            .process(&iq, &mut llr);
        let coded = wire.len() != n;
        let mut received = Vec::with_capacity(n);
        if coded {
            let mut rx = Viterbi::new(&code, 56)?;
            for piece in llr.chunks(257) {
                rx.process(piece, &mut received);
            }
            rx.finish_terminated(&mut received)?;
        } else {
            received.extend(llr.iter().map(|&x| u8::from(x < 0.0)));
        }
        assert_eq!(received.len(), n);
        let count = received.iter().zip(&data).filter(|(a, b)| a != b).count();
        eprintln!("K7 coded={coded} Eb/N0={db} dB errors={count}/{n} seed={SEED:#x}");
        errors.push(count);
    }
    assert!(errors[1] * 10 < errors[0], "{errors:?}");
    if !cfg!(debug_assertions) {
        // Uncoded BPSK reaches 1e-5 near 9.6 dB. Bracket the coded
        // crossing between 3.6 and 5.5 dB without fitting rare events.
        assert!(errors[1] > 10 && errors[3] <= 10, "{errors:?}");
        check_ber("uncoded BPSK", 9.6, errors[4], n, |eb| q((2.0 * eb).sqrt()));
    }
    Ok(())
}

use modlib::frame::{SoftSyncDetector, SyncDetector, SyncWord};

fn binomial_32(k: u8, p: f64) -> f64 {
    let mut term = (1.0 - p).powi(32);
    let mut total = term;
    for i in 1..=k {
        term *= f64::from(33 - i) / f64::from(i) * p / (1.0 - p);
        total += term;
    }
    total
}

fn within_sampling_error(observed: usize, n: usize, p: f64) {
    let expected = p * n as f64;
    let sigma = (expected * (1.0 - p)).sqrt();
    assert!(
        (observed as f64 - expected).abs() < 6.0 * sigma + 2.0,
        "observed {observed}, expected {expected}, seed {SEED:#x}"
    );
}

#[test]
fn sync_detection_in_noise() -> Result<(), ConfigError> {
    // One polarity. Evaluate independent marker trials at known offsets,
    // then slide over random BPSK at the same energy for false alarms.
    let marker = SyncWord::new(0x1acffc1d, 32)?;
    let mut bits = vec![];
    marker.write(&mut bits);
    let mut rng = Source(SEED);
    let n = if cfg!(debug_assertions) { 512 } else { 20_000 };
    let background = if cfg!(debug_assertions) {
        8192
    } else {
        1_000_000
    };
    for db in [-5.0, -3.0, -1.0] {
        let n0 = 10f64.powf(-db / 10.0);
        let mut iq: Vec<_> = bits
            .iter()
            .cycle()
            .take(32 * n)
            .map(|&b| Complex32::new(if b == 0 { 1.0 } else { -1.0 }, 0.0))
            .collect();
        iq.extend(
            (0..background)
                .map(|_| Complex32::new(if rng.uniform() < 0.5 { 1.0 } else { -1.0 }, 0.0)),
        );
        rng.add_noise(&mut iq, n0);
        let soft: Vec<_> = iq.iter().map(|z| z.re).collect();
        let hard: Vec<_> = soft.iter().map(|&x| u8::from(x < 0.0)).collect();
        for (k, t) in [(6, 0.60), (7, 0.55)] {
            let mut hd = SyncDetector::new(&[marker], k, false)?;
            let mut sd = SoftSyncDetector::new(&[marker], t, false)?;
            let (mut h, mut s) = (vec![], vec![]);
            for i in 0..n {
                hd.reset();
                sd.reset();
                hd.process(&hard[32 * i..32 * i + 32], &mut h);
                sd.process(&soft[32 * i..32 * i + 32], &mut s);
            }
            let (ph, ps) = (h.len(), s.len());
            within_sampling_error(ph, n, binomial_32(k, q((2.0 / n0).sqrt())));
            hd.reset();
            sd.reset();
            h.clear();
            s.clear();
            hd.process(&hard[32 * n..], &mut h);
            sd.process(&soft[32 * n..], &mut s);
            let windows = background - 31;
            eprintln!(
                "Eb/N0={db} dB, k={k}, t={t}, detections {ph}/{n} hard {ps}/{n} soft, false alarms {}/{} hard {}/{} soft",
                h.len(),
                windows,
                s.len(),
                windows
            );
            within_sampling_error(h.len(), windows, binomial_32(k, 0.5));
            if db <= -3.0 {
                assert!(ps > ph, "seed {SEED:#x}");
            }
            if !cfg!(debug_assertions) {
                assert!(s.len() <= h.len(), "seed {SEED:#x}");
            }
        }
    }
    Ok(())
}

#[test]
fn sync_long_marker_false_alarms() -> Result<(), ConfigError> {
    let mut rng = Source(SEED);
    let mut rx = SyncDetector::new(&[SyncWord::new(0xb69c_d80f_1acf_fc1d, 64)?], 6, true)?;
    let mut hits = vec![];
    for _ in 0..if cfg!(debug_assertions) { 10 } else { 1000 } {
        let data: Vec<_> = (0..10000).map(|_| u8::from(rng.uniform() >= 0.5)).collect();
        rx.process(&data, &mut hits);
    }
    assert!(hits.is_empty(), "{hits:?}, seed {SEED:#x}");
    Ok(())
}

#[test]
fn hdlc_after_viterbi_on_noisy_bpsk() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::{
        fec::{ConvCode, Viterbi},
        frame::{Hdlc, Reception},
    };
    let mut h = Hdlc::new(1, 128)?;
    let mut framed = vec![];
    let mut rng = Source(SEED);
    let mut packets = vec![];
    for _ in 0..16 {
        let payload: Vec<_> = (0..64).map(|_| (256.0 * rng.uniform()) as u8).collect();
        h.encode(&payload, &mut framed)?;
        packets.push(payload);
    }
    let code = ConvCode::ccsds();
    let mut encoder = code.encoder();
    let mut wire = vec![];
    encoder.process(&framed, &mut wire);
    encoder.terminate(&mut wire);
    let n0 = wire.len() as f64 / framed.len() as f64 / 10f64.powf(0.55);
    let link = LinearDemod::builder()
        .preset(Linear::Bpsk)
        .sample_rate(SampleRate::new(48_000)?)
        .noise_variance(n0 as f32);
    let labels: Vec<_> = wire.iter().copied().map(u16::from).collect();
    let mut iq = vec![];
    link.modulator()?.process(&labels, &mut iq);
    rng.add_noise(&mut iq, n0);
    let mut demod = link.build()?;
    let mut decoder = Viterbi::new(&code, 56)?;
    let (mut llr, mut decoded, mut frames) = (vec![], vec![], vec![]);
    let mut raw_errors = 0;
    let mut received = 0;
    for chunk in iq.chunks(97) {
        llr.clear();
        decoded.clear();
        demod.process(chunk, &mut llr);
        for &l in &llr {
            raw_errors += usize::from(u8::from(l < 0.0) != wire[received]);
            received += 1;
        }
        decoder.process(&llr, &mut decoded);
        h.set_reception(Reception {
            snr_db: demod.snr_db(),
            ..Default::default()
        });
        h.process(&decoded, &mut frames);
    }
    decoded.clear();
    decoder.finish_terminated(&mut decoded)?;
    h.process(&decoded, &mut frames);
    h.finish()?;
    eprintln!(
        "5.5 dB, {raw_errors}/{received} raw errors before Viterbi, {} frames",
        frames.len()
    );
    assert_eq!(received, wire.len());
    assert!(raw_errors > 0);
    assert_eq!(frames.len(), packets.len(), "seed {SEED:#x}");
    for (frame, packet) in frames.iter().zip(packets) {
        assert!(frame.crc_ok && frame.meta.reception.snr_db.is_some());
        assert_eq!(frame.bytes, packet);
    }
    Ok(())
}
