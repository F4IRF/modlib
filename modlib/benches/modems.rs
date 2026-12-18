//! Receiver throughput on deterministic signals with reusable buffers.
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use modlib::{Block, Complex32, Hz, SampleRate, analog::Analog, digital::*};
use std::hint::black_box;

fn measure<T: Block, R: Block<In = T::Out>>(
    c: &mut Criterion,
    name: &str,
    (mut tx, mut rx): (T, R),
    data: &[T::In],
) where
    T::Out: Copy,
{
    let mut input = Vec::new();
    tx.process(data, &mut input);
    let mut out = Vec::new();
    rx.process(&input, &mut out);
    let mut group = c.benchmark_group(name);
    group.throughput(Throughput::Elements(input.len() as u64));
    group.bench_function("receive", |b| {
        b.iter(|| {
            out.clear();
            rx.process(black_box(&input), &mut out);
            black_box(&out);
        })
    });
    group.finish();
}

fn receivers(c: &mut Criterion) {
    let rate = SampleRate::new(240_000).expect("constant");
    let audio: Vec<_> = (0..4096).map(|k| 0.2 * (k as f32 * 0.05).sin()).collect();
    for (name, mode) in [
        (
            "am",
            Analog::Am {
                depth: 0.7,
                synchronous: false,
            },
        ),
        (
            "sync-am",
            Analog::Am {
                depth: 0.7,
                synchronous: true,
            },
        ),
        ("dsb", Analog::Dsb),
        ("usb", Analog::Usb(0.0)),
        ("lsb", Analog::Lsb(0.0)),
        (
            "cw",
            Analog::Cw {
                pitch: 750.0,
                cutoff: 1000.0,
            },
        ),
        ("pm", Analog::Pm(1.0)),
        ("nbfm", Analog::nbfm()),
        ("wbfm", Analog::wbfm(50e-6)),
    ] {
        measure(c, name, mode.link(rate).expect("analog"), &audio);
    }
    let labels: Vec<_> = (0..1024).map(|i| ((i * 73 + i / 5) % 256) as u16).collect();
    let binary: Vec<_> = labels.iter().map(|x| x % 2).collect();
    for (name, mode) in [
        ("bpsk", Linear::Bpsk),
        ("qpsk", Linear::Qpsk),
        ("oqpsk", Linear::Oqpsk),
        ("pi4-dqpsk", Linear::Pi4Dqpsk),
        ("8psk", Linear::Psk(8)),
        ("16qam", Linear::Qam(16)),
        ("64qam", Linear::Qam(64)),
        ("256qam", Linear::Qam(256)),
        (
            "16apsk",
            Linear::Custom(Constellation::apsk(&[(4, 1.0, 0.0), (12, 2.7, 0.0)]).expect("rings")),
        ),
    ] {
        let mask = (1u16 << mode.constellation().expect("map").bits()) - 1;
        let data: Vec<_> = labels.iter().map(|x| x & mask).collect();
        let link = LinearDemod::builder()
            .preset(mode)
            .sample_rate(rate)
            .symbol_rate(Hz(60000.0));
        measure(
            c,
            name,
            (link.modulator().expect("tx"), link.build().expect("rx")),
            &data,
        );
    }
    for (name, mode) in [
        ("ook", Pulse::Ook),
        ("ask", Pulse::Ask(4)),
        ("ppm", Pulse::Ppm(2)),
        ("pwm", Pulse::Pwm { short: 2, long: 6 }),
    ] {
        measure(c, name, mode.link(rate, 8).expect("pulse"), &binary);
    }
    for (name, mode) in [
        ("msk", Cpfsk::msk()),
        ("gmsk", Cpfsk::msk().gaussian(0.3)),
        ("gfsk", Cpfsk::new(2, 0.7).gaussian(0.5)),
        ("4fsk", Cpfsk::new(4, 0.25)),
    ] {
        measure(c, name, mode.link(rate, 8).expect("FSK"), &binary);
    }
    measure(
        c,
        "coherent-msk",
        Cpfsk::msk().coherent_msk(rate, 8).expect("MSK"),
        &binary,
    );
    measure(
        c,
        "afsk",
        Afsk::BELL_202
            .link(SampleRate::new(48000).expect("rate"), 40)
            .expect("audio"),
        &binary,
    );
    let code = [1, -1, 1, 1, -1, 1, -1];
    let spread = (
        DsssSpreader::new(&code).expect("code"),
        DsssDespreader::new(rate, &code).expect("code"),
    );
    measure(c, "dsss", spread, &[Complex32::new(1.0, 0.0); 1024]);
    #[cfg(feature = "fft")]
    {
        let map = Constellation::qam(256).expect("map");
        let plan = Ofdm::new(64, 8, &[0, 16, 32, 48], map).expect("plan");
        measure(
            c,
            "ofdm",
            plan.link(rate, 0.1).expect("OFDM"),
            &labels[..960],
        );
        measure(
            c,
            "css",
            (
                CssMod::new(8).expect("tx"),
                CssDemod::new(rate, 8).expect("rx"),
            ),
            &labels[..32],
        );
        let tx = Cpfsk::new(8, 1.0).link(rate, 16).expect("FSK").0;
        measure(
            c,
            "mfsk",
            (tx, MfskDemod::new(rate, 16, 8).expect("rx")),
            &binary,
        );
    }
}

criterion_group!(benches, receivers);
criterion_main!(benches);
