//! Signed low-IF reception and streaming filter delay.
use modlib::{
    Block, Complex32, ConfigError, SampleRate,
    dsp::{Nco, OffsetChannel},
};

#[test]
fn tuning_accounts_for_the_whole_channel() -> Result<(), ConfigError> {
    let fs = SampleRate::new(4_607_999)?;
    for hz in [48_000, 76_800, 228_000] {
        let narrow = OffsetChannel::pluto(fs, SampleRate::new(hz)?)?;
        assert_eq!(narrow.offset_hz(), 288_000);
        assert_eq!(narrow.lo_hz(100_000_000)?, 99_712_000);
        assert!(narrow.lo_hz(288_000).is_err());
    }
    let rate = SampleRate::new(2_000_000)?;
    let wide = OffsetChannel::pluto(fs, rate)?;
    assert_eq!(wide.offset_hz(), 1_152_000);
    assert_eq!(wide.lo_hz(1_090_000_000)?, 1_088_848_000);
    let inverse = OffsetChannel::new(fs, rate, -1_152_000)?;
    assert_eq!(inverse.lo_hz(1_090_000_000)?, 1_091_152_000);
    assert!(inverse.lo_hz(u64::MAX).is_err());
    for hz in [0, 288_000, -1_099_999, 1_304_000, i32::MIN] {
        assert!(OffsetChannel::new(fs, rate, hz).is_err());
    }
    assert!(OffsetChannel::pluto(rate, rate).is_err());
    Ok(())
}

#[test]
fn off_center_tone_survives_strong_lo_and_irregular_reads() -> Result<(), ConfigError> {
    let fs = SampleRate::new(4_607_999)?;
    let output = SampleRate::new(228_000)?;
    for hz in [288_000, -288_000] {
        let mut channel = OffsetChannel::new(fs, output, hz)?;
        let mut carrier = Nco::new(fs, f64::from(hz) + 19_000.)?;
        let mut spur = Nco::new(fs, -1000.)?;
        let iq: Vec<_> = (0..100_001)
            .map(|_| carrier.next_sample() + spur.next_sample() * 5. + Complex32::new(9., 7.))
            .collect();
        let mut y = vec![];
        for part in iq.chunks(31) {
            channel.process(part, &mut y);
        }
        channel.finish(&mut y);
        channel.finish(&mut y);
        assert_eq!(
            y.len(),
            (iq.len() as u64 * 228_000).div_ceil(4_607_999) as usize
        );
        let mut reference = Nco::new(output, 19_000.)?;
        for (i, &v) in y.iter().enumerate() {
            let ideal = reference.next_sample();
            if i > 50 && i + 50 < y.len() {
                assert!((v - ideal).norm() < 0.05, "{i} {v} {ideal}");
            }
        }
        let mut copy = vec![];
        channel.process(&iq[..13], &mut copy);
        channel.reset();
        channel.process(&iq, &mut copy);
        channel.finish(&mut copy);
        assert_eq!(copy, y);
        for n in [0, 1, 21, channel.delay(), channel.delay() + 1] {
            copy.clear();
            channel.process(&iq[..n], &mut copy);
            channel.finish(&mut copy);
            assert_eq!(copy.len(), (n * 228_000).div_ceil(4_607_999));
        }
    }
    Ok(())
}

#[test]
fn wideband_pluto_capture_keeps_narrow_channels_and_timing() -> Result<(), ConfigError> {
    for (rate, width) in [
        (30_720_000, 48_000),
        (30_720_000, 76_800),
        (30_719_999, 48_000),
        (61_440_000, 48_000),
    ] {
        let input = SampleRate::new(rate)?;
        let output = SampleRate::new(width)?;
        let mut channel = OffsetChannel::pluto(input, output)?;
        let hz = f64::from(channel.offset_hz());
        assert_eq!(hz, (f64::from(rate) / 16.).round());
        let mut tone = Nco::new(input, hz + 1_200.)?;
        let mut image = Nco::new(input, hz + f64::from(width) + 1_200.)?;
        let n = 2 * channel.delay() + 14_351;
        let mut out = vec![];
        for j in (0..n).step_by(4093) {
            let block: Vec<_> = (0..4093.min(n - j))
                .map(|_| tone.next_sample() + image.next_sample() * 3. + Complex32::new(4., 1.))
                .collect();
            channel.process(&block, &mut out);
        }
        channel.finish(&mut out);
        assert_eq!(
            out.len() as u64,
            (n as u64 * u64::from(width)).div_ceil(u64::from(rate))
        );
        let mut reference = Nco::new(output, 1200.)?;
        assert!(out.len() > 84);
        for (i, &v) in out.iter().enumerate() {
            let ideal = reference.next_sample();
            if i >= 42 && i + 42 < out.len() {
                assert!(
                    (v - ideal).norm() < 0.06,
                    "{rate} -> {width}, {i} {v} {ideal}"
                );
            }
        }
    }
    let narrow = SampleRate::new(48_000)?;
    assert!(OffsetChannel::pluto(SampleRate::new(2048 * 48_000 + 1)?, narrow).is_err());
    Ok(())
}
