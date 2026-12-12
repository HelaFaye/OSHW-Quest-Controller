# Progress and next-engineer handoff

**Date:** 2026-12-12  
**Branch:** `work/pose-wire-encoder-sequence`  
**Base:** `main` at `667a27b48d3bc2e52904525bffffc1b72258da9e` (merge of PR #1)  
**Current work:** Linux-to-MCU pose UART transport utility, Touch Plus static-RE parsing/reassembly, connected-link evidence audit, cross-implementation conformance against the pinned TouchFrame C fake-controller core, and a QEMU Cortex-M4 executable smoke test for portable no_std logic.

## Repository baseline

PR [#1](https://github.com/HelaFaye/OSHW-Quest-Controller/pull/1) is merged into `main` at `667a27b48d3bc2e52904525bffffc1b72258da9e`. Its Quest 2 APP simulator and pose transport foundation remain intact. The current branch is cut from that merged main commit. Root `AGENTS.md` remains unchanged.

## Findings incorporated

- The nRF52840 supports Nordic proprietary 2 Mbit/s radio mode and has dedicated CCM/PPI hardware. A separate Linux SoM is not required merely to meet the radio PHY and slot timing.
- QuestPad's README reports Quest 1/2 support and marks Quest 3 / 3S Touch Plus untested; its detailed protocol note documents the legacy DM/key-write pairing path and does not include a separate repeatable Quest 2 capture/log bundle.
- Patchvara's SPL/APP/timing series is an independent client/host implementation reference. Its APP/timing tests explicitly target a left Quest 2 controller on firmware v1.9.2; it is not Touch Pro evidence.
- TouchFrame is the closest public Quest 3 Touch Plus static-RE / nRF52840-host project found. A pinned MIT-licensed documentation and selected implementation source snapshot is archived at `docs/research/archives/touchframe-74ae0a6/`; comparison is in `docs/research/QUEST3_TOUCHPLUS_COMPARISON.md` and the multi-project source audit is in `docs/research/RELATED_PROJECTS_AUDIT.md`.
- TouchFrame describes a 25-byte Touch Plus connection request. The existing 14-byte `quest-app-link::AttachRequest` comes from the Quest 2 v1.9.2 profile. Do not reuse one as the other.
- TouchFrame's approach to 6DoF differs: its planned optical route uses Steam Frame camera tracking of controller IR LED strobes plus radio IMU. It does not use a camera/VIO processor inside each controller.
- TouchFrame's top-level README emphasizes the sniffer, while the nested radio README and source tree contain host/fake-controller modes and the protocol status says the host is built offline but not confirmed on air. Some hardware-runbook sections retain older status wording. Its actual nRF52840 pairing and LED/camera Gate B remain open.
- TouchFrame's static RE reports Touch Plus ICM-42686 at 500 Hz and IR LED pulse on-time limited to 75 µs, synchronized to host clock. These are upstream static-RE findings, not manufacturer specifications or our hardware measurements.
- The OV9281 bare-sensor brief specifies a 1.2 V core rail; the supplied handoff's proposed 1.5 V core rail is not accepted.
- Radxa CM3 Camera 1 exposes I²C0; Camera 2 exposes I²C2. Verify the exact board revision and module interconnect before schematic work.
- The handoff's 46-byte pose UART frame was arithmetically inconsistent. The declared fields total 54 bytes, with CRC covering bytes 0–51.


## Comparative project source audit

A source-level comparison now covers TouchFrame, QuestPad, XR-Gate/XR-Controller, HadesVR, Quest 2-on-Quest 3 compatibility work, QuestControllerProfiles, QuestEscape/research, FloV3R and the upcoming 40C3 Magnetar talk. The main findings are recorded in [RELATED_PROJECTS_AUDIT.md](research/RELATED_PROJECTS_AUDIT.md).

- TouchFrame's host, radio engine, simulator and SteamVR driver sources are now archived as selected unmodified MIT files, not just documentation. The offline simulator and fake-dongle tests do not establish physical Touch Plus pairing or camera tracking.
- QuestPad is a mature older-generation nRF52840 reference. Its README lists Quest 1/2 support, while Quest 3 / 3S Touch Plus remains untested; its legacy pairing procedure is not a Touch Plus implementation.
- XR-Gate/XR-Controller offer the strongest adjacent reference for source timestamps, serial clock mapping, gyro bias, optical anchoring and IMU dropout prediction. Current XIAO firmware is an IMU source; its control fields are not populated.
- HadesVR provides a DIY outside-in optical controller architecture with nRF24 links, not onboard VIO. FloV3R is explicitly not ready to build and has no finished controller firmware/PCB source.
- Quest 2-on-Quest 3 and QuestControllerProfiles modify headset-side controller acceptance/session behavior; they are not standalone PC hosts. GPL QuestControllerProfiles source is link-only.
- QuestEscape/research is historical first-Quest LCON/SyncBoss RE and has no repository licence; its source is link-only.
- The 40C3 Magnetar talk is scheduled for 2026-12-29; revisit after its public material is released.

A curated archive of 117 unmodified files from MIT/Apache-licensed sources is indexed at [SOURCE_INDEX.md](research/archives/comparable-projects/SOURCE_INDEX.md). Every copied file was checked against its original upstream Git blob SHA. This is a selected-source archive, not full repository mirrors, a complete build system or hardware qualification.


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
- Archived 18 selected TouchFrame research documents at pinned upstream commit `74ae0a699965295a876d39ba84f56b760396f476`, including the original MIT licence and document blob SHAs. A further 67 unmodified TouchFrame implementation files (radio host, simulator/tests, SteamVR backend and LED phase code) are archived under `docs/research/archives/touchframe-74ae0a6/implementation/`.
- Added `tools/touchframe_controller_fixture.c`, which drives the archived `ctrl_core` in real-format mode to produce a 25-byte request and a slot-1 notification uplink. The generator uses TouchFrame's own CCM output and verifies/decrypts it before emitting the fixture.
- Added `crates/touchplus-re/examples/check_touchframe_fixture.rs` to parse the C-generated packets with the separate Rust parser and assert the connection-request fields and seven documented notification IDs / payload values.
- Added `tools/run_touchframe_reference_tests.sh` and CI coverage for the archived two-node simulator at `+15/-15`, `0/0`, and `+100/-100 ppm`, followed by C-to-Rust request/uplink cross-conformance. See `research/TOUCHFRAME_CROSS_CONFORMANCE.md`.
- Added a bare-metal `quest-mcu-emulator-smoke` image under `tools/mps2-emulator/`. It executes selected pose-wire encode/decode/stream/sequence paths, APP channel-map/timer/software-CCM paths, and Touch Plus request/uplink/chunk/input parsing paths on QEMU's MPS2-AN386 Cortex-M4 model. Details and limits are in [MCU_EMULATOR_SMOKE.md](protocol/MCU_EMULATOR_SMOKE.md).
- Added an independent `cortex-m-emulator` Actions job that installs `qemu-system-arm` and runs `tools/run_mps2_emulator_smoke.sh`; the first CI result is pending at this commit.
- Added the Quest 3 Touch Plus vs Touch Pro / Quest 2 comparison and recorded the different connection packet lengths and architecture boundaries.
- Added a separate `quest-touchplus-re` no_std crate. It parses the documented 25-byte Touch Plus connection request, controller uplink envelope, notification chunk headers/fragment metadata, and documented battery, IMU-raw, thumbstick, trigger/grip, button/state, touch/proximity, pressure and index-curl records. Unknown bytes/IDs remain opaque.
- Added `NotificationReassembler`: one fixed-buffer instance per controller slot; same-ID, sequential 3-bit fragment checks; 63-byte aggregate limit; unfragmented support; fail-closed clearing on broken, interrupted, oversized or exhausted chains. Completed records are borrowed from the reassembler buffer and must be consumed before its next mutation.
- Added an integration test that parses synthetic on-wire chunk headers with `NotificationChunkIter` and reassembles across separate controller uplink packets. A `Pending` reassembly event means stop iterating the current packet and resume on the next uplink from that slot.
- Added [the Touch Plus connected-link audit](research/QUEST3_TOUCHPLUS_LINK_AUDIT.md) for beacon fields, unresolved LENGTH accounting, TL framing, accept semantics, DM pairing sequence and connected-link CCM nonce regimes.

## Verification

Latest verified code commit: `adf71ba00194e1bd6de63dd5a45d214e683d7e32`. The subsequent handoff/plan refresh is documentation-only.

GitHub Actions push run [`49002385093`](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/49002385093) and PR run [`49002389195`](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/49002389195) on the verified code commit both passed every step. The earlier runs listed above are retained in PR history. The current passing workflow includes:
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/pose_wire_reference.py --check crates/pose-wire/test-vectors/pose-v1-golden.hex`
- `cargo test --workspace --all-targets`: 25 APP tests + 16 pose-wire tests + 18 Touch Plus RE tests = 59 Rust tests passed
- `python3 -m unittest discover -s tools -p 'test_pose_uart_send.py'`: 15 sender tests passed, including dry-run summary, full CLI-to-PTY byte transfer, 8N1/XON-XOFF termios setup and inter-frame pacing
- `tools/run_touchframe_reference_tests.sh`: archived TouchFrame simulator passed at all three clock-drift pairs; C-generated real-format request and CCM-authenticated notification uplink passed the Rust parser cross-check
- `cargo check` for `quest-pose-wire`, `quest-app-link` and `quest-touchplus-re` on `thumbv7em-none-eabihf`

The Touch Plus parser now has two layers of host evidence: synthetic chunk fixtures and a cross-implementation check against real-format bytes emitted by the pinned TouchFrame C fake-controller core. The notification values are generated and deterministic; the source-to-source check is not a live capture or independent proof of the protocol's on-air fields. The archived two-node simulator remains a software radio/crypto model. The Linux sender's termios behavior and CLI byte transfer are exercised through pseudo-terminals only; the tests do not exercise a physical UART adapter. These are hosted source/host tests and cross-target compile checks, not physical UART, RF, VIO or headset compatibility qualification. Beacon LENGTH and the first steady-state CCM counter boundary remain unverified pending repeatable over-air captures.
## Next reproducible steps

1. Review PR #2; it contains the pose encoder/sequence implementation, Linux sender, selected TouchFrame source archive, bounded notification reassembly, connected-link audit, C simulator CI, C-to-Rust parser conformance and the new QEMU Cortex-M4 smoke job. It remains an open draft.
2. Use `tools/pose_uart_send.py --dry-run --input pose-frames.bin` to validate concatenated pre-encoded frames; then test on a correctly wired UART pair with documented baud and flow-control settings. Capture logic-analyzer data and record dropped-frame/error results.
3. Define a measured Linux `CLOCK_MONOTONIC` to MCU TIMER bridge and receive-sample age policy. Never subtract timestamps from different clock domains without an offset/rate model.
4. Acquire repeatable over-air captures from an owned controller to settle Touch Plus beacon LENGTH and validate the first steady-state CCM counter via the MIC. Keep Touch Pro / Starlet as a third independent profile.
5. Bring up nRF52840 RADIO/TIMER/PPI/AES on hardware only after profile parsers and golden fixtures are stable.
6. Continue the physical gates: CM3 V4L2/IMU capture, Basalt characterization, RF timing, pairing, Touch Pro compatibility and PCB validation.
7. After 2026-12-29, review the public Magnetar talk/slides/video/source, compare its Beacon/Pulsar findings against the pinned TouchFrame record, and update the protocol evidence ledger.

## Explicit non-claims

The QEMU test image is a portable-logic smoke harness, not the project's nRF52840 firmware. No working controller firmware image, physical nRF host, nRF RADIO/TIMER/PPI/CCM peripheral test, V4L2 capture, Basalt runtime, Wi-Fi Direct session, Touch Plus hardware pairing, Touch Pro emulation, KiCad board or Quest 3 compatibility has been produced or demonstrated by this project branch.
