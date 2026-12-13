#!/usr/bin/env python3
"""Send pre-encoded pose-v1 frames to a Linux UART.

Input is a raw concatenation of 54-byte frames produced by quest-pose-wire's
encode_frame(). This program validates and transports frames; it is not a
second serializer and it does not implement a receiver or MCU acknowledgement.
"""
from __future__ import annotations

import argparse
import errno
import math
import os
import select
import struct
import sys
import time
from typing import BinaryIO, Callable, Optional

try:
    import termios
except ImportError:  # pragma: no cover - this utility targets Linux
    termios = None  # type: ignore[assignment]

try:
    from .pose_wire_reference import CRC_OFFSET, FRAME_LEN, SYNC, crc16_ccitt_false
except ImportError:  # direct execution as tools/pose_uart_send.py
    from pose_wire_reference import CRC_OFFSET, FRAME_LEN, SYNC, crc16_ccitt_false


class FrameError(ValueError):
    """Input is not a valid fixed-length pose-v1 frame stream."""


def validate_frame(frame: bytes) -> int:
    """Validate a single pose-v1 frame and return its sequence number."""
    if len(frame) != FRAME_LEN:
        raise FrameError(f"expected {FRAME_LEN} bytes, got {len(frame)}")
    if frame[:2] != SYNC:
        raise FrameError(f"invalid sync word {frame[:2].hex(' ')}")

    status = frame[3]
    if status & 0xFC:
        raise FrameError(f"reserved status bits are set: 0x{status:02x}")

    scalars = struct.unpack_from("<10f", frame, 12)
    if not all(math.isfinite(value) for value in scalars):
        raise FrameError("pose frame contains a non-finite scalar")
    quaternion = scalars[3:7]
    if sum(value * value for value in quaternion) <= 1.0e-12:
        raise FrameError("pose frame contains a degenerate quaternion")

    stored_crc = int.from_bytes(frame[CRC_OFFSET:FRAME_LEN], "little")
    calculated_crc = crc16_ccitt_false(frame[:CRC_OFFSET])
    if stored_crc != calculated_crc:
        raise FrameError(
            f"CRC mismatch: frame has 0x{stored_crc:04x}, "
            f"calculated 0x{calculated_crc:04x}"
        )
    return frame[2]


def read_exact(stream: BinaryIO, size: int) -> bytes:
    """Read up to size bytes, tolerating short reads from pipes."""
    data = bytearray()
    while len(data) < size:
        chunk = stream.read(size - len(data))
        if not chunk:
            break
        data.extend(chunk)
    return bytes(data)


def iter_frames(stream: BinaryIO):
    """Yield validated fixed-size frames; reject trailing partial input."""
    frame_index = 0
    while True:
        frame = read_exact(stream, FRAME_LEN)
        if not frame:
            return
        frame_index += 1
        if len(frame) != FRAME_LEN:
            raise FrameError(
                f"frame {frame_index}: truncated input ({len(frame)} of "
                f"{FRAME_LEN} bytes)"
            )
        try:
            validate_frame(frame)
        except FrameError as exc:
            raise FrameError(f"frame {frame_index}: {exc}") from exc
        yield frame


class SequenceDiagnostics:
    """Track wrapping u8 sequence gaps using the Rust half-range rule."""

    def __init__(self) -> None:
        self.high_water: Optional[int] = None
        self.missing = 0
        self.duplicates = 0
        self.out_of_order = 0

    def observe(self, sequence: int) -> None:
        if not 0 <= sequence <= 0xFF:
            raise ValueError("sequence must fit in u8")
        if self.high_water is None:
            self.high_water = sequence
            return

        delta = (sequence - self.high_water) & 0xFF
        if delta == 0:
            self.duplicates += 1
        elif delta <= 127:
            self.missing += delta - 1
            self.high_water = sequence
        else:
            self.out_of_order += 1


class TransferStats:
    def __init__(self) -> None:
        self.frames = 0
        self.bytes = 0
        self.first_sequence: Optional[int] = None
        self.last_sequence: Optional[int] = None
        self.sequence = SequenceDiagnostics()

    def record(self, frame: bytes) -> None:
        seq = frame[2]
        if self.first_sequence is None:
            self.first_sequence = seq
        self.last_sequence = seq
        self.sequence.observe(seq)
        self.frames += 1
        self.bytes += len(frame)


def baud_constant(baud: int) -> int:
    if termios is None:
        raise FrameError("termios is unavailable; run this utility on Linux")
    value = getattr(termios, f"B{baud}", None)
    if value is None:
        raise FrameError(
            f"baud rate {baud} is not exposed by this system's termios module"
        )
    return value


def configure_serial(fd: int, baud: int, flow_control: str):
    """Set raw 8N1 mode and return the previous termios attributes."""
    if termios is None:
        raise FrameError("termios is unavailable; run this utility on Linux")

    speed = baud_constant(baud)
    original = termios.tcgetattr(fd)
    settings = termios.tcgetattr(fd)

    # Raw byte transport: no canonical mode, echo, signal processing or
    # newline conversion. Binary XON/XOFF is opt-in because pose bytes can
    # naturally contain those control values.
    settings[0] = 0
    if flow_control == "xonxoff":
        settings[0] |= termios.IXON | termios.IXOFF
    settings[1] = 0

    clear_flags = termios.CSIZE | termios.PARENB | termios.CSTOPB
    rtscts_flag = getattr(termios, "CRTSCTS", None)
    if rtscts_flag is not None:
        clear_flags |= rtscts_flag
    settings[2] &= ~clear_flags
    settings[2] |= termios.CS8 | termios.CLOCAL | termios.CREAD
    if flow_control == "rtscts":
        if rtscts_flag is None:
            raise FrameError("RTS/CTS flow control is unavailable on this system")
        settings[2] |= rtscts_flag
    elif flow_control not in ("none", "xonxoff"):
        raise FrameError(f"unsupported flow-control mode: {flow_control}")

    settings[3] = 0
    settings[4] = speed
    settings[5] = speed
    control_chars = list(settings[6])
    control_chars[termios.VMIN] = 0
    control_chars[termios.VTIME] = 0
    settings[6] = control_chars

    termios.tcsetattr(fd, termios.TCSANOW, settings)
    return original


def write_all(
    fd: int,
    data: bytes,
    timeout_s: float,
    writer: Optional[Callable[[int, bytes], int]] = None,
    waiter: Optional[Callable] = None,
) -> int:
    """Write all bytes to a nonblocking fd or raise TimeoutError."""
    if timeout_s <= 0:
        raise ValueError("write timeout must be greater than zero")
    write_fn = os.write if writer is None else writer
    wait_fn = select.select if waiter is None else waiter
    deadline = time.monotonic() + timeout_s
    offset = 0

    while offset < len(data):
        if time.monotonic() >= deadline:
            raise TimeoutError(f"UART write timed out after {timeout_s:.3f}s")
        try:
            written = write_fn(fd, data[offset:])
        except InterruptedError:
            continue
        except BlockingIOError:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(f"UART write timed out after {timeout_s:.3f}s")
            _readable, writable, _exceptional = wait_fn([], [fd], [], remaining)
            if not writable:
                raise TimeoutError(f"UART write timed out after {timeout_s:.3f}s")
            continue

        if written <= 0:
            raise OSError(errno.EIO, "UART write returned zero bytes")
        offset += written

    return offset


def open_input(path: str):
    if path == "-":
        return sys.stdin.buffer, False
    return open(path, "rb"), True


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Validate and send concatenated 54-byte pose-v1 frames to a Linux UART. "
            "Input must already be encoded by quest-pose-wire."
        )
    )
    parser.add_argument(
        "--input",
        default="-",
        metavar="FILE",
        help="raw concatenated frame file, or - for stdin (default: -)",
    )
    parser.add_argument(
        "--device",
        help="UART device, for example /dev/ttyUSB0 (not needed with --dry-run)",
    )
    parser.add_argument(
        "--baud",
        type=int,
        default=2_000_000,
        help="baud rate exposed by Linux termios (default: 2000000)",
    )
    parser.add_argument(
        "--flow-control",
        choices=("none", "rtscts", "xonxoff"),
        default="none",
        help="UART flow control (default: none)",
    )
    parser.add_argument(
        "--write-timeout",
        type=float,
        default=1.0,
        help="maximum wait per frame for a writable UART (default: 1.0s)",
    )
    parser.add_argument(
        "--inter-frame-delay-us",
        type=int,
        default=0,
        help="optional delay between complete frames (default: 0)",
    )
    parser.add_argument(
        "--drain",
        action="store_true",
        help="call tcdrain after the final write; may wait on hardware flow control",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="validate frames and report sequence diagnostics without opening a UART",
    )
    return parser


def main(argv=None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    if not args.dry_run and not args.device:
        parser.error("--device is required unless --dry-run is used")
    if args.dry_run and args.drain:
        parser.error("--drain requires a real UART device")
    if args.baud <= 0:
        parser.error("--baud must be greater than zero")
    if not math.isfinite(args.write_timeout) or args.write_timeout <= 0:
        parser.error("--write-timeout must be finite and greater than zero")
    if args.inter_frame_delay_us < 0:
        parser.error("--inter-frame-delay-us cannot be negative")

    serial_fd: Optional[int] = None
    previous_settings = None
    input_stream: Optional[BinaryIO] = None
    close_input = False
    stats = TransferStats()

    try:
        if not args.dry_run:
            serial_fd = os.open(
                args.device, os.O_WRONLY | os.O_NOCTTY | os.O_NONBLOCK
            )
            previous_settings = configure_serial(
                serial_fd, args.baud, args.flow_control
            )

        input_stream, close_input = open_input(args.input)
        first_frame = True
        for frame in iter_frames(input_stream):
            if not first_frame and args.inter_frame_delay_us:
                time.sleep(args.inter_frame_delay_us / 1_000_000)
            if serial_fd is not None:
                write_all(serial_fd, frame, args.write_timeout)
            stats.record(frame)
            first_frame = False

        if stats.frames == 0:
            raise FrameError("input contained no complete pose-v1 frames")
        if serial_fd is not None and args.drain:
            termios.tcdrain(serial_fd)

        mode = "validated" if args.dry_run else "submitted"
        theoretical_ms = stats.bytes * 10 / args.baud * 1000
        print(
            f"{mode}_frames={stats.frames} bytes={stats.bytes} "
            f"first_seq={stats.first_sequence} last_seq={stats.last_sequence} "
            f"missing={stats.sequence.missing} "
            f"duplicates={stats.sequence.duplicates} "
            f"out_of_order={stats.sequence.out_of_order} "
            f"theoretical_8n1_wire_ms={theoretical_ms:.3f}"
        )
        print(
            "Wire time is theoretical (10 bits/byte), not measured; "
            "the MCU provides no acknowledgement in this utility."
        )
        return 0

    except (FrameError, OSError, TimeoutError, ValueError) as exc:
        print(f"pose_uart_send: {exc}", file=sys.stderr)
        return 2
    finally:
        if close_input and input_stream is not None:
            input_stream.close()
        if serial_fd is not None:
            if previous_settings is not None and termios is not None:
                try:
                    termios.tcsetattr(serial_fd, termios.TCSANOW, previous_settings)
                except OSError as exc:  # device may have been unplugged mid-write
                    print(f"pose_uart_send: could not restore UART settings: {exc}", file=sys.stderr)
            os.close(serial_fd)


if __name__ == "__main__":
    raise SystemExit(main())
