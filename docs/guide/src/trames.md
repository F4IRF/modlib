# Finding frames in a bitstream

The `modlib::frame` module locates frame boundaries and checks integrity. Try a complete in-memory chain with the following command.

```sh
cargo run --locked -p modlib --example hdlc
```

The [HDLC example](../../../modlib/examples/hdlc.rs) sends two frames sharing a flag. The chain combines NRZ-S, Bell 202 tones and narrowband FM. The receiver verifies both FCS values and compares all 265 received bytes against the originals.

## Choosing a receiver

| Transmitted marker | Receiver | Contents of `Frame::bytes` |
|---|---|---|
| Word followed by a fixed number of bits | `FixedFramer` | Data with unused low bits set to zero |
| Word and header length field | `LengthFramer` | Header and payload |
| HDLC flags | `Hdlc` | Bytes after removing stuffing and FCS |
| Telemetry marker | `Ccsds` | TM frame including its header, excluding the optional FECF |
| Cyclic block | `BlockSync` | Information bits without parity |
| Periodic MPEG-TS marker | `BlockSync::mpeg_ts()` | 188-byte packet including sync byte |

`Block::process` appends frames with owned buffers to a `Vec<Frame>`. To avoid allocating per frame, use `process_with`. Its callback receives a borrowed view valid during that call. Use `into_owned()` to retain only the complete frames you need.

```rust
use modlib::frame::Hdlc;

let mut link = Hdlc::new(1, 256)?;
let mut bits = vec![];
link.encode(&[0x7e, 0xff], &mut bits)?;
link.append(b"radio", &mut bits)?;
let mut valid = 0;
for part in bits.chunks(13) {
    link.process_with(part, |frame| {
        if frame.check() == Some(true) {
            valid += 1;
        }
    });
}
link.finish()?;
assert_eq!(valid, 2);
```

`finish()` reports an incomplete frame already in progress. Pending data stays available for the next call. `reset()` abandons acquisition, clears measurements and resets position and counters.

## Checking integrity

`frame.check()` returns `Some(true)` for a successful check, `Some(false)` for failure and `None` when no check is configured. A complete frame retains its data even on failure. HDLC aborts, invalid lengths and incomplete words are handled separately because they provide no complete payload.

`meta.start` is the index of the first marker, flag or block bit since the last reset. `meta.inverted` and `meta.sync_errors` describe the marker. The caller can supply measurements through `set_reception`. They are recorded at marker detection or syndrome verification. Unknown values remain `None`.

`tracking().state()` changes from `Searching` to `Locked` on acquisition. `tolerate_misses(n)` allows n consecutive failures before `Lost`. Search resumes automatically. Fixed frames have a known period. Variable-length and HDLC receivers accept arbitrary gaps between frames. `tracking().failures()` counts all failures since `reset()`.

## Building a header and CRC

`BitReader` and `BitWriter` handle fields of 1 to 64 bits. In an `MsbFirst` field, the first bit has the highest weight, starting at bit 7 of the byte. `LsbFirst` starts with the low bit at position 0. An out-of-bounds write leaves data and cursor unchanged.

The example reserves eleven bits for length starting at the fourth header bit. The transmitted count includes both header bytes. Bias −2 recovers payload length, limited here to 512 bytes.

```rust
use modlib::{Block, bits::BitOrder};
use modlib::frame::{LengthField, LengthFramer, SyncWord, crc::catalog::CRC16_CCITT_FALSE};

let field = LengthField::new(2, 3, 11, BitOrder::MsbFirst)?.bias(-2);
let mut rx = LengthFramer::new(SyncWord::new(0xb649, 16)?, field, 512)?
    .sync(1, true)?
    .with_crc(CRC16_CCITT_FALSE);
let mut packet = [0x80, 0, 0x7e, 0x42];
field.write(&mut packet[..2], 2)?;
let mut bits = vec![];
rx.encode(&packet, &mut bits)?;
bits[32] ^= 1;
let mut frames = vec![];
rx.process(&bits, &mut frames);
assert_eq!(frames[0].check(), Some(false));
assert_eq!(frames[0].bytes[2], 0xfe);
```

`frame::Crc` computes checks of 1 to 64 bits. `Algorithm::new` takes the polynomial without its leading coefficient. `update` uses a byte table and honors input reflection. `update_bits` consumes bits already in transmission order. `value` reads the result without losing state. `checksum` starts from the initial value. See the [channel coding guide](codage-canal.md) for single-bit correction on a known word length.

Fixed and variable frames serialize CRCs most significant bit first. HDLC bytes and FCS follow [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662#section-5). Tests compare byte and bit calculations against the 112 [RevEng catalog](https://reveng.sourceforge.io/crc-catalogue/all.htm) check values that fit within 64 bits. Mode S uses a separate direct parity test.

## Configuring synchronization

`SyncDetector` compares multiple words of 1 to 64 bits simultaneously, including overlapping matches. With both polarities the Hamming radius must be strictly less than half the shortest word length. `FixedFramer` normally treats internal markers as data. Use `overlapping()` to retain every possible start for payloads up to 65,536 bits.

`SoftSyncDetector` uses normalized LLR correlation. Positive LLRs favor zero. A zero-energy window produces no detection. In 20,000 simulated BPSK trials per point with white Gaussian noise, a 32-bit marker and one polarity, thresholds of six errors and 0.60 give the following results.

| Eb/N0 | Hard detections | Soft detections | Hard / soft false alarms in 999,969 windows |
|---|---:|---:|---:|
| −5 dB | 9,207 | 12,556 | 265 / 129 |
| −3 dB | 15,227 | 18,237 | 262 / 147 |
| −1 dB | 19,124 | 19,897 | 262 / 133 |

Run the optimized tests to reproduce these results and try the second threshold pair.

```sh
cargo test --locked --release -p modlib --test channel sync_ -- --nocapture
cargo test --locked --release -p modlib --test channel hdlc_after -- --nocapture
cargo test --locked -p modlib --test frame --test crc_catalog
cargo bench --locked -p modlib --bench frame -- --quick
```

## Synchronization before or after channel decoding

In the HDLC over BPSK test, Viterbi recovers bits before flag search. For a Reed–Solomon block preceded by a CCSDS marker, first locate the block and undo scrambling. Each sequence restarts after the marker, leaving the marker intact.

```rust
use modlib::{Block, fec::{BlockCode, ReedSolomon}, frame::{Ccsds, Randomization}};

let mut code = ReedSolomon::ccsds();
let mut link = Ccsds::codeblock(255, Randomization::Long)?;
let mut bits = vec![];
link.encode(&code.encode(&[42; 223])?, &mut bits)?;
bits[40] ^= 1;
let mut frames = vec![];
link.process(&bits, &mut frames);
let corrected = code.decode(&frames[0].bytes)?;
assert_eq!(corrected.errors_fixed, 1);
assert_eq!(corrected.data, [42; 223]);
```

For a TM frame with no outer code to remove, `Ccsds::new` accepts the length in bytes, including FECF if enabled. `TmHeader::parse` reads the first six bytes. The next layer interprets the contents. Settings follow [CCSDS 131.0-B-5](https://ccsds.org/Pubs/131x0b5.pdf) and [CCSDS 132.0-B-3](https://ccsds.org/Pubs/132x0b3.pdf).

## Synchronization without a unique frame marker

`BlockSync::rds()` looks for two consecutive 26-bit blocks whose syndromes follow A, B, C or C′, D order. Both blocks are returned on confirmation. Find the offset index in `meta.block_index`. Offset words follow the [RBDS annexes](https://www.nrscstandards.org/standards-and-guidelines/documents/archive/nrsc-4-a-annexes-2005.pdf#page=5).

`BlockSync::mpeg_ts()` waits for five 0x47 markers 188 bytes apart and releases the four complete buffered packets on acquisition. Two consecutive bad markers cause loss of lock by default. The receiver checks the marker. Payload integrity remains unknown. These settings follow the [ETSI TR 101 290 measurement guidelines](https://www.etsi.org/deliver/etsi_tr/101200_101299/101290/01.03.01_60/tr_101290v010301p.pdf#page=21).
