//! Independent vectors from The 1090 MHz Riddle, chapters 2, 3 and 5.
use modlib::frame::{Frame, FrameMeta};
use modlib_protocols::{
    Message, ProtoError,
    adsb::{AdsbMessage, Payload},
};
fn raw(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}
#[test]
fn aircraft_identification() -> Result<(), Box<dyn std::error::Error>> {
    let wire = raw("8D4840D6202CC371C32CE0576098");
    let msg = AdsbMessage::parse(&wire)?;
    assert_eq!(msg.icao, 0x4840d6);
    assert_eq!(
        msg.payload,
        Payload::Identification {
            type_code: 4,
            category: 0,
            callsign: "KLM1023".into()
        }
    );
    assert_eq!(msg.encode()?.as_slice(), wire);
    assert!(msg.summary().contains("KLM1023"));
    for (bits, status) in [(88, Some(true)), (112, None)] {
        let mut frame =
            Frame::from_slice(&wire[..bits / 8], bits, status, FrameMeta::default())?.into_owned();
        assert_eq!(AdsbMessage::decode(&frame)?, msg);
        frame.bytes[0] ^= 1;
        frame.crc_checked = true;
        frame.crc_ok = false;
        assert_eq!(AdsbMessage::decode(&frame), Err(ProtoError::Integrity));
    }
    Ok(())
}

use modlib_protocols::adsb::{AirbornePosition, Altitude};
#[test]
fn pressure_altitude_and_cpr_fields() -> Result<(), ProtoError> {
    for (hex, odd, lat, lon) in [
        ("8D40621D58C382D690C8AC2863A7", false, 93000, 51372),
        ("8D40621D58C386435CC412692AD6", true, 74158, 50194),
    ] {
        let wire = raw(hex);
        let msg = AdsbMessage::parse(&wire)?;
        let Payload::Airborne(p) = msg.payload else {
            return Err(ProtoError::Field("type"));
        };
        assert_eq!((p.odd, p.lat_cpr, p.lon_cpr), (odd, lat, lon));
        assert_eq!(p.altitude(), Altitude::Feet(38000));
        assert_eq!(msg.encode()?.as_slice(), wire);
        assert!(msg.summary().contains("38000"));
    }
    let p = AirbornePosition::from_degrees(52.2572021484375, 3.91937255859375, 38000, false)?;
    assert_eq!((p.lat_cpr, p.lon_cpr), (93000, 51372));
    Ok(())
}

use std::time::Duration;
#[test]
fn global_position_and_stale_pairs() -> Result<(), ProtoError> {
    let even = AdsbMessage::parse(&raw("8D40621D58C382D690C8AC2863A7"))?;
    let mut odd = AdsbMessage::parse(&raw("8D40621D58C386435CC412692AD6"))?;
    let at = even.location(&odd, Duration::from_secs(10))?;
    assert!((at.latitude - 52.2572021484375).abs() < 1e-8);
    assert!((at.longitude - 3.91937255859375).abs() < 1e-8);
    assert!(even.location(&odd, Duration::from_millis(10001)).is_err());
    assert!(even.location(&even, Duration::ZERO).is_err());
    odd.icao += 1;
    assert!(even.location(&odd, Duration::ZERO).is_err());
    Ok(())
}

#[test]
fn both_hemispheres_and_recent_grids() -> Result<(), ProtoError> {
    for (lat, lon) in [(-35.25, -120.1), (48.25, 2.4), (0.0, 179.5), (-15.2, 165.1)] {
        let msg = |odd| -> Result<_, ProtoError> {
            Ok(AdsbMessage {
                icao: 42,
                capability: 5,
                payload: Payload::Airborne(AirbornePosition::from_degrees(lat, lon, 5000, odd)?),
            })
        };
        for odd in [false, true] {
            let p = msg(odd)?.location(&msg(!odd)?, Duration::from_secs(2))?;
            assert!((p.latitude - lat).abs() < 0.00005 && (p.longitude - lon).abs() < 0.00005);
        }
    }
    Ok(())
}

use modlib::{Block, Complex32};
use modlib_protocols::adsb::AdsbReceiver;
#[test]
fn ppm_bursts_preamble_and_repair() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8D4840D6202CC371C32CE0576098"))?;
    let mut iq = vec![Complex32::default(); 247];
    msg.synthesize(&mut iq)?;
    assert_eq!(iq.len(), 487);
    for i in [0, 2, 7, 9, 16, 19] {
        assert_eq!(iq[247 + i].re, 1.0);
    }
    msg.synthesize(&mut iq)?;
    iq.swap(487 + 16 + 42, 487 + 16 + 43);
    for (i, z) in iq.iter_mut().enumerate() {
        *z = *z * Complex32::new(0.3, 0.8) + Complex32::new(0.02 * (i as f32).sin(), -0.01);
    }
    let mut rx = AdsbReceiver::new(false);
    let mut out = vec![];
    rx.process(&iq, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(rx.rejected(), 1);
    let mut rx = AdsbReceiver::new(true);
    for n in [1, 37, 240, 1000] {
        rx.reset();
        out.clear();
        for part in iq.chunks(n) {
            rx.process(part, &mut out);
        }
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].start, out[1].start), (247, 487));
        assert_eq!((out[0].errors_fixed, out[1].errors_fixed), (0, 1));
        assert!(out.iter().all(|b| b.message == msg));
    }
    Ok(())
}

#[test]
fn burst_wraps_at_every_preamble_sample() -> Result<(), ProtoError> {
    let msg = AdsbMessage {
        icao: 0xabcdef,
        capability: 5,
        payload: Payload::Other([0xf8, 1, 2, 3, 4, 5, 6]),
    };
    assert!(msg.summary().contains("TC 31"));
    assert_eq!(AdsbMessage::parse(&msg.encode()?)?, msg);
    assert!(msg.location(&msg, Duration::ZERO).is_err());
    let mut broken = msg.encode()?;
    broken[8] ^= 0x40;
    assert_eq!(AdsbMessage::parse(&broken), Err(ProtoError::Integrity));
    let mut rx = AdsbReceiver::new(false);
    let mut samples = vec![];
    msg.synthesize(&mut samples)?;
    for prefix in 223..=240 {
        rx.reset();
        let mut hits = vec![];
        rx.process(&vec![Complex32::default(); prefix], &mut hits);
        rx.process(&samples[..239], &mut hits);
        assert!(hits.is_empty());
        rx.process(&samples[239..], &mut hits);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].start, prefix as u64);
        assert_eq!(hits[0].message, msg);
    }
    Ok(())
}

#[test]
fn fractional_pulses_do_not_require_crc_repair() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8D40621D58C382D690C8AC2863A7"))?;
    let mut original = vec![];
    msg.synthesize(&mut original)?;
    let mut rx = AdsbReceiver::new(false);
    for shift in [0.1, 0.37, 0.5, 0.65, 0.89] {
        let mut iq = vec![Complex32::default(); 37];
        let mut prev = Complex32::default();
        for &z in &original {
            iq.push((prev * shift + z * (1. - shift)) * Complex32::new(-0.2, 0.7));
            prev = z;
        }
        iq.extend([prev * shift, Complex32::default()]);
        let mut hits = vec![];
        for part in iq.chunks(17) {
            rx.process(part, &mut hits);
        }
        assert_eq!(hits.len(), 1, "{shift}");
        assert_eq!(hits[0].start, 37 + u64::from(shift > 0.5));
        assert_eq!(hits[0].message, msg);
        assert_eq!(hits[0].errors_fixed, 0);
        rx.reset();
        hits.clear();
        iq[100].im = f32::NAN;
        rx.process(&iq, &mut hits);
        assert!(hits.is_empty());
        rx.reset();
    }
    Ok(())
}

#[test]
fn coherent_pulses_tolerate_quadrature_noise_but_still_require_parity() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8D4840D6202CC371C32CE0576098"))?;
    let mut iq = vec![];
    msg.synthesize(&mut iq)?;
    // A noise peak in a quiet gap, then a strong quadrature disturbance
    // in the empty half of a data bit. Magnitude decisions alone fail.
    iq[5].im = 0.75;
    iq[17].im = 1.1;
    let mut rx = AdsbReceiver::new(false);
    let mut out = vec![];
    rx.process(&iq, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].message, msg);
    assert_eq!(out[0].errors_fixed, 0);
    iq.swap(90, 91);
    rx.process(&iq, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(rx.rejected(), 1);
    Ok(())
}

#[test]
fn coherent_receiver_estimates_interference_from_neighboring_bits() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8D4840D6202CC371C32CE0576098"))?;
    let mut iq = vec![];
    msg.synthesize(&mut iq)?;
    // Symmetric leakage between PPM differences. A disturbance in a
    // run of identical bits reverses one otherwise reliable decision.
    let mut signs = [0.; 116];
    for (i, pair) in iq[16..].chunks_exact(2).enumerate() {
        signs[i + 2] = pair[0].re - pair[1].re;
    }
    for (i, pair) in iq[16..].chunks_exact_mut(2).enumerate() {
        let k = i + 2;
        let mut d =
            signs[k] - 0.24 * (signs[k - 1] + signs[k + 1]) - 0.12 * (signs[k - 2] + signs[k + 2]);
        if i == 38 {
            d -= 0.33 * signs[k];
            assert!(d * signs[k] < 0.);
        }
        pair[0].re = (1. + d) * 0.5;
        pair[1].re = (1. - d) * 0.5;
    }
    let mut rx = AdsbReceiver::new(false);
    let mut hits = vec![];
    for part in iq.chunks(19) {
        rx.process(part, &mut hits);
    }
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message, msg);
    assert_eq!(hits[0].errors_fixed, 0);
    rx.reset();
    iq.swap(16, 17);
    rx.process(&iq, &mut hits);
    assert_eq!(hits.len(), 1);
    Ok(())
}

#[test]
fn noisy_coherent_marker_needs_valid_data_and_parity() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8D40621D58C382D690C8AC2863A7"))?;
    let mut iq = vec![Complex32::default(); 11];
    msg.synthesize(&mut iq)?;
    // A quadrature peak in the last gap defeats the energy-only gate.
    iq[11 + 12].im = 0.95;
    for z in &mut iq {
        *z *= Complex32::new(-0.02, 0.03);
    }
    let mut hits = vec![];
    let mut rx = AdsbReceiver::new(false);
    for chunk in iq.chunks(7) {
        rx.process(chunk, &mut hits);
    }
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].start, 11);
    assert_eq!(hits[0].message, msg);
    assert_eq!(hits[0].errors_fixed, 0);
    for bit in [0, 4, 36, 111] {
        let mut altered = iq.clone();
        let i = 11 + 16 + 2 * bit;
        altered.swap(i, i + 1);
        altered.extend([Complex32::default(); 10]);
        rx.reset();
        rx.process(&altered, &mut hits);
        assert_eq!(hits.len(), 1, "damaged bit {bit}");
    }
    Ok(())
}

#[test]
fn fractional_timing_must_not_hide_a_damaged_pulse() -> Result<(), ProtoError> {
    let msg = AdsbMessage::parse(&raw("8DABCDD358C386435CC4123EF559"))?;
    let mut original = vec![];
    msg.synthesize(&mut original)?;
    let mut damaged = original.clone();
    damaged.swap(196, 197);
    // A quarter-sample sinc delay makes the integer-grid decisions
    // accidentally match *every* bit of the original valid message.
    let mut input = vec![Complex32::default(); 17];
    for n in 0..damaged.len() {
        let value = damaged
            .iter()
            .enumerate()
            .map(|(i, z)| {
                let t = std::f64::consts::PI * (n as f64 - i as f64 - 0.25);
                f64::from(z.re) * t.sin() / t
            })
            .sum::<f64>();
        input.push(Complex32::new(value as f32, 0.));
    }
    for (pair, ideal) in input[33..]
        .chunks_exact(2)
        .zip(original[16..].chunks_exact(2))
    {
        assert_eq!(
            pair[0].norm_sqr() > pair[1].norm_sqr(),
            ideal[0].re > ideal[1].re
        );
    }
    input.extend([Complex32::default(); 16]);
    let mut hits = vec![];
    let mut rx = AdsbReceiver::new(false);
    for chunk in input.chunks(13) {
        rx.process(chunk, &mut hits);
    }
    assert!(hits.is_empty());
    Ok(())
}

#[test]
fn band_limited_burst_off_center_with_a_large_lo_spur() -> Result<(), Box<dyn std::error::Error>> {
    use modlib::{
        SampleRate,
        dsp::{Nco, OffsetChannel},
    };
    let msg = AdsbMessage::parse(&raw("8D40621D58C386435CC412692AD6"))?;
    let mut burst = vec![Complex32::default(); 37];
    msg.synthesize(&mut burst)?;
    burst.extend([Complex32::default(); 40]);
    let input = SampleRate::new(4_607_999)?;
    let mut channel = OffsetChannel::pluto(input, SampleRate::new(2_000_000)?)?;
    let mut rx = AdsbReceiver::new(false);
    for fraction in [0., 0.25, 0.4, 0.5, 0.6, 0.75] {
        let mut carrier = Nco::new(input, f64::from(channel.offset_hz()))?;
        let mut samples = vec![];
        for i in 0..700 {
            let time = (i as f64 * 2e6 / f64::from(input.hz())) - fraction;
            samples.push(
                burst[time.round() as usize] * carrier.next_sample() + Complex32::new(4.5, 0.75),
            );
        }
        let mut iq = vec![];
        for part in samples.chunks(31) {
            channel.process(part, &mut iq);
        }
        channel.finish(&mut iq);
        let mut hits = vec![];
        for part in iq.chunks(17) {
            rx.process(part, &mut hits);
        }
        assert_eq!(hits.len(), 1, "{fraction}");
        assert_eq!(hits[0].message, msg);
        assert!(hits[0].start.abs_diff(37) <= 1);
        assert_eq!(hits[0].errors_fixed, 0);
        rx.reset();
    }
    Ok(())
}
