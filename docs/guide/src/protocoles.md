# Interpreting a radio frame

Run the following command at the repository root to try the APRS chain end to end.

```sh
cargo run --locked -p modlib-protocols --example aprs
```

The program encodes a position, transmits it in memory over a 1,200 baud Bell 202 link using narrowband FM, adds noise and demodulates the signal. After NRZI decoding, HDLC verifies the FCS and strips flags. The program checks the resulting message and prints `N0CALL-7  49.05833, -72.02917  synthetic`.

## Choosing an entry point

The `modlib::proto` module contains shared functions. The `modlib-protocols` crate depends on `modlib` and contains the reference protocols. In a neighboring application, adjust paths to match the two repositories.

```toml
[dependencies]
modlib = { path = "../modlib/modlib" }
modlib-protocols = { path = "../modlib/modlib-protocols", features = ["serde", "io"] }
serde_json = "1"
```

| Available data | Entry point | Integrity check |
|---|---|---|
| Complete HDLC frame from the decoder | `Ax25Frame::decode`, `AprsMessage::decode` or `AisMessage::decode` | Requires a valid FCS |
| 14-byte ADS-B DF17 message | `AdsbMessage::parse` | Computes Mode S CRC |
| 88-bit DF17 body from the frame decoder | `AdsbMessage::decode` | Requires prior CRC verification |
| AIS AIVDM or AIVDO sentences | `AisMessage::from_nmea` | Per-fragment XOR, order and padding |
| RDS blocks from `BlockSync::rds` | `GroupDecoder::push` | Valid syndromes, offsets and consecutive positions |

The `Message` trait provides `decode` and `summary`. A frame with no integrity verdict may yield `ProtoError::Unchecked`. A failed check produces `ProtoError::Integrity`. When passing AIS bytes directly to `AisMessage::parse`, the caller must verify the transport first.

### Defining a field

Offsets start at zero. A `Field` reads or writes 1 to 64 bits, most significant bit first by default. `read_frame` respects the bit length of a partial final byte. `signed` and `write_signed` use two’s complement.

```rust
use modlib::proto::{bcd, checksum, fields::Field};

let mut bytes = [0; 2];
let delta = Field::new("delta", 3, 10);
delta.write_signed(&mut bytes, -27)?;
assert_eq!(delta.signed(&bytes)?, -27);
assert_eq!(bcd::decode(&[0x01, 0x2f])?, "012");
assert_eq!(checksum::fletcher16(b"abcde"), 0xc8f0);
```

Packed BCD places the first digit in the high nibble. A value of `0xF` pads an odd digit count. The `checksum` module also provides `xor` and `sum8`. Use `sixbit::Alphabet::Ais` and `Adsb` to read and write fixed-size text fields.

## Supported receive and generation profiles

- **[AX.25](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf) and [APRS](https://www.aprs.org/doc/APRS101.PDF)** support UI frames with a single-byte PID, up to eight relays and 256 information bytes. APRS interprets printable status reports and full-precision uncompressed positions with or without timestamps. Extensions remain in the comment.
- **ADS-B 1090ES** handles DF17, [identification](https://mode-s.org/1090mhz/content/ads-b/2-identification.html) types 1 to 4 and [airborne position](https://mode-s.org/1090mhz/content/ads-b/3-airborne-position.html) types 9 to 18 and 20 to 22. Other types remain available as raw bytes. For global CPR, call `newer.location(&older, interval)` with opposite-parity reports from the same aircraft and altitude source, no more than ten seconds apart. Gillham codes remain raw.
- **[AIS](https://www.itu.int/rec/R-REC-M.1371)** handles position reports 1, 2, 3 and 18 and type 5 identity and voyage information. Unavailable measurements yield `None`. Group [NMEA fragments](https://gpsd.gitlab.io/gpsd/AIVDM.html) by source and sequence before decoding. The `to_nmea` output consists of CRLF-terminated AIVDM sentences.
- **[RDS](https://www.nrscstandards.org/standards-and-guidelines/documents/archive/nrsc-4-1998.pdf)** reconstructs groups of four blocks, 0A/0B station names and 2A/2B RadioText. `StationText` preserves the original bytes. `encode_text` and `decode_text` support a printable subset of the [G0 table](https://www.pira.cz/RDS/p232man_rev232.pdf#page=55), including [common accented characters](https://www.nrscstandards.org/standards-and-guidelines/documents/guidelines/g300-c.pdf#page=58). Unsupported characters cause an error.

## Exporting a position and reception time

Enable `serde` to serialize messages to [JSON](https://www.rfc-editor.org/rfc/rfc8259). Supplying the UTC reception date avoids inferring a full date from partial timestamps transmitted over the air. `Timestamp::utc` produces an [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339#section-5.6) timestamp with up to nanosecond precision, excluding leap seconds.

```rust
use modlib_protocols::{
    ais::{AisMessage, Report},
    export::Timestamp,
};

let message = AisMessage::from_nmea(&[
    "!AIVDM,1,1,,B,177KQJ5000G?tO`K>RA1wUbN0TKH,0*5C",
])?;
let time = Timestamp::utc(2026, 1, 15, 12, 0, 0, 0)?;
let event = serde_json::to_value(time.at(&message))?;
assert_eq!(event["message"]["mmsi"], 477553000);
if let Report::Position(position) = &message.report {
    if let Some(location) = position.location() {
        let point = serde_json::to_value(location.geojson()?)?;
        assert_eq!(point["type"], "Point");
        assert_eq!(point["coordinates"][0], location.longitude);
    }
}
```

The [GeoJSON](https://www.rfc-editor.org/rfc/rfc7946#section-3.1.1) point contains decimal degrees in longitude, latitude order. APRS and ADS-B positions use the same `Location` type.

## Receiving with a Pluto

To separate the desired signal from the local oscillator (LO) spur at DC, tune the **receive LO** below the target frequency. Signed offset equals `signal frequency − RX LO`. A negative value puts the LO above the signal. Tune before capturing. Digital translation alone moves the signal and any overlapping spur together.

With a measured rate of 4,607,999 IQ pairs per second, `modlib::dsp::OffsetChannel::pluto` chooses the following settings.

| Mode | Filtered rate | Default offset | Example signal | RX LO |
|---|---:|---:|---:|---:|
| `ax25` or `aprs` | 48 kHz | +288 kHz | 144.800 MHz | 144.512 MHz |
| `ais` | 76.8 kHz | +288 kHz | 161.975 MHz | 161.687 MHz |
| `rds` | 228 kHz | +288 kHz | 100.000 MHz | 99.712 MHz |
| `adsb` | 2 MHz | +1,152 kHz | 1,090.000 MHz | 1,088.848 MHz |

Automatic selection rounds one sixteenth of the IQ rate to the nearest hertz. If that leaves insufficient room for the channel and LO guard, it tries one quarter of the rate. The constructor rejects bands that overlap the LO guard or reach the Nyquist boundary. The analog half-bandwidth must cover the absolute offset plus half the output rate. Also check the hardware tuning range.

With a **30.72 MS/s** stream the automatic offset is **1.92 MHz** for all four chains. Conversion to 48 kHz and 76.8 kHz needs decimation factors of 640 and 400. The `OffsetChannel` selector supports factors up to 2,048 with bounded memory. The general `Resampler::new` constructor retains its limit of 256.

### Calculating the LO and replaying a recording

```sh
cargo build --locked --release -p modlib-protocols --features io --example pluto_rx
target/release/examples/pluto_rx --plan rds 4607999 100000000
target/release/examples/pluto_rx rds 4607999 100000000 < station.cs16
```

The `--plan` command prints `99712000` without accessing hardware. Playback assumes a capture made with this LO at the stated rate, with I followed by Q as two little-endian signed 16-bit integers. For a capture with the LO at 100.288 MHz, append `-288000` after the signal frequency in both invocations. Each output line contains the index, hexadecimal bytes and summary. The index counts bits except for ADS-B, where it counts samples at 2 MS/s after conversion.

### Tuning and listening with the Pluto

After building as above, the [RX1 reader](../../../tools/pluto_receive.py) uses Python 3 and `libiio.so.0`. The command below temporarily tunes the Pluto RX LO, reads 128 blocks of 65,536 pairs and restores the original frequency on close. It preserves the stream rate, analog bandwidth and gain mode. It uses no transmit channels.

```sh
python3 tools/pluto_receive.py rds 100000000 --uri ip:192.168.2.1 --blocks 128
```

The reader calculates the offset from the **receiver output rate** (`cf-ad9361-lpc`). This can differ from the shared radio clock. The reader accepts up to 10 Hz difference between the requested and read-back LO, recalculates the signed offset and rechecks channel limits. For a 100 MHz station and a read-back LO of 98,079,998 Hz, it applies +1,920,002 Hz. Beyond tolerance, the reader stops and attempts to restore the initial setting.

#### Matching the stream rate to USB throughput

In CS16, 30.72 million pairs per second require 122.88 MB/s. A slow transfer can cause frame gaps. For eight or more blocks the reader warns if read time after the first block exceeds the corresponding nominal duration by over 10%. Absence of a warning does not guarantee sample continuity.

On the test Pluto, a 30.72 MHz radio clock provides a decimated RX stream at **3.84 MS/s**. The `--rx-rate` option temporarily selects an advertised receiver rate without writing to the radio clock or TX. On close, it restores the initial stream rate. These examples use +240 kHz or −240 kHz offsets on a narrow channel.

```sh
python3 tools/pluto_receive.py rds 100000000 --rx-rate 3840000 --blocks 96
python3 tools/pluto_receive.py aprs 144800000 --rx-rate 3840000 --offset -240000 --blocks 96
```

This rate also suits AIS. For ADS-B it leaves insufficient space for both the 2 MHz channel and the LO guard. Use a stream satisfying both constraints, for example 4,607,999 pairs/s when the hardware is configured for that rate. The reader rejects unavailable rates. Run `python3 tools/test_pluto_receive.py` to test simulated hardware behavior including read errors and setting restoration.

### Interpolating an IQ file by eight on the host

In 2T2R mode, [Analog Devices reports that the FPGA ×8 filters are unavailable](https://ez.analog.com/adiacademy/university-program/f/q-a/569157/options-for-2-1-decimation-inside-pluto/491831). On the test setup, IIO listed the TX rate divided by eight but the check tone was missing on reception. RX1 decimation alone worked on that unit. Check each direction with a known signal.

The [pluto_interp8 example](../../../modlib/examples/pluto_interp8.rs) uses the library’s polyphase resampler. It reads a file and creates another without accessing the radio. An input at 576 kS/s gives output at 4.608 MS/s. A +36 kHz tone retains its frequency at these rates.

```sh
cargo build --locked --release -p modlib --features io --example pluto_interp8
target/release/examples/pluto_interp8 < input.cs16 > output.cs16
```

Both files contain one complex channel, I then Q, with signed 12-bit codes left-aligned in little-endian 16-bit words. The four low bits must be zero. The filter compensates for its delay and produces exactly eight pairs per input pair. Allow amplitude headroom for transient overshoot. Discard partial files if conversion fails.

### Integrating decoding into the IQ stream

`OffsetChannel` removes DC, mixes the channel to zero and filters before rate conversion. Keep blocks between reads. At end of file call `OffsetChannel::finish`, feed the remaining samples to the decoder and call its `finish` method if available. Feed centered IQ at the correct rate directly to the decoder.

- `modlib::frame::PacketReceiver::bell202()` and `PacketReceiver::ais()` filter the signal, estimate residual offset and compare four sampling phases for NRZI and HDLC. For AIS the receiver gives extra weight to the symbol center and excludes excursions of 9.6 kHz or more from frequency estimation. A valid FCS takes priority for the same closing flag. Supply the preamble with the data.
- `modlib_protocols::rds::RdsReceiver` receives the FM multiplex without de-emphasis. It tracks drift on the 19 kHz pilot and compares eight differential sampling phases at 57 kHz. Without a pilot it keeps the last estimate or starts at the nominal rate. Include several symbols before the first desired group to establish the differential reference. A capture starting at the first bit may lose that group. An `RdsEvent::Group` requires all four blocks to pass validation.
- `modlib_protocols::adsb::AdsbReceiver::new(false)` finds the DF17 preamble and verifies parity without bit correction.

## Replaying an IQ file

```sh
cargo run --locked -p modlib-protocols --features io --example adsb_iq -- \
    modlib-protocols/tests/fixtures/df17.cu8
```

Reproduce the synthetic file with [generate_df17.py](../../../modlib-protocols/tests/fixtures/generate_df17.py) independently of the Rust library. The generator uses three reference frames, a fourth with a parity error, carrier offset and noise. Compare output lines with the [expected result](../../../modlib-protocols/tests/fixtures/df17.txt).

The reader expects I followed by Q, two unsigned bytes per pair, at 2 MS/s. It reads blocks and reports an incomplete trailing pair. The detector looks for four preamble pulses, including pulses straddling two samples. For filtered bursts, it can try seven intermediate instants by interpolation. When carrier phase is stable, it estimates the contribution of the three neighboring bits on either side to I and Q. It also compares contrast between both pulse positions at nearby instants to reject ambiguous readings.

Parity correction is disabled here. `AdsbReceiver::new(true)` enables single-bit correction. `Burst::errors_fixed` counts only parity corrections. Zero does not guarantee noise-free reception or perfect reconstruction of transmitted pulses. Multiple errors can cause miscorrection.

### Annotating the capture

The `capture` and `annotation` functions produce entries for the `captures` and `annotations` arrays in [SigMF](https://sigmf.org/) metadata. Indices count IQ samples from the start of the file. Convert bit offsets from frame decoders before using them.

```rust
use modlib::{Block, io::IqFormat};
use modlib_protocols::{
    adsb::AdsbReceiver,
    export::{Timestamp, annotation, capture},
};

let bytes = std::fs::read("modlib-protocols/tests/fixtures/df17.cu8")?;
let mut iq = Vec::new();
IqFormat::Cu8.decode(&bytes, &mut iq)?;
let mut hits = Vec::new();
AdsbReceiver::new(false).process(&iq, &mut hits);
let first = hits.first().ok_or("no message")?;
let start = Timestamp::utc(2026, 1, 15, 12, 0, 0, 0)?;
let segment = serde_json::to_value(capture(0, &start)?)?;
let mark = serde_json::to_value(annotation(first.start, 240, "DF17", &first.message)?)?;
assert_eq!(segment["core:sample_start"], 0);
assert_eq!(mark["core:sample_start"], 37);
```

The `io` feature of `modlib-protocols` enables sample reading. The 240 samples cover the preamble and all 112 data and parity bits.

## Reproducing the checks

```sh
cargo test --locked -p modlib-protocols --all-features
cargo bench --locked -p modlib-protocols --bench messages
cargo +nightly fuzz run protocols -- -seed=6827 -runs=250000 -max_len=512
```

The test loops use synthetic signals with known clocks. AIS goes through a 9,600 baud GMSK link. RDS uses a 57 kHz subcarrier in a simulated FM multiplex. These tests verify layer integration under controlled conditions. Validation on real radio recordings remains outstanding.
