//! Cyclic-prefix links over multipath.
use modlib::{Block, Complex32, ConfigError, SampleRate, digital::*};

#[test]
fn frequency_selective_channel_and_pilot_interpolation() -> Result<(), ConfigError> {
    for pilots in [vec![], vec![3], (0..64).step_by(4).collect()] {
        let plan = Ofdm::new(64, 12, &pilots, Constellation::qam(16)?)?;
        let (mut tx, mut rx) = plan.link(SampleRate::new(192000)?, 0.1)?;
        let labels: Vec<_> = (0..plan.payload() * 10)
            .map(|i| ((i * 73 + 3) % 16) as u16)
            .collect();
        let mut x = Vec::new();
        tx.process(&labels, &mut x);
        if !pilots.is_empty() {
            for k in (0..x.len()).rev() {
                let echo = if k >= 2 && pilots.len() > 1 {
                    x[k - 2] * 0.22
                } else {
                    Complex32::default()
                };
                x[k] = x[k] * Complex32::new(0.4, -0.65) + echo;
            }
        }
        let mut y = Vec::new();
        for part in x.chunks(19) {
            rx.process(part, &mut y);
        }
        let got: Vec<_> = y
            .chunks_exact(4)
            .map(|word| {
                word.iter()
                    .fold(0u16, |v, &llr| 2 * v + u16::from(llr < 0.0))
            })
            .collect();
        assert_eq!(got, labels);
    }
    Ok(())
}

#[test]
fn acquisition_recovers_burst_start_and_cfo() -> Result<(), ConfigError> {
    let plan = Ofdm::new(64, 16, &[0, 16, 32, 48], Constellation::qam(4)?)?;
    let fs = SampleRate::new(64000)?;
    let (mut tx, mut rx) = plan.link(fs, 1.0)?;
    let data: Vec<_> = (0..60).map(|k| ((k * 13 + k / 5) % 4) as u16).collect();
    let mut x = vec![Complex32::default(); 19];
    tx.process(&data, &mut x);
    for (n, z) in x.iter_mut().enumerate() {
        *z *= Complex32::from_polar(1.0, 0.012 * n as f32);
    }
    let (start, cfo) = plan.synchronize(&x, 0.9).expect("prefix");
    assert_eq!(start, 19);
    assert!((cfo - 0.012).abs() < 1e-6);
    let mut corrected = Vec::new();
    modlib::dsp::Mixer::new(fs, cfo * 64000.0 / std::f64::consts::TAU)?.process(&x, &mut corrected);
    let mut y = Vec::new();
    rx.process(&corrected[start..], &mut y);
    for (&label, pair) in data.iter().zip(y.chunks_exact(2)) {
        assert_eq!(
            label,
            2 * u16::from(pair[0] < 0.0) + u16::from(pair[1] < 0.0)
        );
    }
    let mut train = x[..19].to_vec();
    train.extend_from_slice(&x[19..51]);
    train.extend_from_slice(&x[19..51]);
    assert_eq!(
        Ofdm::training_sync(&train, 32, 0.9).expect("preamble").0,
        19
    );
    Ok(())
}

#[test]
fn acquisition_recovers_after_corrupted_samples() {
    let bad = Complex32::new(f32::NAN, f32::INFINITY);
    let known = [Complex32::new(1.0, 0.0), Complex32::new(0.0, 1.0)];
    let mut capture = vec![bad];
    capture.extend(known);
    capture.extend(known);
    assert_eq!(Ofdm::training_sync(&capture, 2, 0.9), Some((1, 0.0)));
    capture[3] = bad;
    assert_eq!(Ofdm::training_sync(&capture, 2, 0.9), None);
}
