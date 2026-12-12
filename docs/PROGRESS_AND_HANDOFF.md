# Progress and next-engineer handoff

**Date:** 2026-12-11  
**Branch:** `work/pose-wire-encoder-sequence`  
**Base:** `main` at `667a27b48d3bc2e52904525bffffc1b72258da9e` (merge of PR #1)  
**Current work:** Linux-to-MCU pose UART transport utility, Touch Plus static-RE parsing/reassembly, and connected-link evidence audit.

## Repository baseline

PR [#1](https://github.com/HelaFaye/OSHW-Quest-Controller/pull/1) is merged into `main` at `667a27b48d3bc2e52904525bffffc1b72258da9e`. Its Quest 2 APP simulator and pose transport foundation remain intact. The current branch is cut from that merged main commit. Root `AGENTS.md` remains unchanged.

## Findings incorporated

- The nRF52840 supports Nordic proprietary 2 Mbit/s radio mode and has dedicated CCM/PPI hardware. A separate Linux SoM is not required merely to meet the radio PHY and slot timing.
- QuestPad demonstrates an nRF52840 host for Quest 1/2 Touch controllers; its README marks Quest 3 / 3S Touch Plus untested.
- Patchvara's SPL/APP/timing series is an independent client/host implementation reference. Its APP/timing tests explicitly target a left Quest 2 controller on firmware v1.9.2; it is not Touch Pro evidence.
- TouchFrame is the closest public Quest 3 Touch Plus static-RE / nRF52840-host project found. A pinned MIT-licensed documentation snapshot is archived at `docs/research/archives/touchframe-74ae0a6/`; comparison is in `docs/research/QUEST3_TOUCHPLUS_COMPARISON.md`.
- TouchFrame describes a 25-byte Touch Plus connection request. The existing 14-byte `quest-app-link::AttachRequest` comes from the Quest 2 v1.9.2 profile. Do not reuse one as the other.
- TouchFrame's approach to 6DoF differs: its planned optical route uses Steam Frame camera tracking of controller IR LED strobes plus radio IMU. It does not use a camera/VIO processor inside each controller.
- TouchFrame's master plan/feasibility say host mode is built offline but still needs physical dongle validation; parts of the runbook retain older contradictory wording. Its LED/camera Gate B remains open in its own documentation.
- TouchFrame's static RE reports Touch Plus ICM-42686 at 500 Hz and IR LED pulse on-time limited to 75 µs, synchronized to host clock. These are upstream static-RE findings, not manufacturer specifications or our hardware measurements.
- The OV9281 bare-sensor brief specifies a 1.2 V core rail; the supplied handoff's proposed 1.5 V core rail is not accepted.
- Radxa CM3 Camera 1 exposes I²C0; Camera 2 exposes I²C2. Verify the exact board revision and module interconnect before schematic work.
- The handoff's 46-byte pose UART frame was arithmetically inconsistent. The declared fields total 54 bytes, with CRC covering bytes 0–51.

## Implemented in merged main

- Root Rust workspace with `quest-pose-wire` and `quest-app-link` no_std crates.
- Explicit 54-byte pose UART decoder, CRC-16/CCITT-FALSE validation, reserved-status, non-finite numeric and degenerate-quaternion rejection.
- Incremental no-allocation stream decoder with counters and resynchronization.
- Position extrapolation helper requiring elapsed time in one clock domain and rejecting stale/invalid VIO samples.
- Quest 2 v1.9.2 APP client simulator: beacon parser, 37-channel map/hop, seek-channel cycling, host clock and timer extension, attachment, answer scheduling, CCM nonce/AAD and four-byte MIC encryption.
- Outer decrypted-answer classifier for attach, notification envelope/opaque records and command reply. No notification field tags or button/IMU offsets are guessed.

## Implemented on this branch

- Added `encode_frame(&PoseFrame)` to the shared `quest-pose-wire` no_std crate. It emits the documented 54-byte little-endian frame and reuses the decoder's CRC implementation.
- Encoder rejects reserved status bits, non-finite values and degenerate quaternions before serialization.
- Added `SequenceTracker` with modular u8 wrap handling, gap/missing count, duplicate count and out-of-order count. It uses the half-range rule: forward deltas 1–127 advance the high-water mark.
- Added tests for sequence wrap, gap, duplicate and out-of-order input.
- Added a stream-decoder regression test that removes one byte and verifies recovery at the next frame.
- Added `tools/pose_uart_send.py`: a Linux stdlib-only sender for already-encoded 54-byte frames, with sync/status/finiteness/quaternion/CRC validation, termios baud/flow-control setup, bounded nonblocking writes, optional inter-frame pacing/drain, sequence diagnostics and dry-run mode. It does not create pose frames or implement MCU acknowledgements.
- Added committed golden bytes at `crates/pose-wire/test-vectors/pose-v1-golden.hex`.
- Added independent Python reference encoder at `tools/pose_wire_reference.py`; CI checks its output against the committed golden vector.
- Added 15 standard-library unit tests for the Linux sender's frame validation, stream boundaries, sequence diagnostics, partial/non-writable fd handling, CLI argument validation, dry-run summary, CLI-to-pseudo-terminal binary transfer, raw 8N1/XON-XOFF termios setup and inter-frame pacing. These tests do not open physical serial hardware.
- Archived 18 selected TouchFrame source files at pinned upstream commit `74ae0a699965295a876d39ba84f56b760396f476`, including the original MIT licence and source blob SHAs.
- Added the Quest 3 Touch Plus vs Touch Pro / Quest 2 comparison and recorded the different connection packet lengths and architecture boundaries.
- Added a separate `quest-touchplus-re` no_std crate. It parses the documented 25-byte Touch Plus connection request, controller uplink envelope, notification chunk headers/fragment metadata, and documented battery, IMU-raw, thumbstick, trigger/grip, button/state, touch/proximity, pressure and index-curl records. Unknown bytes/IDs remain opaque.
- Added `NotificationReassembler`: one fixed-buffer instance per controller slot; same-ID, sequential 3-bit fragment checks; 63-byte aggregate limit; unfragmented support; fail-closed clearing on broken, interrupted, oversized or exhausted chains. Completed records are borrowed from the reassembler buffer and must be consumed before its next mutation.
- Added an integration test that parses synthetic on-wire chunk headers with `NotificationChunkIter` and reassembles across separate controller uplink packets. A `Pending` reassembly event means stop iterating the current packet and resume on the next uplink from that slot.
- Added [the Touch Plus connected-link audit](research/QUEST3_TOUCHPLUS_LINK_AUDIT.md) for beacon fields, unresolved LENGTH accounting, TL framing, accept semantics, DM pairing sequence and connected-link CCM nonce regimes.

## Verification

Latest verified implementation commit: `837e50194a41549775f0c4b0973422e75eb0878c`.

GitHub Actions push run [`48918096519` (CI #87)](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/48918096519) and PR run [`48918101208` (CI #88)](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/48918101208) both passed every step:
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/pose_wire_reference.py --check crates/pose-wire/test-vectors/pose-v1-golden.hex`
- `cargo test --workspace --all-targets`: 25 APP tests + 16 pose-wire tests + 18 Touch Plus RE tests = 59 Rust tests passed
- `python3 -m unittest discover -s tools -p 'test_pose_uart_send.py'`: 15 sender tests passed, including dry-run summary, full CLI-to-PTY byte transfer, 8N1/XON-XOFF termios setup and inter-frame pacing
- `cargo check` for `quest-pose-wire`, `quest-app-link` and `quest-touchplus-re` on `thumbv7em-none-eabihf`

The Touch Plus header/reassembly fixtures are synthetic and derived from pinned static-RE notes. The Linux sender's termios behavior and CLI byte transfer are exercised through pseudo-terminals only; the tests do not exercise a physical UART adapter. These are hosted source/host tests and cross-target compile checks, not physical UART, RF, VIO or headset compatibility qualification. Beacon LENGTH and the first steady-state CCM counter boundary remain unverified pending repeatable over-air captures.
## Next reproducible steps

1. Review PR #2; it contains the pose encoder/sequence implementation, Linux sender, Touch Plus source snapshot, bounded notification reassembly and connected-link audit. It remains an open draft.
2. Use `tools/pose_uart_send.py --dry-run --input pose-frames.bin` to validate concatenated pre-encoded frames; then test on a correctly wired UART pair with documented baud and flow-control settings. Capture logic-analyzer data and record dropped-frame/error results.
3. Define a measured Linux `CLOCK_MONOTONIC` to MCU TIMER bridge and receive-sample age policy. Never subtract timestamps from different clock domains without an offset/rate model.
4. Acquire repeatable over-air captures from an owned controller to settle Touch Plus beacon LENGTH and validate the first steady-state CCM counter via the MIC. Keep Touch Pro / Starlet as a third independent profile.
5. Bring up nRF52840 RADIO/TIMER/PPI/AES on hardware only after profile parsers and golden fixtures are stable.
6. Continue the physical gates: CM3 V4L2/IMU capture, Basalt characterization, RF timing, pairing, Touch Pro compatibility and PCB validation.

## Explicit non-claims

No working controller, firmware image, physical nRF host, V4L2 capture, Basalt runtime, Wi-Fi Direct session, Touch Plus hardware pairing, Touch Pro emulation, KiCad board or Quest 3 compatibility has been produced or demonstrated by this project branch.
