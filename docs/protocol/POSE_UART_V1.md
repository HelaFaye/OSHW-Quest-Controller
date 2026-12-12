# Internal pose UART transport, version 1

**Status:** experimental internal interface. This is the Linux-VIO-computer to MCU link only. It is not the Meta Quest controller radio protocol, and it does not establish Touch Pro compatibility.

## Frame length correction

The handoff described this as a 46-byte packed structure. The declared fields cannot fit in 46 bytes:

- magic: 2 bytes
- sequence: 1 byte
- status: 1 byte
- timestamp: 8 bytes
- position: 3 × 4 = 12 bytes
- quaternion: 4 × 4 = 16 bytes
- velocity: 3 × 4 = 12 bytes
- CRC: 2 bytes

Total: **54 bytes**. Version 1 therefore uses 54 bytes and calculates CRC over the first 52 bytes. The earlier claimed CRC range `[0..43]` was inconsistent with the field list.

## Wire layout

All integer and IEEE-754 binary32 values are little-endian. The sync word is numeric `0xAA55`, serialized as bytes `55 AA`.

| Offset | Size | Field | Encoding |
|---:|---:|---|---|
| 0 | 2 | sync | `55 AA` |
| 2 | 1 | sequence | wrapping `u8` counter |
| 3 | 1 | status | bit 0 VIO valid; bit 1 camera/IMU FSYNC locked; bits 2–7 zero |
| 4 | 8 | timestamp_ns | sender's Linux `CLOCK_MONOTONIC`, `u64` |
| 12 | 12 | position_m | `f32[3]`, x/y/z meters |
| 24 | 16 | orientation_xyzw | `f32[4]`, Hamilton quaternion x/y/z/w |
| 40 | 12 | velocity_mps | `f32[3]`, x/y/z meters per second |
| 52 | 2 | CRC | CRC-16/CCITT-FALSE, little-endian |

Total: **54 bytes**.

At 2,000,000 baud with 8N1 framing, a 54-byte frame occupies 270 microseconds on the wire, excluding UART start/stop/flow-control gaps. At 100 Hz the payload consumes about 2.7% of a 2 Mbaud link.

## CRC

CRC-16/CCITT-FALSE parameters:

- polynomial: `0x1021`
- initial value: `0xFFFF`
- input/output reflected: no
- final XOR: `0x0000`
- covered bytes: offsets 0 through 51 inclusive
- serialized CRC: little-endian at offsets 52–53

The implementation is checked against the standard `"123456789" -> 0x29B1` test vector.

CRC detects accidental transport corruption; it is not authentication or protection against malicious modification.

A committed cross-language golden vector at `crates/pose-wire/test-vectors/pose-v1-golden.hex` is generated independently by `tools/pose_wire_reference.py`. The Python reference uses only the standard library and an independently written CRC-16/CCITT-FALSE routine. CI checks the reference output against the committed bytes; the Rust test also compares `encode_frame()` against the same vector.

## Decoder behavior

The shared `quest-pose-wire` crate is `no_std`, allocation-free, and does not use packed Rust structs. It provides both `encode_frame(&PoseFrame)` and `decode_frame(&[u8])`, so sender and receiver share one authoritative byte layout and CRC implementation. Both directions reject reserved status bits, non-finite scalar values and degenerate quaternions. The encoder returns a fixed `[u8; 54]` without allocation. The decoder validates:

- exact frame length and sync word;
- CRC before interpreting sensor values;
- reserved status bits;
- finite position, quaternion, and velocity fields;
- non-degenerate quaternion magnitude.

The stream decoder accepts arbitrarily fragmented UART input, scans for sync, and attempts resynchronization after a malformed candidate. It exposes accepted/rejected candidate counters for diagnostics. A dropped-byte regression verifies recovery at the next frame.

`SequenceTracker` consumes decoded frame sequence values separately from parsing. It counts missing frames, duplicates and out-of-order frames across u8 wrap. It uses the half-range comparison rule: modular deltas 1–127 advance the high-water mark, zero is a duplicate, and deltas 128–255 are considered old. This assumes fewer than 128 frames can be outstanding and should be treated as transport diagnostics, not identity or authentication.

A consumer must only use a pose when the VIO-valid bit is set. FSYNC-lock is separate telemetry and must be interpreted by the tracking policy.

## Linux UART sender utility

`tools/pose_uart_send.py` sends a raw concatenation of fixed 54-byte frames that have already been produced by `quest-pose-wire::encode_frame()`. It deliberately does not implement another pose serializer. Before writing each frame it checks the sync word, exact frame length, reserved status bits, finite scalar values, quaternion magnitude and CRC. It reports sequence gaps, duplicates and out-of-order samples using the same u8 half-range rule as the Rust tracker.

Example (after confirming the target adapter supports the selected rate and wiring):

```sh
python3 tools/pose_uart_send.py --device /dev/ttyUSB0 --baud 2000000 --flow-control none --input pose-frames.bin
```

Use `--dry-run --input pose-frames.bin` to validate a capture/file without opening a UART. The default flow-control mode is none; `rtscts` enables hardware flow control when wired, and `xonxoff` is available but may conflict with arbitrary binary payload bytes. `--write-timeout` bounds nonblocking write waits, `--inter-frame-delay-us` optionally paces frames (the delay is applied only between frames, not after the final frame), and `--drain` asks the OS to wait for the transmitter queue to drain (which may block if hardware flow control is stalled).

The reported 8N1 wire-time figure is a theoretical lower bound derived from byte count and configured baud; it is not a measured end-to-end latency. A successful write means bytes were accepted by the host TTY driver, not acknowledged or decoded by the MCU. Physical UART loopback, logic-analyzer timing, dropped-frame rate and the Linux-to-MCU clock bridge remain separate validation work.

## Clock-domain rule

`timestamp_ns` is in the Linux sender's monotonic clock domain. The nRF52840's TIMER clock is a different domain. Do not subtract one from the other.

For 2 ms radio-slot extrapolation, record the UART receive instant using the MCU's local timer and compute elapsed time between that receive instant and the target TX slot using the same MCU timer. Reject over-age samples; do not silently clamp a stale sample to a maximum prediction interval. A future clock-offset/discipline protocol may use the hardware sync wire, but it must be separately specified and measured.

## Versioning

There is no version field in this fixed-length frame. Any incompatible wire change requires a separately named protocol version and explicit transition plan; do not silently reinterpret version-1 bytes.
