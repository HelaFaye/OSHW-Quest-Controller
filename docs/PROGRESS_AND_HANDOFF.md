# Progress and next-engineer handoff

**Date:** 2026-12-11  
**Branch:** `work/pose-wire-foundation`  
**Base:** `main` at `1fe21b55bf6ad8ca529eba075fc04ca037cd8724`  
**Current work:** initial evidence audit and internal pose transport foundation.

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

## Verification status

GitHub Actions run `48908002701` (push, commit `3eb6a7916b1036aab9e83c6b02637bfaecf7bc31`) initially failed at `cargo fmt --all -- --check`; Clippy, tests and embedded-target checks were skipped. The formatting-only correction was committed as `4379224ba2dcc8a03bb5ecb922e67275ea7fe591`. Run `48908119777` then passed formatting, Clippy, all 12 unit tests, and `cargo check -p quest-pose-wire --target thumbv7em-none-eabihf` on the hosted runner. No local compiler or physical hardware result is implied.

## Next steps

1. Inspect the first Actions run; fix all formatting, compiler, Clippy and test failures before adding features.
2. Add an encoder and shared test vectors for the Linux side; do not duplicate the wire-layout constants manually.
3. Add UART replay/diagnostic tooling and explicit frame sequence/freshness policy.
4. Select exact CM3 and OV9281 module SKUs, archive datasheet metadata and module schematics, then verify the camera path before writing device-tree overlays.
5. Implement host-simulated APP client logic and timing before RF; then bring up nRF52840 timer/PPI/AES/RADIO behavior with safe laboratory fixtures.
6. Design the Linux-to-MCU and MCU-to-Quest-host clock bridges before using VIO timestamps in controller reports.
7. Treat actual Touch Pro pairing, report schema, and compatibility as a separate research milestone; the Patchvara APP/timing articles are Quest 2 v1.9.2 tests.
8. Continue updating this handoff with commit IDs and real verification results.

## Explicit non-claims

No working firmware image, V4L2 capture, Basalt runtime, radio pairing, Wi-Fi Direct session, Touch Pro emulation, KiCad design, battery-life measurement, enclosure, or Quest 3 compatibility has been produced or demonstrated.
