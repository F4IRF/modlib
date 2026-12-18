[Contents](../README.md) · 3.09 · Line coding

# ITA2 · Two-shift telegraph alphabet

Five bits per character give 32 combinations in a single shift state. Two persistent shift commands let the same combination represent letters or figures and punctuation.

## Principle

The decoder groups five elements in transmission order, least significant bit first. FIGS selects figures and LTRS restores letters. Neither command prints a character.

> `code = Σᵢ bᵢ 2ⁱ, i = 0 … 4    ·    FIGS = 27    ·    LTRS = 31`

![Six five-bit words produce A, digit 1, a space and B.](../figures/ita2.svg)

*Figure 3.09 — Six five-bit words produce A, digit 1, a space and B.*

## Worked example

Starting in letters, 11000 gives A. Then 11011 selects figures, 11101 gives 1 and 00100 gives a space. Finally 11111 followed by 10011 gives B. The total is 30 bits excluding start and stop elements.

## Implementation and limitations

Preserve shift state between reads. Losing FIGS or LTRS affects subsequent characters until the next shift. Remove asynchronous start and stop elements first.

- [`Ita2`](../../../modlib/src/charset/ita2.rs) · [Rust tests](../../../modlib/tests/line.rs) · [Layer guide](../../guide/src/codage-ligne.md)
- [ITU-T S.1, International Telegraph Alphabet No. 2](https://www.itu.int/rec/T-REC-S.1/en)

---

[← Reflected Gray code](gray.md) · [Contents](../README.md) · [→ PSK31 Varicode](varicode.md)
