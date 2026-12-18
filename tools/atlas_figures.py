#!/usr/bin/env python3
"""Scientific figures for docs/atlas. Run with NumPy and Matplotlib."""

from pathlib import Path
import re

import matplotlib as mpl
import numpy as np

mpl.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle

ATLAS = Path(__file__).resolve().parents[1] / "docs" / "atlas"
OUT = ATLAS / "figures"
NAVY, BLUE, ORANGE, GREEN, VIOLET = "#132f48", "#0066a1", "#bd480e", "#007667", "#6a49aa"
PALETTE = [BLUE, ORANGE, GREEN, VIOLET]
GRID = "#dce6ee"
mpl.rcParams.update({
    "svg.hashsalt": "modlib", "svg.fonttype": "none", "font.family": "DejaVu Sans",
    "font.size": 11, "text.color": NAVY, "axes.labelcolor": NAVY, "axes.labelpad": 8,
    "xtick.color": NAVY, "ytick.color": NAVY, "axes.spines.top": False,
    "axes.spines.right": False, "axes.edgecolor": "#9baebe", "grid.color": GRID,
    "axes.axisbelow": True, "axes.prop_cycle": mpl.cycler(color=PALETTE),
    "lines.linewidth": 2, "legend.fontsize": 10, "legend.framealpha": 0.96,
    "legend.edgecolor": "white", "legend.fancybox": False, "axes.unicode_minus": True,
})
PAGES = {p.stem: p for p in ATLAS.glob("0*/*.md")}
made = set()


def canvas(key, title, xlabel="", ylabel="", *, diagram=False, height=4.2):
    """Read article identifiers to keep the figure numbers in sync."""
    fig = plt.figure(figsize=(10.6, height))
    tag = "MODLIB"
    if key in PAGES:
        head = PAGES[key].read_text(encoding="utf-8").splitlines()[0]
        number, layer = head.split(" · ")[1:3]
        tag = f"{number}   /   {layer.upper()}"
    fig.text(.044, 1-.40/height, title, size=15, weight="bold")
    fig.text(.956, 1-.39/height, tag, size=10, color=GREEN, ha="right", weight="bold")
    fig.add_artist(Rectangle((.02, 1-.43/height), .006, .24/height,
                             transform=fig.transFigure, fc=GREEN))
    if diagram:
        ax = fig.add_axes([.04, .06, .92, 1-.66/height])
        ax.set_axis_off()
        ax.set(xlim=(0, 1), ylim=(0, 1))
    else:
        ax = fig.add_axes([.106, .68/height, .842, 1-1.42/height])
        ax.grid(True)
        ax.set(xlabel=xlabel, ylabel=ylabel)
        ax.margins(x=.025, y=.12)
    return ax


def save(key):
    fig = plt.gcf()
    desc = ""
    if key in PAGES:
        md = PAGES[key].read_text(encoding="utf-8")
        desc = re.search(r"!\[(.*?)\]\(", md).group(1)
    assert key not in made
    made.add(key)
    path = OUT / (key + ".svg")
    fig.savefig(path, metadata={
        "Date": None, "Creator": "modlib", "Title": fig.texts[0].get_text(), "Description": desc,
    })
    plt.close(fig)
    # Matplotlib leaves a space before newlines in SVG path data.
    svg = path.read_text(encoding="utf-8")
    path.write_text(re.sub(r"[ \t]+$", "", svg, flags=re.MULTILINE), encoding="utf-8")


def band(ax, labels, widths=None, y=.5, h=.32, colors=None, size=12, left=0, right=1):
    """Draw one row of frame fields or codewords with explicit boundaries."""
    widths = np.ones(len(labels)) if widths is None else np.array(widths)
    bounds = left + (right-left)*np.r_[0, np.cumsum(widths)]/widths.sum()
    for i, label in enumerate(labels):
        x, w = bounds[i], bounds[i+1]-bounds[i]
        color = PALETTE[i % 4] if colors is None else colors[i]
        ax.add_patch(Rectangle((x, y-h/2), w, h, facecolor=color, edgecolor="white", lw=1.5))
        ax.text(x+w/2, y, label, ha="center", va="center", weight="bold",
                fontsize=size, color="white", linespacing=1.45)
    return bounds


def fields(key, title, labels, note, widths=None, top="", colors=None, size=12):
    ax = canvas(key, title, diagram=True, height=3.1)
    if top:
        ax.text(.5, .82, top, ha="center", va="center", fontsize=12)
    band(ax, labels, widths, y=.50 if top else .61, h=.42, colors=colors, size=size)
    ax.text(.5, .115, note, ha="center", color=NAVY, fontsize=11, va="center")
    save(key)


def impulse(ax, freq, amps, color=BLUE, label=None):
    ax.vlines(freq, 0, amps, lw=2.7, color=color)
    ax.scatter(freq, amps, s=48, color=color, label=label, zorder=4)
    ax.set_ylim(bottom=0)


def iq(key, title, lim=1.5):
    ax = canvas(key, title, "I", "Q", height=5.1)
    ax.set(aspect="equal", xlim=(-lim, lim), ylim=(-lim, lim))
    ax.axhline(0, lw=1, c=NAVY)
    ax.axvline(0, lw=1, c=NAVY)
    return ax


def scale_db(x):
    return 20*np.log10(np.maximum(np.abs(x), 1e-6))


def sample_grid(count, sps=100):
    return np.arange(count*sps)/sps


def stairs(ax, samples, length=None, **kw):
    if length is None:
        length = len(samples)
    ax.step(np.linspace(0, length, len(samples)+1), np.r_[samples, samples[-1]],
            where="post", **kw)


def formats():
    for key in ["cu8", "cs8"]:
        signed = key == "cs8"
        title = "CS8, sign change at code 128" if signed else "CU8, zero at code 128"
        ax = canvas(key, title, "Raw byte in decimal", "Decoded level")
        x = np.arange(256)
        v = np.where(x < 128, x, x-256) if signed else x-128
        ax.step(x, v/128, where="post")
        pos = [0, 127, 128, 255] if signed else [0, 128, 255]
        ax.scatter(pos, v[pos]/128, color=ORANGE, zorder=4)
        ax.set(xticks=[0, 64, 128, 192, 255], yticks=[-1, -.5, 0, .5, 1])
        save(key)
    fields("cs16", "Little-endian CS16", ["00\nI low", "40\nI high", "00\nQ low", "C0\nQ high"],
           "I = 0x4000 / 32768 = +0.5                 Q = −16384 / 32768 = −0.5",
           colors=[BLUE, BLUE, GREEN, GREEN], top="Read order of the four bytes  →")
    fields("cf32", "CF32, layout of the I component", ["0", "01111110", "0"*23],
           "Positive sign    ·    Unbiased exponent 126 − 127 = −1    ·    Significand 1",
           [2, 8, 23], "32-bit word for +0.5 from sign bit to fraction")


def conditioning():
    theta = np.linspace(0, 2*np.pi, 257)
    ax = iq("nco", "2 kHz oscillator sampled at 8 kS/s")
    ax.plot(np.cos(theta), np.sin(theta), ls="--", lw=1.4)
    for k in range(4):
        t = k*np.pi/2
        ax.scatter(np.cos(t), np.sin(t), c=ORANGE, s=52, zorder=3)
        ax.text(1.24*np.cos(t), 1.24*np.sin(t), f"n = {k}", ha="center", va="center",
                bbox=dict(fc="white", ec="none", pad=1))
        ax.annotate("", (np.cos(t+.82), np.sin(t+.82)), (np.cos(t+.59), np.sin(t+.59)),
                    arrowprops=dict(arrowstyle="->", color=BLUE, lw=2))
    save("nco")

    for key, title, freqs, shift in [
        ("mixer", "Frequency translation by complex mixing", [18, 24, 25], 24),
        ("offset", "Shifting local oscillator leakage", [0, 288], 288),
    ]:
        ax = canvas(key, title, "Relative frequency (kHz)", "Relative amplitude")
        f = np.array(freqs)
        amps = [.4, .94, .64] if key == "mixer" else [1, .6]
        impulse(ax, f, amps, BLUE, "Capture")
        impulse(ax, f-shift, amps, ORANGE, "After mixing")
        if key == "offset":
            ax.axvspan(-24, 24, color=GREEN, alpha=.12, label="Output band")
            ax.set(xticks=[-288, -144, 0, 144, 288])
            ax.annotate("Leakage", (-288, 1), (-243, .9), arrowprops={"arrowstyle": "->"})
        ax.legend(loc="upper center", ncol=3)
        ax.set_ylim(0, 1.32)
        save(key)

    ax = canvas("dc", "DC rejection at 48 kS/s", "Frequency (Hz)", "Magnitude response")
    f = np.linspace(0, 300, 501)
    u = np.tan(np.pi*50/48000)
    r = (1-u)/(1+u)
    z = np.exp(-2j*np.pi*f/48000)
    ax.plot(f, abs((1+r)*(1-z)/(2*(1-r*z))))
    ax.scatter(50, 1/np.sqrt(2), c=ORANGE, zorder=4)
    ax.annotate("50 Hz  ·  −3 dB", (50, .707), (80, .52), arrowprops={"arrowstyle": "->"})
    save("dc")

    ax = iq("iq-correction", "Gain imbalance and phase error", 1.6)
    ax.plot(np.cos(theta), 1.3*np.sin(theta+np.pi/12), label="Measured")
    ax.plot(np.cos(theta), np.sin(theta), "--", label="Correction")
    ax.legend(loc="center left", bbox_to_anchor=(1.03, .5))
    save("iq-correction")

    ax = canvas("blanker", "Blanking a spike and its tail", "Index n", "Amplitude")
    x = .5*np.cos(np.arange(20)*np.pi/4)
    x[8] = 2.1
    y = x.copy()
    y[8:11] = 0
    ax.plot(x, "o-", label="Input")
    ax.plot(y, "s--", label="Output", markersize=4)
    ax.axhline(1, ls=":", color=GREEN, label="Positive threshold")
    ax.axvspan(7.5, 10.5, color=ORANGE, alpha=.1)
    ax.set_xticks(np.arange(0, 20, 2))
    ax.legend()
    save("blanker")

    ax = canvas("agc", "Gain response to two level changes", "Time (ms)", "Magnitude")
    t = sample_grid(60, 48)
    x = np.where((t >= 5) & (t < 20), .5, .125)
    y = []
    level = x[0]
    for v in x:
        tau = 1 if v > level else 10
        level += (1-np.exp(-1/(48*tau)))*(v-level)
        y.append(v*min(20, .5/level))
    ax.plot(t, x, "--", label="Input")
    ax.plot(t, y, label="Output")
    ax.legend()
    save("agc")

    ax = canvas("squelch", "Opening at −35 dBFS and closing at −40 dBFS", "Measurement index", "Level (dBFS)")
    p = [-45, -37, -33, -37, -42]
    ax.plot(p, "o-", label="Smoothed level")
    ax.axhspan(-40, -35, color=GREEN, alpha=.11)
    ax.axvspan(2, 4, color=ORANGE, alpha=.14, label="Gate open")
    ax.set(xticks=range(5), yticks=[-45, -40, -37, -35, -33])
    ax.legend(loc="lower center", ncol=2)
    save("squelch")

    ax = iq("afc", "Phase change between adjacent IQ samples", 1.25)
    for angle, label, color in [(0, "x[n−1]", BLUE), (np.pi/4, "x[n]", GREEN)]:
        ax.annotate("", (np.cos(angle), np.sin(angle)), (0, 0),
                    arrowprops=dict(arrowstyle="-|>", color=color, lw=2.5))
        ax.text(np.cos(angle), np.sin(angle)+.14, label, ha="center", color=color)
    t = theta[:33]
    ax.plot(.45*np.cos(t), .45*np.sin(t), color=ORANGE)
    ax.text(.55, .19, "45°", color=ORANGE)
    save("afc")


def measures():
    ax = canvas("power", "Power smoothing with τ = 5 ms", "Time from step (ms)", "Level (dBFS)")
    t = np.linspace(-5, 25, 601)
    p = 1-(1-.25**2)*np.exp(-np.maximum(t, 0)/5)
    ax.plot(t, 10*np.log10(p))
    ax.scatter(5, 10*np.log10(1-.9375/np.e), c=ORANGE, zorder=4)
    ax.axvline(5, ls="--", c=ORANGE, lw=1)
    save("power")

    ax = canvas("snr", "M2M4 estimator over 256-sample windows", "Injected SNR (dB)", "Estimated SNR (dB)")
    rng = np.random.default_rng(42)
    snr = np.arange(-8, 21)
    quantiles = []
    for db in snr:
        i, q = rng.normal(size=(2, 200, 256))*np.sqrt(10.**(-db/10)/2)
        p = (1+i)**2+q**2
        m2 = p.mean(axis=1)
        s = np.sqrt(np.maximum(0, 2*m2**2-(p*p).mean(axis=1)))
        valid = (s > 0) & (m2 > s)
        est = 10*np.log10(s[valid]/(m2[valid]-s[valid]))
        quantiles.append(np.percentile(est, [10, 50, 90]))
    lo, mid, hi = np.array(quantiles).T
    ax.fill_between(snr, lo, hi, color=BLUE, alpha=.18, label="10% to 90%")
    ax.plot(snr, mid, label="Median")
    ax.plot(snr, snr, "--", label="Injected value")
    ax.legend()
    save("snr")

    ax = canvas("correlator", "Detecting a seven-point sequence", "Window start k", "Normalized correlation")
    p = np.array([1, 1, 1, -1, -1, 1, -1])
    x = np.pad(2j*p, 12)
    norms = np.sqrt(np.convolve(abs(x)**2, np.ones(7), "valid")*7)
    scores = abs(np.correlate(x, p))/np.maximum(norms, 1e-12)
    impulse(ax, np.arange(len(scores)), scores)
    ax.axhline(.9, c=ORANGE, ls="--", label="Threshold 0.9")
    ax.set_xticks(np.arange(0, 25, 3))
    ax.legend()
    save("correlator")

    ax = canvas("goertzel", "Projecting a 2 kHz cosine over 40 samples", "Test frequency (kHz)", "Normalized power")
    n = np.arange(40)
    f = np.linspace(0, 4, 801)
    a = np.exp(-2j*np.pi*np.outer(f, n)/8) @ np.cos(np.pi*n/2)
    ax.plot(f, abs(a/40)**2)
    ax.scatter(2, .25, c=ORANGE, zorder=4)
    save("goertzel")


def prototype(n, fc, window):
    h = np.sinc(2*fc*(np.arange(n)-(n-1)/2))*window
    return h/h.sum()


def filters():
    ax = canvas("firdes", "Response of two 101-tap filters", "Frequency (kHz)", "Gain (dB)")
    for name, win, style in [("Rectangular", np.ones(101), "--"), ("Blackman", np.blackman(101), "-")]:
        h = prototype(101, .125, win)
        ax.plot(np.fft.rfftfreq(4096, 1/48), scale_db(np.fft.rfft(h, 4096)), style, label=name, lw=1.4)
    ax.set(xlim=(0, 14), ylim=(-105, 5))
    ax.legend(loc="lower left")
    save("firdes")

    ax = canvas("fir", "Filter and retain even indices", "Input index n", "Amplitude")
    x = np.array([2, 4, 0, 2, 0, 0])
    y = np.convolve(x, [.5, .5])[:6]
    ax.plot(x, "o--", label="Input")
    ax.plot(y, "s-", label="FIR")
    ax.scatter([0, 2, 4], y[::2], s=170, fc="none", ec=GREEN, lw=2.2, label="Retained")
    ax.legend()
    save("fir")

    for key, title in [("biquad", "De-emphasis unit step response"),
                       ("wbfm", "FM de-emphasis at 240 kS/s")]:
        step = key == "biquad"
        ax = canvas(key, title, "Time (µs)" if step else "Audio frequency (kHz)",
                    "Output" if step else "Gain (dB)")
        for tau, style in [(50, "-"), (75, "--")]:
            if step:
                t = np.arange(20)*1000/48
                y = 1-np.exp(-t/tau)
            else:
                t = np.linspace(0, 15, 200)
                p = np.exp(-1000/(240*tau))
                y = scale_db((1-p)/(1-p*np.exp(-2j*np.pi*t/240)))
            ax.plot(t, y, style, marker="o" if step else None, ms=4, label=f"{tau} µs")
        ax.legend()
        save(key)

    ax = canvas("cic", "Decimation by eight in three stages", "Input frequency (kHz)", "Magnitude response")
    f = np.linspace(0, 55, 350)
    y = abs(np.sinc(f/48)/np.sinc(f/384))**3
    a = 3*(1-1/64)/24
    ax.plot(f, y, "--", label="CIC only")
    ax.plot(f, y*(1+2*a*(1-np.cos(2*np.pi*f/48))), label="Compensated")
    ax.axvline(24, c=GREEN, ls=":", label="Output Nyquist")
    ax.legend()
    save("cic")

    ax = canvas("resample", "One sinusoid at two sample rates", "Time (µs)", "Amplitude")
    t = np.linspace(0, 500, 301)
    ax.plot(t, np.sin(2*np.pi*t/250), c=NAVY, lw=1)
    for fs, marker in [(48, "o"), (32, "x")]:
        t = 1000*np.arange(fs//2+1)/fs
        ax.scatter(t, np.sin(2*np.pi*t/250), marker=marker, s=60 if fs == 48 else 95,
                   label=f"{fs} kS/s", lw=2, zorder=3)
    ax.legend(loc="upper right", ncol=2)
    ax.set_ylim(-1.2, 1.56)
    save("resample")

    ax = canvas("hilbert", "Ideal quadrature for a 3 kHz tone", "Aligned sample index", "Amplitude")
    n = np.arange(33)
    ax.plot(n, np.cos(np.pi*n/8), "o-", ms=4, label="I · cosine")
    ax.plot(n, np.sin(np.pi*n/8), "s--", ms=4, label="Q · sine")
    ax.set(xticks=n[::4], ylim=(-1.2, 1.55))
    ax.legend(ncol=2)
    save("hilbert")

    ax = canvas("fft", "Forward transform of eight samples", "Bin index k", "Magnitude of X[k]")
    n = np.arange(8)
    x = np.exp(2j*np.pi*n/4)+.5*np.exp(-2j*np.pi*n/8)
    impulse(ax, n, abs(np.fft.fft(x)))
    ax.text(2.2, 7.7, "+2 kHz")
    ax.text(6.78, 4, "−1 kHz", ha="right")
    save("fft")

    ax = canvas("spectrum", "Two-sided Welch spectrum at 48 kS/s", "Frequency (kHz)", "Density (dB/Hz)")
    rng = np.random.default_rng(68)
    i, q = rng.normal(size=(2, 2176))
    x = np.exp(2j*np.pi*np.arange(2176)/16)+.25*(i+1j*q)
    w = np.hamming(256)
    windows = np.lib.stride_tricks.sliding_window_view(x, 256)[::128]*w
    p = abs(np.fft.fftshift(np.fft.fft(windows), axes=-1))**2/(48000*(w@w))
    f = np.arange(-128, 128)*48/256
    ax.plot(f, 10*np.log10(p[0]), lw=1, label="One segment")
    ax.plot(f, 10*np.log10(p.mean(axis=0)), label="Mean of 16 segments")
    ax.legend(loc="lower right")
    save("spectrum")

    ax = canvas("channelizer", "Four channels of an eight-channel bank", "Frequency (kHz)", "Magnitude response")
    h = prototype(129, 1/16, np.blackman(129))
    f = np.linspace(-44, 68, 901)
    for k, style in zip([-1, 0, 1, 2], ["-", "--", "-.", ":"]):
        y = np.exp(-2j*np.pi*np.outer((f-24*k)/192, np.arange(129))) @ h
        ax.plot(f, abs(y), style, label=f"Channel {k%8}")
    ax.legend(ncol=4, loc="upper center")
    ax.set_ylim(-.04, 1.35)
    save("channelizer")


def analog():
    t = sample_grid(3, 500)
    ax = canvas("am", "AM, 12 kHz carrier and 1 kHz message", "Time (ms)", "Amplitude")
    a = 1+.6*np.cos(2*np.pi*t)
    ax.plot(t, a*np.cos(24*np.pi*t), lw=1.5)
    ax.plot(t, a, c=ORANGE)
    ax.plot(t, -a, c=ORANGE)
    save("am")

    for key, title, fc, f, amps in [
        ("dsb-sc", "DSB-SC, two sidebands and no carrier line", 12, [11, 13], [.5, .5]),
        ("usb", "USB, translation to higher frequencies", 10, [11, 12.5], [1, .6]),
        ("lsb", "LSB, reversed frequency order", 10, [9, 7.5], [1, .6]),
    ]:
        ax = canvas(key, title, "Frequency (kHz)", "Relative amplitude")
        impulse(ax, f, amps)
        ax.axvline(fc, color=ORANGE, ls="--", label="Reference")
        ax.set(xlim=(fc-3, fc+3), ylim=(0, max(amps)*1.32))
        for pos, amp in zip(f, amps):
            ax.text(pos, amp*1.1, f"{pos:g} kHz", ha="center")
        ax.legend(loc="upper left" if key != "lsb" else "upper right")
        save(key)

    ax = canvas("cw", "CW, two keying durations", "Time (ms)", "Amplitude")
    t = sample_grid(60, 48)
    gate = ((5 <= t) & (t < 15)) | ((25 <= t) & (t < 55))
    ax.plot(t, gate*np.cos(2*np.pi*.7*t), lw=1.5, label="Audio")
    ax.plot(t, gate.astype(float), "--", label="Keying")
    ax.set_ylim(-1.16, 1.6)
    ax.legend(ncol=2)
    save("cw")

    ax = canvas("pm", "PM, crossing the phase limits", "Time (ms)", "Phase (rad)")
    t = sample_grid(2, 48)
    phase = 4*np.sin(2*np.pi*t)
    ax.plot(t, phase, label="Unwrapped phase")
    ax.scatter(t, np.angle(np.exp(1j*phase)), c=ORANGE, label="Principal argument", s=14, zorder=3)
    ax.set_ylim(-4.5, 6)
    ax.legend(ncol=2, loc="upper center")
    save("pm")

    ax = canvas("nbfm", "Narrowband FM, 2.5 kHz peak deviation", "Time (ms)", "Phase advance (rad)")
    t = sample_grid(2, 32)
    ax.plot(t, 2*np.pi*2.5/32*np.sin(2*np.pi*t), "o-", ms=4)
    save("nbfm")


def gray(k):
    return k ^ (k >> 1)


def constellations():
    ax = iq("bpsk", "BPSK, received sample and decision")
    ax.axvspan(0, 1.5, color=BLUE, alpha=.09)
    ax.scatter([1, -1], [0, 0], s=85, zorder=4)
    ax.scatter(.6, .2, marker="x", s=90, c=ORANGE, lw=2.8, zorder=4)
    ax.text(.6, .38, "r", color=ORANGE, ha="center", weight="bold")
    for x, bit in [(1, "0"), (-1, "1")]:
        ax.text(x, -.24, "bit "+bit, ha="center", weight="bold")
    save("bpsk")

    for key, title, order, phi in [("qpsk", "QPSK, Gray labeling", 4, np.pi/4),
                                   ("m-psk", "8-PSK, three bits per point", 8, 0)]:
        ax = iq(key, title)
        t = np.linspace(0, 2*np.pi, 257)
        ax.plot(np.cos(t), np.sin(t), ls=":", lw=1, c=GREEN)
        for i in range(order):
            z = np.exp(1j*(phi+2*np.pi*i/order))
            ax.scatter(z.real, z.imag, s=80, c=BLUE, zorder=4)
            ax.text(1.23*z.real, 1.23*z.imag, format(gray(i), "02b" if order == 4 else "03b"),
                    ha="center", va="center", weight="bold", bbox=dict(fc="white", ec="none", pad=1))
        save(key)

    ax = canvas("oqpsk", "OQPSK, half-cell offset", "Time in symbol periods T", "Component")
    stairs(ax, np.array([1, -1, 1, -1, -1, 1])/np.sqrt(2), label="I")
    q = np.array([1, -1, -1, 1, -1, 1])/np.sqrt(2)
    ax.step(np.arange(7)+.5, np.r_[q, q[-1]], where="post", ls="--", label="Delayed Q")
    ax.set(xticks=np.arange(0, 6.6, .5), ylim=(-1, 1.4))
    ax.legend(ncol=2)
    save("oqpsk")

    ax = canvas("dpsk", "DPSK, effect of a common rotation", "Symbol index", "Cumulative phase (°)")
    p = np.cumsum([0, 90, 0, -90, 180])
    ax.plot(p, "o-", label="0° reference")
    ax.plot(p+60, "s--", label="60° reference")
    ax.set(xticks=np.arange(5), yticks=np.arange(0, 241, 30))
    ax.legend()
    save("dpsk")

    ax = iq("pi4-dqpsk", "π/4-DQPSK, four +45° rotations")
    z = np.exp(1j*np.pi*np.arange(8)/4)
    for k in range(2):
        pts = z[k::2]
        ax.scatter(pts.real, pts.imag, marker=["o", "s"][k], s=85, zorder=4,
                   label=["Even positions", "Odd positions"][k])
    for i, v in enumerate(z[:5]):
        ax.text(1.23*v.real, 1.23*v.imag, str(i), va="center", ha="center",
                bbox=dict(fc="white", ec="none", pad=1))
        if i:
            ax.annotate("", (v.real, v.imag), (z[i-1].real, z[i-1].imag),
                        arrowprops=dict(arrowstyle="->", color=GREEN, shrinkA=6, shrinkB=6, lw=2))
    ax.legend(loc="center left", bbox_to_anchor=(1, .5))
    save("pi4-dqpsk")

    ax = iq("qam", "16-QAM, I bits followed by Q bits", 1.3)
    for i in range(4):
        for j in range(4):
            x, y = (2*np.array([i, j])-3)/np.sqrt(10)
            ax.scatter(x, y, color=ORANGE if (i, j) == (0, 2) else BLUE, s=55)
            ax.text(x, y+.14, f"{gray(i):02b}{gray(j):02b}", ha="center", fontsize=10)
    save("qam")

    ax = iq("apsk", "16-APSK, two rings with relative radii 1 and 3")
    for count, r, color in [(4, 1, BLUE), (12, 3, GREEN)]:
        radius = r/np.sqrt(7)
        ax.add_patch(plt.Circle((0, 0), radius, ec=color, fill=False, ls="--"))
        z = radius*np.exp(1j*np.pi*(2*np.arange(count)+1)/count)
        ax.scatter(z.real, z.imag, color=color, s=70, zorder=4, label=f"{count} points")
    ax.legend(loc="center left", bbox_to_anchor=(1, .5))
    save("apsk")


def cells(key, title, labels, ylabel="Level", ymin=-.15, ymax=1.45, xlabel="Time in symbols"):
    ax = canvas(key, title, xlabel, ylabel)
    ax.set(xlim=(-.05, len(labels)+.05), ylim=(ymin, ymax), xticks=range(len(labels)+1))
    for k, label in enumerate(labels):
        ax.text(k+.5, ymax-.105*(ymax-ymin), str(label), va="center", ha="center",
                color=GREEN, weight="bold", size=12)
    return ax


def frequency():
    levels = np.array([0, 2, 3, 1, 0, 3])
    ax = cells("fsk", "4-FSK, modulation index h = 0.25", levels, "Frequency (Hz)", -2200, 2900)
    stairs(ax, (2*levels-3)*600)
    ax.set_yticks([-1800, -600, 600, 1800])
    save("fsk")

    bits = np.array([1, 1, 0, 1, 0, 0])
    ax = cells("msk", "MSK, cumulative phase", bits, "Phase (rad)", -.35, 4.4)
    ax.plot(np.r_[0, np.cumsum(2*bits-1)]*np.pi/2, "o-")
    ax.set_yticks([0, np.pi/2, np.pi], ["0", "π/2", "π"])
    save("msk")

    for key, title, dev, bts in [
        ("gfsk", "GFSK, smoothing transitions", 4., [.5]),
        ("gmsk", "GMSK, frequency of an isolated bit", 2.4, [.3, .4, .5]),
    ]:
        bits = np.array([0, 0, 1, 0, 0, 1, 1, 0] if key == "gfsk" else [0, 0, 0, 1, 0, 0, 0])
        ax = canvas(key, title, "Time in symbols", "Frequency (kHz)")
        x = dev*(2*bits-1)
        stairs(ax, x, color=NAVY, ls=":", label="Command")
        t = np.arange(-200, 201)/100
        for bt, style, color in zip(bts, ["-", "--", "-."], PALETTE):
            g = np.exp(-2*(np.pi*bt*t)**2/np.log(2))
            y = np.convolve(np.pad(np.repeat(x, 100), 200, mode="edge"), g/g.sum(), "valid")
            ax.plot(sample_grid(len(x)), y, style, c=color, label=f"BT = {bt}")
        ax.set_ylim(-dev*1.18, dev*1.6)
        ax.legend(ncol=4, loc="upper center")
        save(key)

    for key, name, bits, f0, f1 in [
        ("bell-202", "Bell 202", [1, 0, 1, 0], 2200, 1200),
        ("v23", "V.23", [0, 1, 1, 0], 2100, 1300),
    ]:
        f = np.where(bits, f1, f0)
        ax = cells(key, f"{name}, audio tones at 1,200 baud", [f"{b}  ·  {v} Hz" for b, v in zip(bits, f)],
                   "Audio", -1.3, 1.55)
        phase = np.r_[0, np.cumsum(np.repeat(f, 40))]*2*np.pi/48000
        ax.plot(np.arange(161)/40, np.sin(phase))
        save(key)


def pulses():
    for key, title, labels in [
        ("ook", "OOK, transmitting seven bits", [1, 0, 1, 1, 0, 0, 1]),
        ("ask", "4-ASK, levels and thresholds", [0, 1, 2, 3, 1, 3, 2]),
        ("ppm", "4-PPM, one active slot out of four", [0, 2, 1]),
        ("pwm", "PWM, widths of two and five samples", [0, 1, 1, 0, 1]),
    ]:
        ax = cells(key, title, labels, "Envelope")
        if key in ("ook", "ask"):
            m = max(labels)
            y = np.array(labels)/m
            for v in (np.arange(m)+.5)/m:
                ax.axhline(v, c=ORANGE, ls="--", lw=1.3)
        else:
            n = 4 if key == "ppm" else 8
            y = np.concatenate([(np.arange(n) == k if key == "ppm" else np.arange(n) < [2, 5][k])
                                for k in labels]).astype(float)
            ax.set_xticks(np.arange(len(labels)*n)/n, minor=True)
            ax.grid(True, axis="x", which="minor", ls=":")
        stairs(ax, y, len(labels), color=BLUE)
        save(key)


def spreading():
    ax = canvas("dsss", "DSSS, cumulative correlation over four chips", "Received chip count", "Sum divided by 4")
    c = np.array([1, 1, -1, -1])
    d = np.array([1, -1, 1, -1])
    ax.plot(np.r_[0, np.cumsum(c*c)]/4, "o-", label="Same code")
    ax.plot(np.r_[0, np.cumsum(c*d)]/4, "s--", label="Orthogonal code")
    ax.set_xticks(range(5))
    ax.legend()
    save("dsss")

    ax = canvas("ofdm", "OFDM, copying the end of the block", "Sample index", "I channel")
    rng = np.random.default_rng(16)
    X = np.exp(1j*np.pi*(.25+.5*rng.integers(0, 4, 16)))
    X[::4] = 1
    x = np.fft.ifft(X, norm="ortho").real
    ax.plot(np.arange(-4, 16), np.r_[x[-4:], x], "o-", ms=5)
    for start, label, color in [(-4, "Prefix", ORANGE), (12, "Block end", GREEN)]:
        ax.axvspan(start-.5, start+3.5, alpha=.14, color=color, label=label)
    ax.set(xticks=range(-4, 16), xlim=(-4.5, 15.5))
    ax.legend(ncol=2)
    save("ofdm")

    ax = canvas("mfsk", "8-MFSK, spectrum after translation", "Tone index", "FFT magnitude")
    x = np.exp(2j*np.pi*1.5*np.arange(16)/16)
    y = x*np.exp(2j*np.pi*3.5*np.arange(16)/16)
    impulse(ax, np.arange(8), abs(np.fft.fft(y)[:8]))
    ax.text(5.2, 15, "Bin 5")
    save("mfsk")

    ax = canvas("css", "CSS, 37-chip shift at SF 7")
    ax.set_position([.094, .19, .36, .62])
    ax.set(xlabel="Chip index", ylabel="Frequency / B")
    n = np.arange(128)
    c = np.exp(1j*np.pi*n*(n/128-1))
    x = np.roll(c, -37)*c[37].conj()
    ax.plot(np.angle(x[1:]*np.conj(x[:-1]))/(2*np.pi), ".", markersize=4)
    other = ax.figure.add_axes([.587, .19, .36, .62])
    other.set(xlabel="Bin after demodulation", ylabel="FFT magnitude")
    other.grid(True)
    impulse(other, n, abs(np.fft.fft(x*c.conj())))
    other.set_xticks([0, 37, 64, 96, 127])
    save("css")


def line_codes():
    bits = np.array([1, 0, 1, 1, 0, 0, 1, 0])
    mark = np.cumsum(bits) % 2
    space = np.cumsum(1-bits) % 2
    for key, title, values in [
        ("nrz-l", "NRZ-L, normal and inverted polarity", bits),
        ("nrz-m", "NRZ-M, transition on one", mark),
        ("nrz-s", "NRZ-S, transition on zero", space),
        ("manchester-ieee", "IEEE 802.3 Manchester, rising edge for 1", bits),
        ("manchester-thomas", "Thomas Manchester, falling edge for 1", 1-bits),
        ("manchester-diff", "Differential Manchester, low reference", mark),
    ]:
        ax = cells(key, title, bits, xlabel="Time in bit periods")
        if key.startswith("manchester"):
            values = np.column_stack((1-values, values)).ravel()
            ax.set_xticks(np.arange(.5, 8), minor=True)
            ax.grid(True, axis="x", which="minor", ls=":", color=GREEN)
        if key == "nrz-l":
            stairs(ax, 1-values, 8, label="Inverted", color=ORANGE, ls="--")
            ax.legend(loc="center", bbox_to_anchor=(.375, .415))
        else:
            if key in ("nrz-m", "nrz-s", "manchester-diff"):
                ax.set_xlim(-.45, 8.05)
                ax.plot([-.4, 0, 0], [0, 0, values[0]], color=BLUE)
        stairs(ax, values, 8, color=BLUE)
        ax.set_yticks([0, 1])
        save(key)

    ax = canvas("differentiel", "Differences over eight positions", "Observation index", "Phase index")
    y = np.array([7, 0, 7, 2])
    ax.plot(y, "o-", ms=8)
    for k, v in enumerate(np.diff(y) % 8):
        ax.text(k+.5, 2+(y[k+1]+y[k])/2, f"Δ = {v}", color=ORANGE, ha="center", weight="bold")
    ax.set_xticks(range(4), ["Reference", "1", "2", "3"])
    ax.set_yticks(range(8))
    save("differentiel")

    ax = canvas("gray", "From position index to Gray label", diagram=True, height=3.5)
    for y, desc, encode in [(.74, "Binary", int), (.4, "Gray", gray)]:
        ax.text(.01, y, desc, va="center", weight="bold")
        band(ax, [format(encode(i), "03b") for i in range(8)], y=y, h=.25, left=.115,
             colors=[ORANGE if i in (3, 4) else BLUE for i in range(8)])
    ax.text(.5, .08, "From 3 to 4, three bits change in natural binary and only one in Gray code.", ha="center")
    save("gray")

    fields("ita2", "ITA2, two shift commands",
           ["11000\nA", "11011\nFIGS", "11101\n1", "00100\nSpace", "11111\nLTRS", "10011\nB"],
           "Printed output    A1 B", top="Elements in transmission order  →",
           colors=[BLUE, ORANGE, GREEN, GREEN, ORANGE, BLUE])
    fields("varicode", "Varicode, separating characters",
           ["1011\na", "00", "11\ne", "00", "1\nSpace", "00", "101\nt", "00"],
           "10 codeword bits   +   8 separator bits   =   18 bits",
           [4, 2, 2, 2, 2, 2, 3, 2], top="Orange blocks terminate the preceding character.",
           colors=[BLUE, ORANGE]*4)


def checks(key, title, H, labels, rows, highlight=None):
    ax = canvas(key, title, diagram=True, height=3.85)
    for i, label in enumerate(labels):
        x = .19+i*.116
        color = ORANGE if i == highlight else BLUE
        ax.text(x, .92, label, ha="center", weight="bold", color=color)
        for j, row in enumerate(H):
            y = .77-.19*j
            if i == 0:
                ax.text(.105, y, rows[j], ha="right", va="center")
            ax.add_patch(Rectangle((x-.054, y-.087), .108, .174, color=color if row[i] else "#ecf2f7"))
            ax.text(x, y, str(row[i]), ha="center", va="center",
                    color="white" if row[i] else NAVY, weight="bold")
    save(key)


def fec():
    ax = canvas("viterbi", "One-bit memory trellis and selected path", "Trellis step", "State")
    path = [0, 1, 0, 1, 0]
    for k in range(4):
        for a in range(2):
            for b in range(2):
                ax.plot([k, k+1], [a, b], c="#aec2ce", ls="--", lw=1.5)
        ax.text(k+.5, 1.24, "output "+["11", "10"][k%2], color=GREEN, ha="center", weight="bold")
    ax.plot(path, "o-", c=BLUE, ms=9, lw=3)
    ax.set(yticks=[0, 1], xticks=range(5), ylim=(-.2, 1.52))
    save("viterbi")

    columns = [3, 5, 6, 7, 1, 2, 4]
    checks("hamming", "Hamming (7,4), locating syndrome 5",
           [[(c >> r) & 1 for c in columns] for r in range(3)],
           [f"{kind} · {col}" for kind, col in zip(["D"]*4+["P"]*3, columns)],
           ["Weight 1", "Weight 2", "Weight 4"], 1)
    checks("ldpc", "LDPC, matrix of four parity checks",
           [[int(i in pos) for i in range(7)] for pos in [(0, 1, 3), (1, 2, 4), (0, 2, 5), (0, 1, 2, 6)]],
           [f"Bit {k}" for k in range(7)], ["C1", "C2", "C3", "C4"])

    ax = canvas("golay", "Golay (23,12), syndrome distribution", "Number of flipped bits", "Pattern count")
    counts = [1, 23, 253, 1771]
    ax.bar(range(4), counts, color=PALETTE, width=.53)
    for i, n in enumerate(counts):
        ax.text(i, n+45, str(n), ha="center", weight="bold")
    ax.set(ylim=(0, 1990), xticks=range(4))
    save("golay")

    ax = canvas("bch", "BCH (31,21), conjugate roots", diagram=True, height=3.2)
    for first, y, c in [(1, .77, BLUE), (3, .46, GREEN)]:
        vals = [str((first*2**i) % 31) for i in range(6)]
        band(ax, vals, y=y, h=.24, colors=[c]*5+[ORANGE])
    ax.text(.5, .13, "Double modulo 31 at each step. Orange marks the return to the first exponent.", ha="center")
    save("bch")

    ax = canvas("reed-solomon", "RS(204,188), guaranteed correction region",
                "Errors at unknown positions", "Known erasures")
    e = np.arange(9)
    ax.fill_between(e, 0, 16-2*e, color=BLUE, alpha=.12)
    ax.plot(e, 16-2*e, "o-", label="2e + s = 16")
    ax.scatter(5, 6, s=90, color=ORANGE, marker="D", label="5 errors and 6 erasures", zorder=4)
    ax.set(xticks=e, yticks=np.arange(0, 17, 2), ylim=(-.45, 17))
    ax.legend()
    save("reed-solomon")

    s = 1
    syndromes = []
    for _ in range(7):
        syndromes.insert(0, format(s, "03b"))
        s <<= 1
        if s & 8:
            s ^= 0b1011
    fields("crc", "Degree-three CRC, single-error lookup table",
           [f"Bit {i}\n{v}" for i, v in enumerate(syndromes)],
           "Flipping bit 3 leaves remainder 011.",
           top="Index from the most significant bit and corresponding syndrome",
           colors=[ORANGE if k == 3 else BLUE for k in range(7)])


def frames():
    fields("fixe", "Fixed 19-bit frame", ["10111000\n8 bits", "10001100001\n11 bits"],
           "Two-byte storage pads the payload with five trailing zeros.",
           [8, 11], top="B8 marker followed by data, no CRC")
    fields("variable", "Frame with byte count",
           ["AE\nMarker", "02\nLength", "AA\nData 1", "BB\nData 2"],
           "Three bytes returned    02  AA  BB", colors=[BLUE, ORANGE, GREEN, GREEN])
    ax = canvas("hdlc", "HDLC, protecting a 7E byte in the body", diagram=True, height=3.4)
    for y, desc, bits in [(.74, "Before", "01111110"), (.4, "After", "011111010")]:
        ax.text(.01, y, desc, va="center", weight="bold")
        band(ax, bits, y=y, h=.25, left=.115, right=.115+.098*len(bits),
             colors=[ORANGE if len(bits) == 9 and i == 6 else BLUE for i in range(len(bits))])
    ax.text(.5, .08, "The orange zero breaks the run after five ones. Flags stay unchanged.", ha="center")
    save("hdlc")
    fields("ccsds", "CCSDS, marker and telemetry frame",
           ["ASM\n4 bytes", "TM header\n6 bytes", "Info\n1", "FECF\n2 bytes"],
           "13 bytes transmitted, 9 in the TM frame and 7 delivered after verification.",
           [4, 6, 1, 2], top="1A CF FC 1D    ·    Randomization starts after the marker.")
    ax = canvas("rds-blocs", "RDS, the 104 bits of a group", diagram=True, height=3.4)
    for i, (name, offset) in enumerate(zip(["A", "B", "C or C′", "D"], ["0FC", "198", "168 or 350", "1B4"])):
        x = i/4
        ax.text(x+.125, .82, name, ha="center", weight="bold")
        band(ax, ["16 bits", "10 bits"], [16, 10], left=x+.004, right=x+.246, colors=[BLUE, GREEN], size=11)
        ax.text(x+.125, .23, offset, ha="center", color=GREEN)
    ax.text(.5, .04, "Blue shows data. Green shows checkwords and their hexadecimal offsets.", ha="center")
    save("rds-blocs")
    ax = canvas("mpeg-ts", "MPEG-TS, acquisition at the fifth marker", diagram=True, height=3)
    band(ax, [f"Packet {i+1}\n188 bytes" for i in range(4)], left=.054, right=.946,
         colors=[BLUE, GREEN]*2)
    for i, x in enumerate(np.linspace(.054, .946, 5)):
        ax.plot([x, x], [.31, .75], color=ORANGE, lw=2.5)
        ax.text(x, .82, "0x47", color=ORANGE, ha="center", weight="bold")
        ax.text(x, .16, str(i*188), ha="center")
    ax.text(.5, 0, "Byte index", ha="center")
    save("mpeg-ts")


def protocols():
    fields("ax25", "AX.25 UI, two addresses without relays",
           ["Destination\nAPRS", "Source\nN0CALL-1", "03", "F0", ">OK"],
           "7 + 7 address bytes, 1 control byte, 1 PID byte and 3 information bytes.",
           [7, 7, 1, 1, 3], top="Order of the 19 bytes after FCS and flag removal")
    fields("aprs", "APRS, reading an uncompressed position",
           ["!", "4903.50N", "/", "07201.75W", ">"],
           "Latitude +49.058333°       ·       Longitude −72.029167°",
           [1, 8, 1, 9, 1], top="Type     ·     Latitude     ·     Table     ·     Longitude     ·     Symbol",
           colors=[NAVY, BLUE, ORANGE, GREEN, VIOLET])
    fields("ads-b", "ADS-B DF17, the 112 frame bits",
           ["8D", "40621D\nICAO", "58C382D690C8AC\nME", "2863A7\nParity"],
           "The first byte contains 5 format bits and 3 capability bits.",
           [8, 24, 56, 24], top="8 bits    +    24 bits    +    56 bits    +    24 bits")
    fields("ais", "AIS, layout of a 168-bit type 1 message",
           ["38\nPrefix", "23\nNav.", "28\nLongitude", "27\nLatitude", "52\nOther fields"],
           "Bit offsets    0    ·    38    ·    61    ·    89    ·    116",
           [38, 23, 28, 27, 52], top="The prefix contains the type, repeat indicator and MMSI.")
    fields("rds", "RDS, assembling the program service name",
           ["0  ·  5241\nRA", "1  ·  4449\nDI", "2  ·  4F20\nO + space", "3  ·  464D\nFM"],
           "Full eight-character name    RADIO FM",
           top="Segment index and hexadecimal value of word D")


def overview():
    ax = canvas("chaine", "Radio reception, from capture to message", diagram=True, height=3.35)
    labels = ["1\nFront end", "2\nModulation", "3\nLine coding", "4\nChannel coding", "5\nFraming", "6\nProtocol"]
    band(ax, labels, y=.68, h=.36, colors=[NAVY, BLUE, GREEN, VIOLET, ORANGE, NAVY])
    for i, text in enumerate(["Filtered IQ", "Symbols", "Raw bits", "Corrected bits", "Frames", "Messages"]):
        ax.text((i+.5)/6, .35, text, ha="center", weight="bold")
    ax.text(.5, .09, "An analog link can deliver audio at layer 2.", ha="center")
    save("chaine")


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    formats()
    conditioning()
    measures()
    filters()
    analog()
    constellations()
    frequency()
    pulses()
    spreading()
    line_codes()
    fec()
    frames()
    protocols()
    overview()
    if made != set(PAGES) | {"chaine"}:
        raise ValueError(f"Check article and figure identifiers {made ^ (set(PAGES) | {'chaine'})}")
    print(f"{len(made)} figures in {OUT}")
