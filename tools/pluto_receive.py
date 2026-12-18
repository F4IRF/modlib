#!/usr/bin/env python3
"""Tune Pluto RX1 off center, stream a finite capture to pluto_rx and restore the RX LO.

Requires libiio 0.x. Keeps the physical radio clock, bandwidth and gain.
An optional temporary rate selects an advertised RX stream decimation.
No transmitter access. Run the Rust example with --plan for offline planning.
"""
import argparse
import ctypes as c
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
DECODER = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/examples/pluto_rx"
RATES = dict(ax25=48000, aprs=48000, ais=76800, rds=228000, adsb=2000000)
PAIRS = 65536
# The device can quantize a requested frequency by a few Hz. A larger
# discrepancy may indicate a failed tune or a concurrent settings change.
MAX_LO_ERROR_HZ = 10


class Format(c.Structure):
    """Prefix of libiio 0.x iio_data_format through repeat."""
    _fields_ = [
        ("length", c.c_uint), ("bits", c.c_uint), ("shift", c.c_uint),
        ("signed", c.c_bool), ("full", c.c_bool), ("big_endian", c.c_bool),
        ("scaled", c.c_bool), ("scale", c.c_double), ("repeat", c.c_uint),
    ]


def library():
    lib = c.CDLL("libiio.so.0", use_errno=True)
    ptr, text, integer = c.c_void_p, c.c_char_p, c.c_longlong
    signatures = {
        "create_context_from_uri": (ptr, text),
        "context_destroy": (None, ptr),
        "context_set_timeout": (c.c_int, ptr, c.c_uint),
        "context_get_attr_value": (text, ptr, text),
        "context_find_device": (ptr, ptr, text),
        "device_find_channel": (ptr, ptr, text, c.c_bool),
        "channel_attr_read": (c.c_ssize_t, ptr, text, ptr, c.c_size_t),
        "channel_attr_read_longlong": (c.c_int, ptr, text, c.POINTER(integer)),
        "channel_attr_write_longlong": (c.c_int, ptr, text, integer),
        "channel_get_data_format": (c.POINTER(Format), ptr),
        "channel_get_index": (c.c_long, ptr),
        "channel_enable": (None, ptr),
        "channel_disable": (None, ptr),
        "device_create_buffer": (ptr, ptr, c.c_size_t, c.c_bool),
        "buffer_destroy": (None, ptr),
        "buffer_step": (c.c_ssize_t, ptr),
        "buffer_refill": (c.c_ssize_t, ptr),
        "buffer_start": (ptr, ptr),
        "buffer_end": (ptr, ptr),
    }
    for name, (result, *args) in signatures.items():
        fn = getattr(lib, "iio_" + name)
        fn.restype, fn.argtypes = result, args
    return lib


def checked(n):
    if n < 0:
        raise OSError(-n, os.strerror(-n))
    return n


def required(handle, name):
    if not handle:
        raise OSError(f"{name} unavailable ({os.strerror(c.get_errno())})")
    return handle


def stream_blocks(lib, buf, sink, blocks, fs):
    """Overlap blocking IIO reads with decoder writes, at most one write in flight."""
    pending = None
    with ThreadPoolExecutor(max_workers=1) as writer:
        for index in range(blocks):
            n = checked(lib.iio_buffer_refill(buf))
            start = required(lib.iio_buffer_start(buf), "RX block")
            if n != 4 * PAIRS or lib.iio_buffer_end(buf) != start + n:
                raise ValueError("Incomplete RX block")
            if index == 0:
                first = time.monotonic()
            if pending is not None:
                pending.result()
            # IIO reuses the buffer on refill. Copy it before handing it off.
            pending = writer.submit(sink.write, c.string_at(start, n))
        if pending is not None:
            pending.result()
    if blocks >= 8:
        elapsed = time.monotonic() - first
        nominal = (blocks - 1) * PAIRS / fs
        if elapsed > nominal * 1.10:
            print(f"RX took {elapsed:.3f}s for {nominal:.3f}s of IQ after the first block. "
                  "Possible gaps. Check USB throughput and RX stream rate.", file=sys.stderr)


def receive(lib, args):
    with ExitStack() as cleanup:
        ctx = required(lib.iio_create_context_from_uri(args.uri.encode()), args.uri)
        cleanup.callback(lib.iio_context_destroy, ctx)
        checked(lib.iio_context_set_timeout(ctx, 4000))
        model = lib.iio_context_get_attr_value(ctx, b"hw_model") or b""
        if b"pluto" not in model.lower():
            raise ValueError("Expected a PlutoSDR")
        phy = required(lib.iio_context_find_device(ctx, b"ad9361-phy"), "PHY")
        adc = required(lib.iio_context_find_device(ctx, b"cf-ad9361-lpc"), "ADC")
        lo = required(lib.iio_device_find_channel(phy, b"altvoltage0", True), "RX LO")
        rx = required(lib.iio_device_find_channel(phy, b"voltage0", False), "RX1")

        def read(ch, name):
            value = c.c_longlong()
            checked(lib.iio_channel_attr_read_longlong(ch, name, c.byref(value)))
            return value.value

        def tune(hz, tolerance=0):
            checked(lib.iio_channel_attr_write_longlong(lo, b"frequency", hz))
            actual = read(lo, b"frequency")
            if abs(actual - hz) > tolerance:
                raise ValueError(f"RX LO readback {actual} Hz differs from {hz} Hz")
            return actual

        iq = [required(lib.iio_device_find_channel(adc, f"voltage{i}".encode(), False), "IQ")
              for i in range(2)]
        # The RX stream can be decimated inside the FPGA. Its rate, not
        # the shared AD9361 clock, determines the samples sent to pluto_rx.
        def stream_rate():
            rates = [read(ch, b"sampling_frequency") for ch in iq]
            if rates[0] != rates[1] or rates[0] <= 0:
                raise ValueError(f"Inconsistent RX sample rates {rates}")
            return rates[0]

        def set_stream_rate(hz):
            checked(lib.iio_channel_attr_write_longlong(iq[0], b"sampling_frequency", hz))
            if stream_rate() != hz:
                raise ValueError(f"RX stream rate differs from {hz} Hz")

        original_rate = stream_rate()
        fs = original_rate if args.rx_rate is None else args.rx_rate
        if fs != original_rate:
            buf = c.create_string_buffer(512)
            n = checked(lib.iio_channel_attr_read(
                iq[0], b"sampling_frequency_available", buf, len(buf)))
            if n >= len(buf) or fs <= 0 or fs not in map(int, buf.value.split()):
                raise ValueError(f"Unsupported RX rate {fs}, device offers {buf.value!r}")
        original = read(lo, b"frequency")
        cmd = [DECODER, args.mode, str(fs), str(args.signal_hz)]
        if args.offset is not None:
            cmd.append(str(args.offset))
        bandwidth = read(rx, b"rf_bandwidth")

        def plan():
            frequency = int(subprocess.check_output([DECODER, "--plan", *cmd[1:]]))
            width = 2 * abs(args.signal_hz - frequency) + RATES[args.mode]
            if width > bandwidth:
                raise ValueError(f"RX analog bandwidth must cover at least {width} Hz")
            return frequency

        desired = plan()
        if read(lo, b"powerdown"):
            raise ValueError("RX LO is off")
        if fs != original_rate:
            cleanup.callback(set_stream_rate, original_rate)
            set_stream_rate(fs)
        for i, ch in enumerate(iq):
            fmt = required(lib.iio_channel_get_data_format(ch), "ADC format").contents
            if (lib.iio_channel_get_index(ch), fmt.bits, fmt.length, fmt.shift, fmt.signed,
                    fmt.big_endian, fmt.repeat) != (i, 12, 16, 0, True, False, 1):
                raise ValueError("Expected RX1 little-endian S12/16 IQ")
            lib.iio_channel_enable(ch)
            cleanup.callback(lib.iio_channel_disable, ch)
        if desired != original:
            cleanup.callback(tune, original)
            actual = tune(desired, MAX_LO_ERROR_HZ)
            if actual != desired:
                # Check both Nyquist/LO guards and analog bandwidth again.
                # Always pass the measured signed offset to the DSP.
                cmd[4:] = [str(args.signal_hz - actual)]
                if plan() != actual:
                    raise ValueError("Inconsistent RX channel plan after tuning")
        buf = required(lib.iio_device_create_buffer(adc, PAIRS, False), "RX buffer")
        cleanup.callback(lib.iio_buffer_destroy, buf)
        if lib.iio_buffer_step(buf) != 4:
            raise ValueError("Invalid IQ stride")
        with subprocess.Popen(cmd, stdin=subprocess.PIPE) as decoder:
            stream_blocks(lib, buf, decoder.stdin, args.blocks, fs)
        if decoder.returncode:
            raise subprocess.CalledProcessError(decoder.returncode, cmd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=RATES)
    parser.add_argument("signal_hz", type=int)
    parser.add_argument("--offset", type=int, help="signal minus RX LO in Hz")
    parser.add_argument("--rx-rate", type=int,
                        help="temporary RX stream rate in Hz from the ADC's list of available rates")
    parser.add_argument("--uri", default="ip:192.168.2.1")
    parser.add_argument("--blocks", type=int, default=128, help="number of 65536-pair RX blocks")
    options = parser.parse_args()
    if options.blocks <= 0:
        parser.error("--blocks must be positive")
    try:
        receive(library(), options)
    except (AttributeError, OSError, ValueError, subprocess.SubprocessError) as err:
        parser.exit(1, f"RX failed — {err}\n")
