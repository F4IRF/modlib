[Contents](../README.md) · 3.10 · Line coding

# PSK31 Varicode · Variable-length words

Each of the 128 ASCII characters has a codeword. Common letters and the space use short words. Two consecutive zeros end each word.

## Principle

A word begins and ends with one and never contains 00. The receiver waits for the next bit before accepting a single zero, distinguishing an internal zero from a delimiter.

> `transmitted length = Σ over characters (word length + 2)`

![Pairs of zeros separate words 1011, 11, 1 and 101.](../figures/varicode.svg)

*Figure 3.10 — Pairs of zeros separate words 1011, 11, 1 and 101.*

## Worked example

The string “ae t” needs 4 + 2 + 1 + 3 = 10 codeword bits and eight separator bits including the final delimiter. At 31.25 bit/s the 18 bits last 576 ms.

## Implementation and limitations

Idle zeros are ignored. An unknown word yields a replacement character at its delimiter. Use `finish()` to check that the final word also has a complete delimiter.

- [`Varicode`](../../../modlib/src/charset/varicode.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [ARRL, PSK31 specification and Varicode table](https://www.arrl.org/psk31-spec)

---

[← ITA2](ita2.md) · [Contents](../README.md) · [→ Convolutional coding and Viterbi decoding](../04-codage-canal/viterbi.md)
