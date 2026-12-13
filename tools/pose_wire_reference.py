#!/usr/bin/env python3
"""Independent standard-library reference encoder for the pose-v1 test vector.

This deliberately duplicates the documented wire format in Python so the Rust
encoder/decoder is checked against a separately implemented byte serializer
and CRC-16/CCITT-FALSE routine.
"""
from __future__ import annotations

import argparse
import math
import struct
from pathlib import Path

FRAME_LEN = 54
CRC_OFFSET = 52
SYNC = b"\x55\xaa"
STATUS_VIO_VALID = 1
STATUS_FSYNC_LOCKED = 2


def crc16_ccitt_false(data: bytes) -> int:
    crc = 0xFFFF
    for octet in data:
        crc ^= octet << 8
        for _ in range(8):
            if crc & 0x8000:
                crc = ((crc << 1) ^ 0x1021) & 0xFFFF
            else:
                crc = (crc << 1) & 0xFFFF
    return crc


def encode_sample() -> bytes:
    sequence = 7
    status = STATUS_VIO_VALID | STATUS_FSYNC_LOCKED
    timestamp_ns = 123_456_789
    position = (1.25, -2.5, 3.75)
    quaternion_xyzw = (0.0, 0.0, 0.0, 1.0)
    velocity = (0.25, -0.5, 1.0)

    scalars = position + quaternion_xyzw + velocity
    if not all(math.isfinite(value) for value in scalars):
        raise ValueError("all pose values must be finite")
    if sum(value * value for value in quaternion_xyzw) <= 1.0e-12:
        raise ValueError("quaternion must be non-degenerate")

    frame = bytearray(FRAME_LEN)
    frame[0:2] = SYNC
    frame[2] = sequence
    frame[3] = status
    frame[4:12] = struct.pack("<Q", timestamp_ns)
    frame[12:24] = struct.pack("<3f", *position)
    frame[24:40] = struct.pack("<4f", *quaternion_xyzw)
    frame[40:52] = struct.pack("<3f", *velocity)
    frame[CRC_OFFSET:FRAME_LEN] = struct.pack(
        "<H", crc16_ccitt_false(frame[:CRC_OFFSET])
    )
    return bytes(frame)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--write",
        type=Path,
        help="write generated lower-case hex plus newline to this path",
    )
    parser.add_argument(
        "--check",
        type=Path,
        help="require the file to match the generated vector exactly",
    )
    args = parser.parse_args()

    frame = encode_sample()
    if len(frame) != FRAME_LEN:
        raise AssertionError(f"expected {FRAME_LEN} bytes, got {len(frame)}")
    rendered = frame.hex() + "\n"

    if args.write:
        args.write.parent.mkdir(parents=True, exist_ok=True)
        args.write.write_text(rendered, encoding="ascii")
    if args.check:
        actual = args.check.read_text(encoding="ascii")
        if actual != rendered:
            raise SystemExit(
                f"golden vector differs: expected {rendered.strip()}, "
                f"got {actual.strip()}"
            )
    print(rendered, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
