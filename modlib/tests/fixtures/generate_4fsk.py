"""Generate the reference CS16 LE capture using only the Python standard library.

The four frequencies -1800, -600, +600 and +1800 Hz at 4800 baud give
a modulation index of 1/4. Sample each interval at its midpoint.
"""
from math import cos, sin, tau
from pathlib import Path
from struct import pack

tones = [-1800, 1800, 600, -600, 600, 1800, -1800, -600]
phase = 0.63
with Path(__file__).with_name("4fsk.cs16").open("wb") as stream:
    for frequency in tones:
        step = tau * frequency / 48_000
        for n in range(10):
            angle = phase + (n + 0.5) * step
            stream.write(pack("<hh", round(24000 * cos(angle)), round(24000 * sin(angle))))
        phase += 10 * step
