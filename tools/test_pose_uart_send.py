from __future__ import annotations

import io
import math
import os
import pty
import struct
import tempfile
import termios
import unittest
from contextlib import redirect_stderr, redirect_stdout
from unittest.mock import patch

try:
    from .pose_uart_send import (
        FrameError,
        SequenceDiagnostics,
        baud_constant,
        configure_serial,
        iter_frames,
        main,
        validate_frame,
        write_all,
    )
    from .pose_wire_reference import FRAME_LEN, CRC_OFFSET, crc16_ccitt_false, encode_sample
except ImportError:
    from pose_uart_send import (
        FrameError,
        SequenceDiagnostics,
        baud_constant,
        configure_serial,
        iter_frames,
        main,
        validate_frame,
        write_all,
    )
    from pose_wire_reference import FRAME_LEN, CRC_OFFSET, crc16_ccitt_false, encode_sample


def with_updated_crc(frame: bytes) -> bytes:
    updated = bytearray(frame)
    updated[CRC_OFFSET:FRAME_LEN] = struct.pack(
        "<H", crc16_ccitt_false(updated[:CRC_OFFSET])
    )
    return bytes(updated)


class PoseUartSenderTests(unittest.TestCase):
    def test_validates_and_reads_concatenated_frames(self):
        first = bytearray(encode_sample())
        second = bytearray(first)
        second[2] = (second[2] + 1) & 0xFF
        frames = list(iter_frames(io.BytesIO(bytes(first) + with_updated_crc(second))))
        self.assertEqual(len(frames), 2)
        self.assertEqual(validate_frame(frames[0]), 7)
        self.assertEqual(validate_frame(frames[1]), 8)

    def test_rejects_partial_trailing_frame(self):
        with self.assertRaisesRegex(FrameError, "truncated input"):
            list(iter_frames(io.BytesIO(encode_sample() + b"\x55\xaa")))

    def test_rejects_bad_sync_and_crc(self):
        frame = bytearray(encode_sample())
        frame[0] = 0
        with self.assertRaisesRegex(FrameError, "sync"):
            validate_frame(bytes(frame))

        frame = bytearray(encode_sample())
        frame[20] ^= 1
        with self.assertRaisesRegex(FrameError, "CRC mismatch"):
            validate_frame(bytes(frame))

    def test_rejects_reserved_status_and_non_finite_values(self):
        frame = bytearray(encode_sample())
        frame[3] |= 0x80
        with self.assertRaisesRegex(FrameError, "reserved status"):
            validate_frame(with_updated_crc(frame))

        frame = bytearray(encode_sample())
        struct.pack_into("<f", frame, 12, math.nan)
        with self.assertRaisesRegex(FrameError, "non-finite"):
            validate_frame(with_updated_crc(frame))

    def test_rejects_degenerate_quaternion(self):
        frame = bytearray(encode_sample())
        struct.pack_into("<4f", frame, 24, 0.0, 0.0, 0.0, 0.0)
        with self.assertRaisesRegex(FrameError, "degenerate quaternion"):
            validate_frame(with_updated_crc(frame))

    def test_sequence_diagnostics_uses_wrapping_half_range(self):
        diag = SequenceDiagnostics()
        for seq in (254, 255, 1, 1, 0):
            diag.observe(seq)
        self.assertEqual(diag.high_water, 1)
        self.assertEqual(diag.missing, 1)
        self.assertEqual(diag.duplicates, 1)
        self.assertEqual(diag.out_of_order, 1)

    def test_write_all_handles_would_block_and_partial_writes(self):
        actions = [BlockingIOError(), 2, 2, 2]
        written = bytearray()

        def writer(_fd, remaining):
            action = actions.pop(0)
            if isinstance(action, BaseException):
                raise action
            written.extend(remaining[:action])
            return action

        def waiter(_readable, writable, _exceptional, _timeout):
            return [], writable, []

        count = write_all(9, b"abcdef", 1.0, writer=writer, waiter=waiter)
        self.assertEqual(count, 6)
        self.assertEqual(bytes(written), b"abcdef")
        self.assertEqual(actions, [])

    def test_write_all_fails_when_fd_never_becomes_writable(self):
        def writer(_fd, _remaining):
            raise BlockingIOError()

        def waiter(_readable, _writable, _exceptional, _timeout):
            return [], [], []

        with self.assertRaises(TimeoutError):
            write_all(9, b"frame", 1.0, writer=writer, waiter=waiter)


    def test_configures_raw_8n1_on_linux_pseudoterminal(self):
        master, slave = pty.openpty()
        original = None
        try:
            original = configure_serial(slave, 115200, "none")
            settings = termios.tcgetattr(slave)
            self.assertEqual(settings[0], 0)
            self.assertEqual(settings[1], 0)
            self.assertEqual(settings[3], 0)
            self.assertEqual(settings[2] & termios.CSIZE, termios.CS8)
            self.assertEqual(settings[2] & termios.PARENB, 0)
            self.assertEqual(settings[2] & termios.CSTOPB, 0)
            self.assertTrue(settings[2] & termios.CLOCAL)
            self.assertTrue(settings[2] & termios.CREAD)
            self.assertEqual(settings[4], termios.B115200)
            self.assertEqual(settings[5], termios.B115200)
            self.assertEqual(settings[6][termios.VMIN], 0)
            self.assertEqual(settings[6][termios.VTIME], 0)
            if hasattr(termios, "CRTSCTS"):
                self.assertEqual(settings[2] & termios.CRTSCTS, 0)
        finally:
            if original is not None:
                termios.tcsetattr(slave, termios.TCSANOW, original)
            os.close(master)
            os.close(slave)

    def test_configures_xonxoff_when_explicitly_requested(self):
        master, slave = pty.openpty()
        original = None
        try:
            original = configure_serial(slave, 115200, "xonxoff")
            settings = termios.tcgetattr(slave)
            self.assertEqual(
                settings[0] & (termios.IXON | termios.IXOFF),
                termios.IXON | termios.IXOFF,
            )
        finally:
            if original is not None:
                termios.tcsetattr(slave, termios.TCSANOW, original)
            os.close(master)
            os.close(slave)


    def test_dry_run_cli_validates_a_golden_frame_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "frames.bin")
            with open(path, "wb") as stream:
                stream.write(encode_sample())

            output = io.StringIO()
            with redirect_stdout(output):
                status = main(["--dry-run", "--input", path, "--baud", "2000000"])

        self.assertEqual(status, 0)
        self.assertIn("validated_frames=1 bytes=54", output.getvalue())
        self.assertIn("first_seq=7 last_seq=7", output.getvalue())
        self.assertIn("theoretical_8n1_wire_ms=0.270", output.getvalue())

    def test_cli_writes_a_validated_frame_to_a_linux_pseudoterminal(self):
        master, slave = pty.openpty()
        try:
            device = os.ttyname(slave)
            with tempfile.TemporaryDirectory() as directory:
                path = os.path.join(directory, "frames.bin")
                expected = encode_sample()
                with open(path, "wb") as stream:
                    stream.write(expected)

                output = io.StringIO()
                with redirect_stdout(output):
                    status = main(
                        [
                            "--device",
                            device,
                            "--baud",
                            "115200",
                            "--input",
                            path,
                        ]
                    )

            self.assertEqual(status, 0, output.getvalue())
            received = bytearray()
            while len(received) < FRAME_LEN:
                received.extend(os.read(master, FRAME_LEN - len(received)))
            self.assertEqual(bytes(received), expected)
            self.assertIn("submitted_frames=1 bytes=54", output.getvalue())
        finally:
            os.close(master)
            os.close(slave)


    def test_inter_frame_delay_runs_only_between_frames(self):
        first = encode_sample()
        second = bytearray(first)
        second[2] = 8
        second = with_updated_crc(second)

        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "frames.bin")
            with open(path, "wb") as stream:
                stream.write(first + second)

            with patch("time.sleep") as sleep:
                with redirect_stdout(io.StringIO()):
                    status = main(
                        [
                            "--dry-run",
                            "--input",
                            path,
                            "--inter-frame-delay-us",
                            "500",
                        ]
                    )

        self.assertEqual(status, 0)
        sleep.assert_called_once_with(0.0005)

    def test_unknown_baud_is_rejected(self):
        with self.assertRaisesRegex(FrameError, "not exposed"):
            baud_constant(123_457)

    def test_cli_rejects_nonpositive_baud_before_opening_a_device(self):
        with redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit) as raised:
                main(["--dry-run", "--baud", "0"])
        self.assertEqual(raised.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
