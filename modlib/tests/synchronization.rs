//! Acquisition tests against independent clocks.
use modlib::{ConfigError, sync::*};

#[test]
fn phase_loop_tracks_a_frequency_step() -> Result<(), ConfigError> {
    let mut pll = Pll::new(0.025, 0.707)?;
    let mut phase = 1.5_f64;
    for n in 0..4000 {
        let omega = if n < 2000 { 0.037 } else { -0.03 };
        let error = phase - pll.phase();
        pll.update(error);
        phase += omega;
        if n % 2000 > 500 {
            assert!(error.sin().abs() < 1e-5);
            assert!((omega - pll.frequency()).abs() < 1e-5);
        }
    }
    Ok(())
}

#[test]
fn costas_and_decision_directed_acquisition() -> Result<(), ConfigError> {
    use modlib::{Complex32, digital::Constellation};
    for (n, phase) in [(2, 0.0), (4, std::f64::consts::FRAC_PI_4), (8, 0.0)] {
        let map = Constellation::psk(n, phase)?;
        let detector = match n {
            2 => Detector::Costas2,
            4 => Detector::Costas4,
            _ => Detector::Decision(map.clone()),
        };
        let signal: Vec<_> = (0..2000)
            .map(|i| {
                let angle = 0.25 - 0.017 * f64::from(i);
                let z = map.point(i % n as u16).expect("symbol");
                z * Complex32::new(angle.cos() as f32, angle.sin() as f32)
            })
            .collect();
        let coarse = CarrierRecovery::estimate_psk(&signal, n as u32).expect("estimate");
        assert!((coarse + 0.017).abs() < 1e-6);
        let mut rx = CarrierRecovery::new(detector, 0.04)?;
        for (i, &z) in signal.iter().enumerate() {
            let y = rx.correct(z);
            if i >= 250 {
                assert!((y - map.point((i % n) as u16).expect("symbol")).norm() < 1e-5);
            }
        }
        assert!((rx.frequency() + 0.017).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn timing_tracks_both_directions_of_clock_drift() -> Result<(), ConfigError> {
    use modlib::Complex32;
    for method in [
        TimingDetector::Gardner,
        TimingDetector::MuellerMuller,
        TimingDetector::EarlyLate,
    ] {
        for ppm in [-100.0, 100.0] {
            let period = 4.0 * (1.0 + ppm * 1e-6);
            let mut clock = TimingRecovery::new(4.0, method, 0.01)?;
            let mut k = 0;
            // Unequally spaced transitions give M&M a nonzero timing gradient.
            let pattern = [1.0, 1.0, -1.0, 1.0, -1.0, -1.0, -1.0];
            for n in 0..80000 {
                let t = (f64::from(n) - 0.6) / period;
                let i = t.floor().rem_euclid(7.0) as usize;
                let a = pattern[i];
                let b = pattern[(i + 1) % 7];
                let sample = a + (b - a) * (t - t.floor());
                if let Some(y) = clock.update(Complex32::new(sample as f32, 0.0)) {
                    if k > 500 {
                        assert!(y.re * pattern[k % 7] as f32 > 0.70, "{method:?} {k} {y}");
                    }
                    k += 1;
                }
            }
            assert!((clock.period() - period).abs() < 0.004);
        }
    }
    Ok(())
}
