# Correcting channel errors

The `modlib::fec` blocks process bits and bytes after [line coding](codage-ligne.md). Processing order depends on the link. To recover a payload, undo the transmitter’s transformations in reverse order.

## Trying burst correction

```sh
cargo run --locked -p modlib --example fec
```

The [complete example](../../../modlib/examples/fec.rs) encodes four groups of 188 bytes into four 204-byte words. The interleaver transmits the words column by column. A burst of 32 consecutive corrupted bytes therefore damages eight bytes in each word. The decoder recovers the original 752 bytes. Another burst may exceed its correction capacity.

## Using a systematic code

```rust
use modlib::fec::{BlockCode, ReedSolomon};

let mut code = ReedSolomon::dvb();
let mut word = code.encode(&[42; 188])?;
word[7] ^= 0x80;
word[80] ^= 0x21;
let decoded = code.decode(&word)?;
assert_eq!(decoded.errors_fixed, 2);
assert_eq!(decoded.data, [42; 188]);
```

`BlockCode` places k information symbols before n−k check symbols. `encode_into` and `correct` use reusable buffers. Discard the buffer if `correct` fails. `decode` preserves the input and returns the payload in `Corrected`. The counter records changed symbols, measured in bytes for Reed–Solomon and bits for binary codes.

For fragmented reads, use `CodeStream::decoder(code)` or `CodeStream::encoder(code)`. A rejected word yields an error at every expected output position. The next word stays aligned. `last_result()` refers to the last complete word. `finish()` reports a partial word at stream end. `reset()` discards pending data.

| Code | Starting point | Capacity and precautions |
|---|---|---|
| Hamming | `Hamming::new(8, 4, true)` | Corrects one error and detects two with overall parity. Data bits precede check bits. |
| Golay | `Golay::new(true)` | Corrects three errors. The 24th bit enables detection of four errors. |
| BCH | `Bch::bch_31_21().extended()` | Corrects two errors. Overall parity detects three. In the generic case, the field, n and t determine k. |
| Reed–Solomon | `ReedSolomon::dvb()` | Eight unknown errors, sixteen erasures or a combination satisfying `2e + s ≤ 16`. |
| Reed–Solomon | `ReedSolomon::ccsds()` | 255 bytes including 223 data bytes, up to sixteen unknown errors. Dual-basis conversion on the wire. |
| CRC | `Crc::ads_b()` | Corrects a single bit in a 112-bit word with direct parity. Masked parity requires preprocessing. |

Erasure positions for `correct_erasures` start at zero within the word actually received. They must be distinct. For custom Reed–Solomon codes, roots are `α^(step × (first_root + i))`. The degree-eight polynomial includes the leading term. The step must be coprime to 255. The library also provides `Gf2m` for degrees 3 to 16.

**Successful correction does not guarantee message integrity.** Beyond the correction radius, another valid word may be closer to the received word. If the link includes a separate integrity check, verify it after decoding. The decoder cannot always detect errors beyond its capacity.

## Preserving bit confidence with Viterbi

```rust
use modlib::{Block, fec::{ConvCode, Puncture, Viterbi}};

let code = ConvCode::dvb(Puncture::R34);
let mut tx = code.encoder();
let mut wire = Vec::new();
tx.process(&[1, 0, 0, 1, 1], &mut wire);
tx.terminate(&mut wire);

let llr: Vec<_> = wire.iter().map(|&b| if b == 0 { 3.0 } else { -3.0 }).collect();
let mut rx = Viterbi::new(&code, 56)?;
let mut data = Vec::new();
for chunk in llr.chunks(3) {
    rx.process(chunk, &mut data);
}
rx.finish_terminated(&mut data)?;
assert_eq!(data, [1, 0, 0, 1, 1]);
```

The mother code has K = 7 and octal generators 171 and 133. The rate-1/2 CCSDS profile inverts the second output. DVB profiles select rates 1/2, 2/3, 3/4, 5/6 and 7/8. In a custom mask the low bit selects the first generator. Each step must retain at least one observation. The decoder restores omitted positions with zero weight.

- Positive LLRs favor zero. The receiver multiplies LLRs by eight, rounds them and clamps them to ±127. `process_quantized` accepts `i8` directly and `process_hard` accepts bits.
- Traceback depth is measured in information bits. Continuous mode makes decisions at finite depth. End with `finish` to choose the most likely final state or `finish_terminated` if the transmitter sent K−1 zeros.
- `ConvCode::tail_biting` and `Viterbi::tail_biting` process a circular block with no tail. Exact search targets short blocks. It rejects metric ties and sizes exceeding the documented budget.

## Scrambling, interleaving and LDPC

`Lfsr` shifts right and emits the low bit. `Scrambler::ccsds` uses the period-255 sequence. `Scrambler::dvb` and `Scrambler::wlan` use the first feedback bit. `Scrambler::g3ruh` feeds transmitted bits back at delays 12 and 17. Use `inverse()` for hard reception and `soft()` for LLRs. The caller handles sync bytes and reset timing.

`Interleaver::block` writes rows and reads columns. A custom permutation gives the input index for each output. `Interleaver::dvb` uses twelve Forney branches with a seventeen-byte step. Append `delay()` padding elements after transmission data and ignore the first 2,244 elements after deinterleaving.

`Ldpc::new` takes the nonzero indices of each row of H. `Ldpc::quasi_cyclic` expands circulant blocks of size Z. A value of −1 denotes a zero block. Shift s places a 1 in column `(row + s) mod Z`. `information_positions()` returns the data columns. The normalized min-sum decoder updates beliefs row by row and checks parity after each iteration. Tests use synthetic matrices.

## Reproducing the tests

```sh
cargo test --locked -p modlib --test fec
cargo test --locked --release -p modlib --test channel viterbi_coding_gain -- --nocapture
cargo bench --locked -p modlib --bench fec -- --quick
```

The gain test compares coded and uncoded BPSK at equal energy per information bit. Optimized builds use one million bits per point. The seed is fixed and output includes error counts. These measurements bracket the 10⁻⁵ crossing. A handful of errors cannot give a precise estimate.

Reference parameters come from [CCSDS 131.0-B-5](https://ccsds.org/Pubs/131x0b5.pdf), [ETSI EN 300 744](https://www.etsi.org/deliver/etsi_en/300700_300799/300744/01.06.02_60/en_300744v010602p.pdf), the [G3RUH modem description](https://www.amsat.org/amsat/articles/g3ruh/109.html) and the [Mode S CRC description](https://mode-s.org/1090mhz/content/ads-b/8-error-control.html).
