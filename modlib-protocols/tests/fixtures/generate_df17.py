"""Generate synthetic CU8 at 2 MS/s without modlib or a Mode S encoder.

Public DF17 vectors from Junzi Sun, The 1090 MHz Riddle, chapters 2 and 3.
https://mode-s.org/1090mhz/content/ads-b/2-identification.html
https://mode-s.org/1090mhz/content/ads-b/3-airborne-position.html
"""

import math
from pathlib import Path
from random import Random


def pulses(message):
    """Sample each half-microsecond slot, including the 8 us preamble."""
    yield from (1, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0)
    for bit in f"{int(message, 16):0112b}":
        yield from ((1, 0) if bit == "1" else (0, 1))


def recording():
    levels = [0] * 37
    for hex_string in (
        "8D4840D6202CC371C32CE0576098",
        "8D4840D6202CC371C32CE0576099",  # Damaged parity. No output expected.
        "8D40621D58C382D690C8AC2863A7",
        "8D40621D58C386435CC412692AD6",
    ):
        levels.extend(pulses(hex_string))
        levels.extend([0] * 19)
    random = Random(0xDF17)
    raw = bytearray()
    for i, level in enumerate(levels):
        # Slight intersymbol interference and a 31.25 kHz residual carrier.
        gain = 90 * level + 8 * levels[i - 1]
        phase = i * math.tau / 64 + 0.3
        for component in (math.cos(phase), math.sin(phase)):
            raw.append(128 + round(gain * component) + random.randint(-5, 5))
    return raw


if __name__ == "__main__":
    Path(__file__).with_name("df17.cu8").write_bytes(recording())
