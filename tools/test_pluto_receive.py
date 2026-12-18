"""Offline checks for Pluto RX tuning and cleanup with an emulated IIO context."""
import ctypes as c
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

import pluto_receive as rx


class TuneTest(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(mode="rds", signal_hz=100_000_000, offset=None,
                                    uri="ip:dummy", blocks=1, rx_rate=None)
        self.lib = lib = Mock()
        lib.iio_context_set_timeout.return_value = 0
        lib.iio_context_get_attr_value.return_value = b"PlutoSDR"
        lib.iio_context_find_device.side_effect = lambda _, name: name
        lib.iio_device_find_channel.side_effect = lambda dev, name, output: (dev, name, output)
        self.lo = (b"ad9361-phy", b"altvoltage0", True)
        self.hz = 2_400_000_000
        self.width = 4_608_000
        self.error_hz = 0
        self.fs = 4_607_999
        self.adc = (b"cf-ad9361-lpc", b"voltage0", False)
        lib.iio_channel_attr_read.side_effect = self.available
        lib.iio_channel_attr_read_longlong.side_effect = self.read
        lib.iio_channel_attr_write_longlong.side_effect = self.write
        lib.iio_channel_get_index.side_effect = lambda ch: int(ch[1][-1:])
        lib.iio_channel_get_data_format.return_value = c.pointer(
            rx.Format(length=16, bits=12, signed=True, repeat=1))
        lib.iio_buffer_step.return_value = 4
        self.buf = c.create_string_buffer(4 * rx.PAIRS)
        lib.iio_buffer_start.return_value = c.addressof(self.buf)
        lib.iio_buffer_end.return_value = c.addressof(self.buf) + len(self.buf)
        lib.iio_buffer_refill.return_value = len(self.buf)

    def available(self, ch, attr, buf, size):
        self.assertEqual((ch, attr), (self.adc, b"sampling_frequency_available"))
        buf.value = b"30720000 3840000 "
        return len(buf.value)

    def read(self, channel, name, out):
        c.cast(out, c.POINTER(c.c_longlong))[0] = {
            b"frequency": self.hz, b"sampling_frequency": self.fs if channel[0] == self.adc[0] else 30_720_000,
            b"rf_bandwidth": self.width, b"powerdown": 0,
        }[name]
        return 0

    def write(self, ch, attr, hz):
        if ch == self.adc:
            self.assertEqual(attr, b"sampling_frequency")
            self.fs = hz
            return 0
        self.assertEqual((ch, attr), (self.lo, b"frequency"))
        self.hz = hz if hz == 2_400_000_000 else hz + self.error_hz
        return 0

    def test_stream_rate_selected_and_restored_on_io_error(self):
        self.fs = 30_720_000
        self.args.rx_rate = 3_840_000
        self.lib.iio_buffer_refill.return_value = -5
        with patch.object(rx.subprocess, "check_output", return_value=b"99760000") as plan, \
             patch.object(rx.subprocess, "Popen"), self.assertRaises(OSError):
            rx.receive(self.lib, self.args)
        plan.assert_called_once_with([rx.DECODER, "--plan", "rds", "3840000", "100000000"])
        self.assertEqual(self.fs, 30_720_000)
        self.assertEqual(self.hz, 2_400_000_000)
        self.assertEqual(self.lib.iio_channel_attr_write_longlong.call_args_list, [
            call(self.adc, b"sampling_frequency", 3_840_000),
            call(self.lo, b"frequency", 99_760_000),
            call(self.lo, b"frequency", 2_400_000_000),
            call(self.adc, b"sampling_frequency", 30_720_000)])

    def test_unsupported_stream_rate_is_rejected_before_tuning(self):
        self.args.rx_rate = 2_000_000
        with self.assertRaisesRegex(ValueError, "Unsupported RX rate"):
            rx.receive(self.lib, self.args)
        self.lib.iio_channel_attr_write_longlong.assert_not_called()

    def test_reused_iio_buffer_keeps_block_order_and_warns_on_slow_reads(self):
        sink = Mock()
        data = iter(range(8))

        def refill(_):
            self.buf[0] = next(data)
            return len(self.buf)

        self.lib.iio_buffer_refill.side_effect = refill
        with patch.object(rx.time, "monotonic", side_effect=[0., 1.]), \
             patch("sys.stderr") as err:
            rx.stream_blocks(self.lib, self.buf, sink, 8, 30_720_000)
        self.assertEqual([x.args[0][0] for x in sink.write.call_args_list], list(range(8)))
        self.assertIn("Possible gaps", err.write.call_args_list[0].args[0])

    def test_decoder_pipe_failure_restores_radio(self):
        self.fs = 30_720_000
        self.args.rx_rate = 3_840_000
        with patch.object(rx.subprocess, "check_output", return_value=b"99760000"), \
             patch.object(rx.subprocess, "Popen") as process, self.assertRaises(BrokenPipeError):
            process.return_value.__enter__.return_value.stdin.write.side_effect = BrokenPipeError()
            rx.receive(self.lib, self.args)
        self.lib.iio_buffer_destroy.assert_called_once()
        self.assertEqual(self.hz, 2_400_000_000)
        self.assertEqual(self.fs, 30_720_000)

    def test_receive_and_restore(self):
        with patch.object(rx.subprocess, "check_output", return_value=b"99712000\n") as plan, \
             patch.object(rx.subprocess, "Popen") as process:
            proc = process.return_value.__enter__.return_value
            proc.returncode = 0
            rx.receive(self.lib, self.args)
            cmd = [rx.DECODER, "rds", "4607999", "100000000"]
            plan.assert_called_once_with([rx.DECODER, "--plan", *cmd[1:]])
            process.assert_called_once_with(cmd, stdin=rx.subprocess.PIPE)
            proc.stdin.write.assert_called_once_with(bytes(self.buf))
        self.assertEqual(self.lib.iio_channel_attr_write_longlong.call_args_list, [
            call(self.lo, b"frequency", 99_712_000), call(self.lo, b"frequency", 2_400_000_000)])
        self.lib.iio_buffer_destroy.assert_called_once()
        self.lib.iio_context_destroy.assert_called_once()

    def test_quantized_lo_rechecks_and_corrects_both_signs(self):
        for offset, error in [(288_000, -2), (-288_000, 3)]:
            with self.subTest(offset=offset):
                self.args.offset = offset
                self.error_hz = error
                desired = self.args.signal_hz - offset
                with patch.object(rx.subprocess, "check_output",
                                  side_effect=[desired, desired + error]) as plan, \
                     patch.object(rx.subprocess, "Popen") as process:
                    process.return_value.__enter__.return_value.returncode = 0
                    rx.receive(self.lib, self.args)
                    cmd = [rx.DECODER, "rds", "4607999", "100000000", str(offset - error)]
                    plan.assert_called_with([rx.DECODER, "--plan", *cmd[1:]])
                    process.assert_called_once_with(cmd, stdin=rx.subprocess.PIPE)
                self.assertEqual(self.hz, 2_400_000_000)

    def test_quantization_cannot_exceed_analog_bandwidth(self):
        self.error_hz = -2
        self.width = 804_000
        with patch.object(rx.subprocess, "check_output", side_effect=[99_712_000, 99_711_998]), \
             self.assertRaisesRegex(ValueError, "bandwidth"):
            rx.receive(self.lib, self.args)
        self.lib.iio_device_create_buffer.assert_not_called()
        self.assertEqual(self.hz, 2_400_000_000)

    def test_failed_tune_aborts_capture_and_restores_lo(self):
        self.error_hz = 100_000
        with patch.object(rx.subprocess, "check_output", return_value=b"99712000"), \
             self.assertRaisesRegex(ValueError, "readback"):
            rx.receive(self.lib, self.args)
        self.lib.iio_device_create_buffer.assert_not_called()
        self.assertEqual(self.hz, 2_400_000_000)

    def test_restore_after_buffer_error(self):
        self.lib.iio_device_create_buffer.return_value = None
        with patch.object(rx.subprocess, "check_output", return_value=b"99712000"), \
             self.assertRaises(OSError):
            rx.receive(self.lib, self.args)
        self.assertEqual(self.hz, 2_400_000_000)
        self.assertEqual(self.lib.iio_channel_attr_write_longlong.call_count, 2)

    def test_narrow_front_end_rejected_before_tuning(self):
        self.width = 500_000
        with patch.object(rx.subprocess, "check_output", return_value=b"99712000"), \
             self.assertRaises(ValueError):
            rx.receive(self.lib, self.args)
        self.lib.iio_channel_attr_write_longlong.assert_not_called()


if __name__ == "__main__":
    unittest.main()
