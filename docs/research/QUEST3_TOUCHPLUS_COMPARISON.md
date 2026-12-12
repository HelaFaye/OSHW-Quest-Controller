# Quest 3 Touch Plus and Touch Pro project comparison

**Review date:** 2026-12-11  
**TouchFrame snapshot:** [MrCheese5/TouchFrame at `74ae0a699965295a876d39ba84f56b760396f476`](https://github.com/MrCheese5/TouchFrame/commit/74ae0a699965295a876d39ba84f56b760396f476)  
**Full selected source snapshot:** [`archives/touchframe-74ae0a6/`](archives/touchframe-74ae0a6/)  
**Connected-link field audit:** [QUEST3_TOUCHPLUS_LINK_AUDIT.md](QUEST3_TOUCHPLUS_LINK_AUDIT.md)

## Summary

TouchFrame is the closest public project found for Quest 3 controller radio reverse engineering and a non-Meta nRF52840 host. It is substantially more target-relevant than the Quest 2-only APP profile currently simulated by `quest-app-link`.

It is not the same product architecture as OSHW-Quest-Controller:

- **TouchFrame:** custom nRF52840 host/dongle speaks to existing Quest 3 Touch Plus controllers. Its intended 6DoF route uses Steam Frame camera tracking of the controllers' own pulsed IR LEDs and the controller's radio-supplied IMU.
- **OSHW-Quest-Controller:** intended self-contained, battery-powered controllers with their own camera and IMU, onboard monocular VIO, controls/haptics, and a Quest 3 compatibility target. Touch Pro / Starlet is the emulated profile under investigation.

The reviewed TouchFrame material does not establish Touch Pro / Starlet support. Touch Plus and Touch Pro remain separate controller families.

## TouchFrame evidence and maturity

The pinned upstream documents describe:

1. Static reverse engineering of Quest 3 Touch Plus controller firmware from an OTA image, including connected-link, pairing, input notifications, command registers, IMU, haptics, calibration and LED behavior.
2. An nRF52840 host/dongle implementation described as built offline, with a fake-controller path and software simulator. Its own status still identifies first-silicon / live radio validation as a gate.
3. Steam Frame driver integration using the XRService controller camera tracker. The tracker/driver injection path is reported as demonstrated, but actual tracking of the Touch Plus LED strobes remains Gate B.
4. Touch Plus IR emitters cannot simply be held continuously on: the documented command clamps pulse on-time to at most 75 µs and synchronizes phase to the host clock. The Frame camera exposure and LED pulse therefore require tight phase alignment.
5. A fallback path uses IMU-based 3DoF orientation and an arm model / Frame hand tracking for position if optical LED tracking cannot be made reliable.

**Status interpretation:** TouchFrame's master plan and feasibility file say host mode is built offline but needs dongle hardware validation. Some older sections of its hardware runbook still say the TX path and post-pairing command layer do not exist. This status conflict is recorded rather than silently resolved. Check the source code and latest hardware runbook at the pinned commit before claiming host mode has been validated on silicon.

## Direct protocol implications for this repository

| Topic | Current OSHW implementation | TouchFrame Touch Plus research | Required action |
|---|---|---|---|
| Discovery / pairing | Not implemented in `quest-app-link` | Detailed static RE documented | Keep pairing separate by family; audit commands/state transitions before implementation |
| Attach/connect request | 14-byte Quest 2 research layout | 25-byte Touch Plus request in its documented connected-link negotiation | Separate `quest-touchplus-re` parser now implements this request; do not reuse `AttachRequest` |
| Addresses / identifiers | Four-byte APP link address plus 8-byte device ID in current model | 64-bit controller device ID and host-assigned network address in Touch Plus notes | Keep separate types and explicit byte-order assertions |
| Host beacon | Quest 2 profile | Touch Plus beacon has additional fields, including session nonce / downlink data | Separate parser and fixtures |
| Uplink crypto | Quest 2 AES-CCM nonce and AAD model | Touch Plus has negotiation and steady-state nonce/key behavior with packet counters and slot key/IV state | Do not reuse Quest 2 nonce builder or CCM framing |
| Notification format | Outer classifier only; notification records opaque | More detailed Touch Plus notification chunk/register map documented; some sensor bytes remain unknown | Touch Plus chunk/input parsing and bounded fragment reassembly now exist; validate with captured fixtures |
| IMU | Generic 6DoF VIO pose is internal UART data | Touch Plus ICM-42686, 500 Hz IMU stream, calibration and axis mapping documented | Do not copy Touch Plus sensor scaling into our own camera/IMU hardware |
| Optical tracking | OV9281 camera + Basalt VIO proposed on each controller | TouchFrame uses Steam Frame camera tracker and controller IR strobes | Architecturally different; compare tracking requirements, not code paths |
| Haptics | Proposed LRA/DRV2605L plus missing Touch Pro-localized VCM channels | Touch Plus haptics/register path documented, with limitations for multi-haptics | Retain a separate Touch Pro actuator requirement matrix |

The 14-byte `quest-app-link::AttachRequest` is therefore explicitly a Quest 2 research-profile type, not a generic Meta controller request. The Touch Plus work must not change its length or semantics in place.

## Important Touch Plus findings to retain

The pinned TouchFrame source records report:

- Controller radio/control architecture includes an nRF52820 and a separate input co-processor.
- IMU is identified as TDK ICM-42686, with reported operation at 500 Hz and ±32 g / ±4000 dps.
- Notification and command paths expose input samples, button/touch state, thumbstick, trigger/grip, pressure, calibration, IMU and haptic controls.
- Some input bytes and sensor channels remain explicitly unknown in TouchFrame's own protocol notes.
- IR LEDs are strobed, with a documented maximum pulse on-time of 75 µs and host-clock phase alignment.
- The Steam Frame driver uses a camera-tracker configuration and a phase-search/closed-loop strategy because exposure timing is not directly exposed through a simple public API.

These are upstream static reverse-engineering findings, not manufacturer specifications and not our own observations. They require independent audit and live capture before becoming implementation constants.

## Project decision

1. Retain `quest-app-link` as a **Quest 2 v1.9.2 research profile**.
2. Add a separately named Quest 3 Touch Plus profile after a source audit; do not make the current parser accept both wire formats through heuristic length checks.
3. Keep Touch Pro / Starlet as a third independent target profile. TouchFrame does not close its pairing, report, tracking transport or Horizon OS acceptance questions.
4. The `quest-touchplus-re` crate now parses the 25-byte request, controller uplink header, chunk stream, bounded cross-notification fragment chains and source-described input records. Its unit fixtures are synthetic examples from static RE, not on-air captures. The source-backed beacon/TL/accept/DM-pairing/CCM audit is consolidated in [the connected-link audit](QUEST3_TOUCHPLUS_LINK_AUDIT.md); only the beacon LENGTH accounting and live first-counter/MIC validation remain unresolved before implementing the radio host.
5. Keep the per-controller OV9281/Basalt VIO architecture as a separate hypothesis. TouchFrame's Steam Frame LED tracking is useful as a comparison, not a replacement for onboard self-tracking.
6. Maintain a test matrix by controller family, firmware version, headset/Horizon OS build, transport profile and evidence level.

## Sources and provenance

The exact reviewed source files and their original Git blob SHAs are preserved in [the TouchFrame snapshot index](archives/touchframe-74ae0a6/SNAPSHOT.md). The upstream repository is MIT-licensed; its original `LICENSE` is included in the archive. No binary firmware, OTA image, proprietary headset libraries or unlicensed assets have been copied.
