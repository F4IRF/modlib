# From symbols to bits and text

The [modulation layer](modulation.md) supplies symbol indices or soft bits. Identify what the demodulator already did so you do not apply a conversion twice.

| Available output | Recommended processing |
|---|---|
| `CpfskDemod`, increasing tone indices | Apply the label table, then `SymbolToBits`. |
| `LinearDemod`, LLRs for the selected constellation | Keep these LLRs if the mapping is correct. DPSK and π/4-DQPSK already handle phase differences. |
| One likelihood per tone | Pass the M log scores in physical order to `Gray::scores` or `SymbolToBits::soft`. A higher score favors that tone. |
| Binary levels with a reference state | Choose `Nrzi::space` if 0 changes the level or `Nrzi::mark` if 1 changes it. |
| Two half-symbols per bit | Align pairs and select a Manchester convention. |

All blocks use `Block::process` and append to the supplied vector. Retain instances between reads and use `clear()` on consumed vectors. Calling `reset()` restores the initial reference and discards partial groups.

## Four-tone receiver example

Indices `0, 1, 2, 3` represent levels `−3, −1, +1, +3`. Their DMR mapping follows [ETSI TS 102 361-1, Table 10.3](https://www.etsi.org/deliver/etsi_ts/102300_102399/10236101/02.06.01_60/ts_10236101v020601p.pdf#page=112).

```rust
use modlib::{Block, bits::{BitOrder, Pack}, line::{Gray, SymbolToBits}};

let mut labels = Vec::new();
Gray::custom(&Gray::DMR)?.process(&[3, 2, 1, 0], &mut labels);
let mut bits = Vec::new();
SymbolToBits::new(4, BitOrder::MsbFirst)?.process(&labels, &mut bits);
let mut bytes = Vec::new();
let mut pack = Pack::new(BitOrder::MsbFirst);
pack.process(&bits, &mut bytes);
pack.finish()?;
assert_eq!(bytes, [0b01_00_10_11]);
```

`Gray::new(8)` uses reflected binary code. For DVB-S2 8-PSK phases, `Gray::custom(&Gray::DVB_S2_8PSK)` numbers positions counterclockwise from the positive real axis according to [ETSI EN 302 307-1, Figure 10](https://www.etsi.org/deliver/etsi_en/302300_302399/30230701/01.04.01_60/en_30230701v010401p.pdf#page=28). On transmission, `inverse()` maps labels to physical positions. A custom table must contain each value from 0 to M−1 exactly once.

Set bit order within a symbol and within a byte independently. `SymbolToBits::new` takes the **alphabet size** and accepts powers of two from 2 through 65,536. Use `joiner()` to reconstruct symbols. `Pack` and `Unpack` support both orders and `inverted()`. An incomplete group stays in memory. Calling `finish()` reports it without padding and allows reading to resume.

## Preserving soft decisions

A hard `Bit` is a byte whose low bit alone matters. A `SoftBit` is an `f32` representing `ln(P(0)/P(1))`. Negative values favor 1, positive values favor 0 and zero indicates uncertainty. Keep LLRs while downstream processing can use them. For hard output, `u8::from(llr < 0.0)` resolves ties to 0.

- `Gray::soft` relabels bit LLRs assuming independence. With joint scores for M symbols, use `Gray::scores`. For each bit, max-log takes the best score in group 0 minus the best in group 1.
- `Differential::new(m, initial)` subtracts successive phase indices modulo M. Supply the index preceding the first sample. The hard version also accepts alphabet sizes that are not powers of two. The `soft` version handles powers of two and tracks both possible carry values.
- `Differential::binary(initial)` and `Nrzi::mark(initial)` compute XOR of successive levels. The output LLR is positive when input signs match. Confidence is the smaller magnitude. `Nrzi::space(initial)` reverses the output sign.

## Polarity, transitions and violations

`Polarity::detect` compares a known word with an **already aligned** sequence. Specify the maximum error count. `detect_soft` weights each position by magnitude and takes a normalized threshold from 0 to 1. Ties or insufficient confidence return `None`. Apply the selected polarity with `process` or `soft().process`.

| Convention | Bit 0 | Bit 1 |
|---|---|---|
| NRZ-S, as in the [AX.25 flag](https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf#page=15) | Change | Hold |
| NRZ-M | Hold | Change |
| IEEE 802.3 Manchester | High then low | Low then high |
| G. E. Thomas Manchester | Low then high | High then low |
| Differential Manchester | Transition at start | No transition at start |

All three Manchester conventions require a midpoint transition. The hard receiver returns `None` for an invalid pair, preserves its position and increments `violations()`. In differential mode the final observed level becomes the next pair’s reference. The soft receiver combines LLRs by subtraction. Contradictory observations of equal magnitude give zero. Calling `finish()` reports a trailing half-pair.

## Two character sets

`Ita2` reads five data bits, least significant first. Remove start and stop intervals first. The decoder starts in letters by default. Use `Ita2::new(Shift::Figures)` to start in figures. The encoder emits an initial shift and converts lowercase ASCII to uppercase. The decoder ignores null codes and reports the three undefined national positions as U+FFFD. See [ITU-T Recommendation S.1](https://www.itu.int/rec/T-REC-S.1-199303-I).

`Varicode` accepts all 128 ASCII characters in [Peter Martinez’s Table 1](https://www.arrl.org/files/file/Technology/tis/info/pdf/x9907003.pdf#page=2). At least two zeros separate characters. Extra zeros are ignored. An unknown or overlong word produces a single U+FFFD at the next delimiter. Both encoders offer `encode` to reject unsupported characters. Their `process` method substitutes `?` and `replacements()` counts substitutions.

## Trying the complete chain

The [Varicode example](../../../modlib/examples/varicode.rs) transmits `CQ MODLIB 73` in memory at 31.25 baud. It maps text to NRZ-S phase changes, produces BPSK IQ at 1 kS/s and decodes LLRs in 97-sample blocks. The RRC filters are matched and timing is aligned. Use it to verify line conversions.

```sh
cargo run --locked -p modlib --example varicode
cargo test --locked -p modlib --test line --test line_links
cargo test --locked --release -p modlib --test channel line_codes -- --nocapture
cargo bench --locked -p modlib --bench line_codes -- --quick
```

The [link tests](../../../modlib/tests/line_links.rs) cover all 256 byte values over AFSK on FM and 4FSK. The noise test uses 100,000 bits per convention and reversed polarity. It checks the error rate at 6 dB for equal energy per information bit.
