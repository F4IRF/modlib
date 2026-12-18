//! Constellation geometry and waveform checks.
use modlib::{ConfigError, digital::*};

fn verify_map(map: &Constellation) {
    let mut energy = 0.0;
    for label in 0..1 << map.bits() {
        let point = map.point(label).expect("valid label");
        energy += point.norm_sqr();
        assert_eq!(map.decide(point), Some(label));
        let mut llr = Vec::new();
        map.llr(point, 0.1, &mut llr).expect("variance");
        assert_eq!(llr.len(), map.bits());
        assert_eq!(
            llr.iter().fold(0u16, |v, &b| v * 2 + u16::from(b < 0.0)),
            label
        );
    }
    assert!((energy / (1 << map.bits()) as f32 - 1.0).abs() < 2e-5);
}

#[test]
fn gray_psk_labels_and_soft_decisions() -> Result<(), ConfigError> {
    for n in [2, 4, 8, 16] {
        let map = Constellation::psk(n, 0.0)?;
        verify_map(&map);
        let mut prev = 0u16;
        for i in 1..=n {
            let z = modlib::Complex32::from_polar(1.0, std::f32::consts::TAU * i as f32 / n as f32);
            let label = map.decide(z).expect("finite");
            assert_eq!((label ^ prev).count_ones(), 1);
            prev = label;
        }
    }
    Ok(())
}

#[test]
fn square_qam_grids() -> Result<(), ConfigError> {
    for n in [4, 16, 64, 256, 1024] {
        verify_map(&Constellation::qam(n)?);
    }
    let point = Constellation::qam(16)?.point(0b1011).expect("label");
    assert!((point.re / point.im - 3.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn configurable_apsk_rings() -> Result<(), ConfigError> {
    let rings = [
        (4, 1.0, std::f32::consts::FRAC_PI_4),
        (12, 2.7, 0.26),
        (16, 4.0, 0.0),
    ];
    for n in [2, 3] {
        verify_map(&Constellation::apsk(&rings[..n])?);
    }
    Ok(())
}

use modlib::{Block, Hz, SampleRate};

fn roundtrip(preset: Linear) -> Result<(), ConfigError> {
    let bits = preset.constellation()?.bits();
    let link = LinearDemod::builder()
        .preset(preset)
        .sample_rate(SampleRate::new(48000)?)
        .symbol_rate(Hz(12000.0))
        .span(20);
    let mut tx = link.modulator()?;
    let mut rx = link.build()?;
    let labels: Vec<u16> = (0..1000)
        .map(|k| (k * 71 + 13) % (1 << bits))
        .map(|k| k as u16)
        .collect();
    let mut iq = Vec::new();
    tx.process(&labels, &mut iq);
    tx.drain(&mut iq);
    let mut out = Vec::new();
    for chunk in iq.chunks(37) {
        rx.process(chunk, &mut out);
    }
    assert_eq!(out.len(), bits * labels.len());
    for (word, &label) in out.chunks_exact(bits).zip(&labels) {
        assert_eq!(
            word.iter().fold(0u16, |v, &b| v * 2 + u16::from(b < 0.0)),
            label
        );
    }
    assert!(rx.locked());
    assert!(rx.evm_db().expect("lock") < -32.0);
    rx.reset();
    assert!(rx.evm_db().is_none());
    Ok(())
}

#[test]
fn pulse_shaped_loopbacks() -> Result<(), ConfigError> {
    for preset in [
        Linear::Bpsk,
        Linear::Qpsk,
        Linear::Psk(8),
        Linear::Qam(16),
        Linear::Qam(64),
        Linear::Qam(256),
        Linear::Custom(Constellation::apsk(&[(4, 1.0, 0.0), (12, 2.7, 0.0)])?),
    ] {
        roundtrip(preset)?;
    }
    Ok(())
}

#[test]
fn staggered_quadrature() -> Result<(), ConfigError> {
    let link = LinearDemod::builder()
        .preset(Linear::Oqpsk)
        .sample_rate(SampleRate::new(48000)?)
        .symbol_rate(Hz(12000.0));
    let mut x = Vec::new();
    link.modulator()?.process(&[0], &mut x);
    assert_eq!(x[0].im, 0.0);
    assert_eq!(x[1].im, 0.0);
    assert_eq!(x[2].im, x[0].re);
    roundtrip(Linear::Oqpsk)
}

#[test]
fn differential_phase_increments() -> Result<(), ConfigError> {
    for preset in [
        Linear::Dpsk(2),
        Linear::Dpsk(4),
        Linear::Dpsk(8),
        Linear::Pi4Dqpsk,
    ] {
        roundtrip(preset)?;
    }
    let link = LinearDemod::builder()
        .preset(Linear::Pi4Dqpsk)
        .sample_rate(SampleRate::new(18000)?);
    let mut iq = Vec::new();
    link.modulator()?.process(&[0, 0, 0, 0], &mut iq);
    assert!((iq[3].re + 1.0).abs() < 1e-6);
    let mut out = Vec::new();
    for x in &mut iq {
        *x *= modlib::Complex32::from_polar(1.0, 2.1);
    }
    link.build()?.process(&iq, &mut out);
    assert!(out[2..].iter().all(|&b| b > 0.0));
    Ok(())
}

#[test]
fn direct_sequence_rejects_an_orthogonal_user() -> Result<(), ConfigError> {
    let rate = SampleRate::new(1000)?;
    let link = LinearDemod::builder()
        .sample_rate(rate)
        .preset(Linear::Qpsk);
    let mut x = Vec::new();
    link.modulator()?.process(&[0, 1, 2, 3], &mut x);
    let code = [1, 1, -1, -1, 1, 1, -1, -1];
    let mut chips = Vec::new();
    DsssSpreader::new(&code)?.process(&x, &mut chips);
    for z in &mut chips {
        *z += modlib::Complex32::new(3.0, -2.0);
    }
    let mut points = Vec::new();
    DsssDespreader::new(SampleRate::new(8000)?, &code)?.process(&chips, &mut points);
    let mut y = Vec::new();
    link.build()?.process(&points, &mut y);
    let decoded: Vec<_> = y.iter().map(|&v| u8::from(v < 0.0)).collect();
    assert_eq!(decoded, [0, 0, 0, 1, 1, 0, 1, 1]);
    Ok(())
}

#[test]
fn adaptive_equalizers_reduce_echo_energy() -> Result<(), ConfigError> {
    use modlib::Complex32;
    let map = Constellation::psk(4, std::f64::consts::FRAC_PI_4)?;
    for blind in [false, true] {
        let mut eq = if blind {
            Equalizer::cma(7, 0.15, 1.0)?
        } else {
            Equalizer::lms(7, 0.25)?
        };
        let mut prev = Complex32::default();
        let mut state = 12345u32;
        let mut error = 0.0;
        for k in 0..8000 {
            if k == 4000 && !blind {
                eq = eq.directed(map.clone());
            }
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let symbol = map.point((state >> 30) as u16).expect("label");
            let x = symbol + Complex32::new(0.25, 0.15) * prev;
            prev = symbol;
            let y = if k < 4000 && !blind {
                eq.train(x, symbol)
            } else {
                eq.filter(x)
            };
            if k >= 6000 {
                error += (symbol - y).norm_sqr();
            }
        }
        assert!(
            error / 2000.0 < 0.001,
            "blind={blind} mse={}",
            error / 2000.0
        );
    }
    Ok(())
}

#[test]
fn receiver_equalizer_restores_multipath_link() -> Result<(), ConfigError> {
    let link = LinearDemod::builder()
        .preset(Linear::Qpsk)
        .sample_rate(SampleRate::new(24000)?)
        .equalizer(Equalizer::lms(7, 0.2)?.directed(Linear::Qpsk.constellation()?));
    let mut x = Vec::new();
    let data: Vec<_> = (0..4000)
        .map(|i| (((i * 73) ^ (i / 7)) % 4) as u16)
        .collect();
    link.modulator()?.process(&data, &mut x);
    for i in (1..x.len()).rev() {
        let echo = x[i - 1] * 0.2;
        x[i] += echo;
    }
    let mut rx = link.build()?;
    let mut out = Vec::new();
    rx.process(&x, &mut out);
    assert!(rx.snr_db().expect("estimates") > 45.0);
    rx.reset();
    let mut second = Vec::new();
    rx.process(&x, &mut second);
    assert_eq!(out, second);
    Ok(())
}

#[test]
fn drain_includes_fractional_interpolator_lookahead() -> Result<(), ConfigError> {
    use modlib::{Demodulator, sync::TimingDetector};
    let rate = SampleRate::new(48000)?;
    for sps in [2, 3, 4, 8] {
        let link = LinearDemod::builder()
            .preset(Linear::Bpsk)
            .sample_rate(rate)
            .symbol_rate(Hz(48000.0 / f64::from(sps)))
            .timing(TimingDetector::Gardner, 0.0);
        let mut tx = link.modulator()?;
        let mut rx = link.build()?;
        assert_eq!(rx.sample_rate(), rate);
        let mut x = Vec::new();
        tx.process(&[0, 1, 1, 0, 1], &mut x);
        tx.drain(&mut x);
        let mut y = Vec::new();
        rx.process(&x, &mut y);
        assert_eq!(
            y.iter().map(|&v| u16::from(v < 0.0)).collect::<Vec<_>>(),
            [0, 1, 1, 0, 1]
        );
    }
    Ok(())
}
