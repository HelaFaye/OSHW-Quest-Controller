# Progress and next-engineer handoff

**Date:** 2026-12-11  
**Branch:** `work/pose-wire-foundation`  
**Base:** `main` at `1fe21b55bf6ad8ca529eba075fc04ca037cd8724`  
**Current work:** evidence-backed APP/Pulsar client simulator and internal pose transport foundation.

## Repository baseline

The repository was empty when work began: no commit, tracked files, branches, issues, or pull requests. The first commit added the root `AGENTS.md`; implementation work is isolated on `work/pose-wire-foundation`. The root `AGENTS.md` is intentionally preserved.

## Findings incorporated

- The nRF52840 supports Nordic proprietary 2 Mbit/s radio mode and has dedicated CCM/PPI hardware. A separate Linux SoM is not required merely to meet the radio PHY and slot timing.
- QuestPad demonstrates an nRF52840 host-side implementation for Quest 1 Touch controllers; its README marks Quest 3 / 3S Touch Plus untested.
- Patchvara's SPL/APP/timing series now provides a deeper independent implementation reference, including an nRF52840 client and host, but its APP/timing tests explicitly target a left Quest 2 controller on firmware v1.9.2. It is not Touch Pro evidence. See `docs/research/PULSAR_IMPLEMENTATION_NOTES.md`.
- The public 40C3 Magnetar abstract identifies separate beacon and Pulsar protocols for Quest 3/3S controller communication. This does not validate the supplied Touch Pro pairing, GkSync, Wi-Fi Direct or pose schema claims.
- The OV9281 bare-sensor brief specifies a 1.2 V core rail; the handoff's proposed 1.5 V core rail is not accepted.
- Radxa CM3 Camera 1 exposes I²C0; Camera 2 exposes I²C2. The handoff's Camera 1 mapping must be corrected before schematic work.
- The handoff's 46-byte pose UART frame is arithmetically inconsistent. All declared fields total 54 bytes, with CRC covering the first 52 bytes.
- Touch Pro input/haptic completeness is a separate hardware gate: the documented feature set includes extra force/capacitive axes and two localized VCM channels.

## Implemented in this branch

- Root Rust workspace and `quest-pose-wire` `no_std` crate.
- Reviewed Patchvara's SPL, APP-link, timing and separate Quest 3 Touch teardown articles. Added linked source records and an attributed partial source extract under `docs/research/archives/`.
- Identified that the nRF client needs a Quest-host-time clock map anchored to beacons, and the CM3 VIO timestamps need a separate Linux-to-MCU clock map.
- Explicit 54-byte v1 decoder with byte-order independent field reads.
- CRC-16/CCITT-FALSE validation.
- Reserved-status, non-finite numeric and degenerate-quaternion rejection.
- Incremental no-allocation stream decoder with basic resynchronization and counters.
- Position extrapolation helper that requires caller-supplied elapsed time in one clock domain and rejects stale / invalid VIO samples.
- Unit tests for CRC vector, exact field decoding, malformed frames, fragmented input, noise recovery, back-to-back frames and prediction guardrails.
- GitHub Actions checks for formatting, Clippy, host tests and the embedded `thumbv7em-none-eabihf` target.
- Added the `quest-app-link` `no_std` crate: APP beacon parser, channel-map validation, hop seed/raw-hop and masked-channel selection, seek-channel cycling, 32-bit timer extension, 48-bit host-clock extension/offset discipline, accept matching, endpoint scheduling, receive windows, and deadline-aware TX compare calculation.
- Added APP nonce/AAD construction and AES-128-CCM with a four-byte MIC. Verified generic CCM against RFC 3610 Packet Vector #1; APP profile has round-trip and tamper-rejection tests. No APP-specific protocol KAT is claimed because the source does not publish one.
- Added outer decrypted-answer classification for attach requests, notification headers/opaque records, and command replies. No notification record tags or button/IMU offsets are guessed.
- Added regressions for unexpected observed hop channel (rejected without state advance), duplicate accept payload (cannot reassign an attached endpoint), and stale/future host-clock conversions (rejected outside the configured anchor-age window).

## Verification status

Latest code commit: `a4671fb3d87192eb1a914cbae4212d9c20919dd3`.

GitHub Actions push run [`48910828976`](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/48910828976) passed on the hosted runner:
- `cargo fmt --all -- --check`: success.
- `cargo clippy --workspace --all-targets -- -D warnings`: success.
- `cargo test --workspace --all-targets`: success; 25 APP client tests and 12 pose-wire tests (37 total).
- `cargo check -p quest-pose-wire --target thumbv7em-none-eabihf`: success.
- `cargo check -p quest-app-link --target thumbv7em-none-eabihf`: success.

The matching PR workflow for this latest code commit is still running. This is source/host CI validation plus cross-target compile validation. It is not physical radio timing, RF, CCM peripheral, VIO, or headset compatibility qualification.

## Next steps

1. Add a Linux encoder and shared binary test vectors for the 54-byte pose frame; build UART replay/diagnostic tooling.
2. Specify and implement a Linux-to-MCU clock bridge with measured UART/capture latency; the MCU-to-host clock translation now has caller-configured beacon-anchor freshness enforcement.
3. Obtain and archive Patchvara's separate APP data-format post or captures for buttons, sticks, touch and IMU; extend the current outer answer classifier only when record tags/field offsets have source or capture support.
4. Implement a host-side beacon/reply replay harness with randomized clock drift, 48-bit host-wrap, 32-bit timer-wrap, channel-mask and missed-slot fault injection.
5. Select an exact nRF52840 module/board and bring up RADIO/TIMER/PPI/AES on hardware. Measure the ADDRESS-to-preamble correction, TXEN-to-air delay, CCM sealing latency and TXIDLE-to-RX workaround.
6. Select exact CM3 and OV9281 module SKUs, archive module schematics and verify the camera path before writing device-tree overlays.
7. Keep Quest 2 firmware v1.9.2 as a reference profile; treat Touch Plus and Touch Pro / Starlet pairing/report schema as separate, unverified compatibility milestones.

## Explicit non-claims

No working firmware image, V4L2 capture, Basalt runtime, radio pairing, Wi-Fi Direct session, Touch Pro emulation, KiCad design, battery-life measurement, enclosure, or Quest 3 compatibility has been produced or demonstrated.
