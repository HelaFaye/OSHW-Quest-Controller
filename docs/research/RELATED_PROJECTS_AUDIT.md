# Related controller, radio-host and tracking projects — source-level audit

**Review date:** 2026-12-11  
**Scope:** source, tests, firmware, hardware notes, CI and current repository state for public projects adjacent to standalone Quest controllers, Touch Plus radio hosting, controller tracking, or headset-side controller compatibility.  
**Evidence rule:** source code and host tests prove that code exists and behaves under the tested model. They do not prove RF interoperability, real-time behavior on target silicon, optical tracking accuracy, or headset compatibility. An upstream README claim is recorded as an author claim unless a reproducible test record is supplied.

## Executive assessment

No public project reviewed here combines all of the desired properties: a self-contained hand controller with onboard camera/VIO, IMU, controls and haptics, plus a verified Quest 3 Touch Pro / Starlet-compatible radio and tracking path.

The closest exact protocol/host project is **TouchFrame**, but its Touch Plus host remains an offline-tested implementation awaiting physical radio validation. **QuestPad** is a valuable nRF52840 host reference for the older Quest Touch generation. **XR-Gate / XR-Controller** provide the strongest adjacent reference for timestamped controller IMU ingestion, clock discipline, optical anchoring and dropout prediction, but the current controller board firmware is an IMU source rather than a finished buttoned hand controller. **HadesVR** is a real DIY-controller architecture built around external optical tracking. The Quest 3 compatibility projects operate on the headset side and are not standalone PC radio hosts. FloV3R is not ready to build.

## Evidence and maturity labels

- **Implemented in source:** the pinned upstream tree contains the relevant implementation.
- **Host-tested / simulated:** repository tests exercise software models, synthetic frames, pseudo-terminals, or a fake device.
- **Author-reported hardware:** the upstream project says a feature works on physical hardware; no independent bench result is implied.
- **Hardware-qualified:** a repeatable physical test with hardware and software versions, capture/logs and measured results is available. None of the Touch Plus host work reviewed here meets this bar.
- **Unknown / not implemented:** source or evidence does not establish the feature. Unknowns are not filled by analogy.

## 1. TouchFrame — closest Touch Plus host and driver

**Pinned source:** [MrCheese5/TouchFrame at 74ae0a699965295a876d39ba84f56b760396f476](https://github.com/MrCheese5/TouchFrame/commit/74ae0a699965295a876d39ba84f56b760396f476), committed 2026-10-04.  
**License:** MIT.  
**Local source snapshot:** docs/research/archives/touchframe-74ae0a6/ (18 selected research documents plus 67 selected implementation files). The selected implementation files are indexed by original Git blob SHA in docs/research/archives/comparable-projects/SOURCE_INDEX.md.

### What is actually implemented

The source tree contains significantly more than the earlier 18-document research snapshot:

- radio-fw has a real C host implementation, fake-controller core, low-level Pulsar/link handling, CCM/crypto, radio engine, nRF hardware abstraction and mode dispatch. The build includes the host core rather than only a protocol document.
- host_core.c implements host slot/beacon scheduling, pairing and connection state, downlink work, timeout/recovery handling, encrypted uplink processing, TL/register operations and controller notification handling.
- ctrl_core.c is a fake controller. It supports placeholder link framing by default and can use the real connected-link format for loopback/simulator testing. It is not a physical Touch Plus controller.
- The simulator exercises the portable host/controller cores with synthetic clock drift and packet loss. Its real-connected-link test path covers pairing/accept, register transactions, input/IMU notifications, notification fragmentation and control echoes.
- The SteamVR driver has a radio source/backend/link path, camera-tracker integration and LED phase-search/feedback code. Tests exercise a fake dongle, state mapping, link recovery and a simulated LED/camera timing model.
- The Quest-side bridge and the Steam Frame-side driver are separate components. TouchFrame's tracking concept uses the Frame's cameras to see the controllers' pulsed IR LEDs, while the radio link supplies IMU/input data. It is not a per-controller onboard camera/VIO architecture.

### What the tests prove — and do not prove

The portable C simulator and Python tests are meaningful source-level evidence. The driver fake-dongle tests separately exercise USB/event framing and SteamVR-facing behavior. The phase-search tests validate a model, not real camera exposure timing.

The pinned protocol notes say the host implementation is built offline but that on-air behavior has not yet been confirmed. The hardware runbook identifies the remaining checks: real nRF52840 scheduling and TX offsets, hardware CCM equivalence, actual pairing/accept, first steady-state counter/MIC alignment, TL idle behavior, live HID throughput, persistence across firmware update, and camera/IR-strobe phase acquisition on the Frame. The top-level README still describes the dongle primarily as a sniffer; the nested radio README describes host and fake-controller modes. Read this as **host code exists; validated physical host operation is still open**, not as evidence of a completed Touch Plus product.

### Reuse decision

This is the highest-value source for a future Touch Plus host: radio scheduling, state-machine boundaries, queue/recovery design, simulation strategy, fake-dongle tests and SteamVR camera integration. Its pairing and CCM details should remain a separate Touch Plus profile and must not be copied into the Quest 2 APP profile or presumed to cover Touch Pro / Starlet. The Steam Frame external-camera strategy is a tracking alternative, not a substitute for the project's intended onboard VIO.

The selected archived C implementation is now part of CI: the upstream two-node simulator passes at three clock-drift pairs, and real-format request/notification bytes emitted by `ctrl_core` are parsed by `quest-touchplus-re`. The cross-check is a source-to-source test of the fake-controller core, not a real controller capture or physical Quest pairing result. See [the test methodology](TOUCHFRAME_CROSS_CONFORMANCE.md).

## 2. QuestPad — older-generation nRF52840 host

**Pinned source:** [Jakey-Jakey/questpad at 0a96a24c090062473bf5e2ae12a30301fea792fa](https://github.com/Jakey-Jakey/questpad/commit/0a96a24c090062473bf5e2ae12a30301fea792fa), committed 2026-10-16.  
**License:** dual MIT / Apache-2.0.  
**Local source snapshot:** docs/research/archives/comparable-projects/questpad-0a96a24/.

QuestPad is a Rust/Embassy nRF52840 firmware project that turns compatible Meta Touch controllers into a USB gamepad. The firmware has a radio/link scheduler, pairing and settings persistence, input/IMU handling, haptics and several USB output modes (generic HID, DS4 and XInput). A PC-side bridge supplies configuration and motion/DSU support.

The useful scheduler pattern is a fixed 2,000 µs beacon grid. It skips full frames rather than sending late and desynchronizing the controller, records late/missed frames, and defers CCM work through the radio/crypto interrupt path. It also gives us a second implementation of the older Pulsar host and an embedded USB HID architecture.

**Compatibility evidence needs a qualification:** the current README says Quest 1 and Quest 2 controllers work and explicitly leaves Quest 3 / 3S Touch Plus untested. The detailed protocol note is more specific about its recorded hardware/firmware setup (controller firmware 1.17.2 and bootloader 1.13.0) and does not provide a separate repeatable Quest 2 capture/log bundle. Treat Quest 2 support as an upstream author claim, not independently verified here. The protocol document describes the legacy DM pairing procedure: the host generates a network ID and 128-bit AES key and writes them to the controller. It says newer controllers appear to use a key-exchange procedure; this older DM path is not documented as supporting that generation.

The GitHub Actions workflow builds the firmware and runs the host-side mapping self-test. The reviewed main link/radio modules do not contain a full fake-radio integration suite comparable to TouchFrame's C simulator. The README's hardware-support statement is useful, but CI is not physical radio qualification.

**Reuse decision:** radio scheduling, late-frame policy, nRF register handling, CCM telemetry, flash settings, pairing UX patterns and USB HID/DSU output are valuable references. Do not reuse its legacy pairing procedure or claim Touch Plus compatibility from its Quest 1/2 status.

## 3. XR-Gate and XR-Controller — IMU ingest, clock discipline and optical/IMU fusion

**XR-Gate:** [vladoshub/xr-gate at 48279248dab798e0116c31932cdf3a5bbdd3ba56](https://github.com/vladoshub/xr-gate/commit/48279248dab798e0116c31932cdf3a5bbdd3ba56), committed 2026-12-03, MIT.  
**Controller firmware:** [vladoshub/xr-controller at edf8f3424608a996364440d9b8a470c9aad7b2b6](https://github.com/vladoshub/xr-controller/commit/edf8f3424608a996364440d9b8a470c9aad7b2b6), committed 2026-09-02, Apache-2.0.  
**Local source snapshots:** docs/research/archives/comparable-projects/xr-gate-4827924/ and xr-controller-edf8f34/.

The XIAO nRF54L15 firmware reads an LSM6DS3TR-C IMU and emits versioned binary records over USB serial at 230400 baud. The protocol includes a 64-byte XCTL sample frame and a 32-byte XCID identity frame, sequence number, device timestamp, sensor values and CRC32. The timestamp is taken around the I²C sensor read, rather than being inferred later from host receive time.

Important limitation: the current firmware fills the IMU/identity/timing fields; its button, axis, battery and other controller-input fields are reserved or invalid. This is an IMU tracker/source board, not a finished handheld controller with working controls.

XR-Gate's host provider adds per-device identity, serial reconnect/staleness handling, drop accounting, a bounded sample path and conversion from device time into host time. Its controller IMU processor performs gyro-bias handling and gravity-referenced orientation estimation. The runtime combines that orientation stream with optical controller-pose anchors and uses inertial prediction to bridge temporary optical loss; it does **not** claim that a standalone IMU can provide stable absolute 6DoF position indefinitely. Its position predictor has explicit hold, prediction and reacquisition policies.

The XR-Gate CI exercises host-side C++/Python regression tests; the XR-Controller CI runs firmware builds and protocol self-tests. The runtime prediction suite is synthetic and extensive, but it does not represent a measured optical tracking accuracy test. The controller firmware includes a manual physical serial verification script; its presence is not proof that we ran it or that the target board passed it.

**Reuse decision:** this is the strongest adjacent source for timestamp preservation, device identity, clock mapping, bounded sample queues, bias calibration, orientation fusion, dropout/reacquisition behavior and an auditable test strategy. It is not a Touch Plus radio implementation. Its design reinforces the project's separation between Linux VIO time, MCU receive time and Quest host time.

## 4. HadesVR — DIY outside-in tracked controllers

**Wand controller:** [HadesVR/Wand-Controller at 82112570fb4df46f8d80b51eee4ed1ec609fd702](https://github.com/HadesVR/Wand-Controller/commit/82112570fb4df46f8d80b51eee4ed1ec609fd702), committed 2023-11-23, MIT.  
**Basic HMD receiver:** [HadesVR/Basic-HMD-PCB at 75a797fc7460026c5d890cc780818cc1d58f2a13](https://github.com/HadesVR/Basic-HMD-PCB/commit/75a797fc7460026c5d890cc780818cc1d58f2a13), committed 2023-11-23, MIT.  
**Local source snapshots:** docs/research/archives/comparable-projects/hadesvr-wand-8211257/ and hadesvr-basic-hmd-75a797f/.

HadesVR's Wand design uses an ATmega328P Pro Mini, an IMU with local Madgwick fusion, nRF24L01 radio, analog stick and tactile/analog controls. A ping-pong-ball diffuser and LEDs provide an externally visible tracking target. The Basic HMD receiver uses separate nRF24 receivers for the controller links and forwards the controller state through its HMD/USB electronics.

The audited firmware uses fixed radio addressing and a simple fixed-size packet path rather than a modern bonded/authenticated controller protocol. The receiver disables nRF24 auto-ack and has dedicated left/right radio paths. The source is a useful example of splitting controller sensing, a simple radio transport and host-side tracking, but it is not a secure or compatible Touch Plus link.

HadesVR obtains 6DoF from external optical tracking through the PSMoveService ecosystem. It does not put a camera and VIO computer in each controller. The project also documents practical mechanical readiness problems: the Wand enclosure was not complete in the reviewed controller repository, and the main project warns against treating its Knuckles build as reliable. The two audited hardware repositories do not provide a comparable automated CI/qualification record.

**Reuse decision:** useful low-cost reference for controller electronics partitioning, externally visible optical markers, controller/HMD radio separation and sensor fusion concepts. Do not reuse the fixed-address RF packet design as the project's final security, timing or compatibility architecture.

## 5. Quest 2 Touch on Quest 3 and QuestControllerProfiles — headset-side compatibility

**Compatibility module:** [LiterallyAxo/quest2-touch-on-quest3 at 6e36c4caa12ced48f4259e31e376a4bc5e9a04c4](https://github.com/LiterallyAxo/quest2-touch-on-quest3/commit/6e36c4caa12ced48f4259e31e376a4bc5e9a04c4), committed 2026-09-24, MIT.  
**Profiles project:** [OrfiDev/QuestControllerProfiles at a029a09917515b014ae5d98479f857e28ab897e0](https://github.com/OrfiDev/QuestControllerProfiles/commit/a029a09917515b014ae5d98479f857e28ab897e0), committed 2026-10-16, GPL-3.0-or-later.

The compatibility module patches Quest 3 headset-side checks so existing Quest 2 Touch controllers can pass the relevant pairing/firmware/LED/SyncBoss gates. It is a systemless, rooted-headset modification with an ELF-aware patcher; it does not implement the controller radio protocol, become a PC radio host, or export pairing secrets.

QuestControllerProfiles goes further on a rooted Quest 3: it retains multiple controller bonds and switches the active per-hand CMS controller session without intentionally restarting the other hand's session. Its native code resolves private firmware/runtime structures and transaction IDs, applies a staged handoff and has rollback logic. Tests include synthetic firmware-layout discovery and device-oriented handoff tests. The project targets a rooted Quest 3 generation (eureka) and does not establish support for Quest 3S or a standalone PC host.

These are potentially useful test fixtures for observing headset-side pairing/session lifecycle and per-hand identity behavior. They are not a production dependency for this project, and their private ABI/root assumptions should remain isolated. The GPL-3.0-or-later source is deliberately referenced rather than copied into the MIT project source tree.

## 6. QuestEscape/research — historical first-Quest firmware research

**Pinned source:** [QuestEscape/research at 46178a93ed7e634b4d39fbb30bf83cdcb2c7d0c9](https://github.com/QuestEscape/research/commit/46178a93ed7e634b4d39fbb30bf83cdcb2c7d0c9), committed 2019-11-24. No repository licence was found, so its code was not copied.

This is useful historical firmware research: it documents old Quest LCON/SPL firmware containers, nRF52 controller firmware, SyncBoss files, IDA loaders/register maps and the BLE companion service. Its own firmware overview says the proprietary Pulsar controller protocol had not yet been identified. It predates the current Touch Plus target by several controller generations and supplies no working modern radio host.

**Reuse decision:** cite it for historical device/firmware architecture and old LCON tooling only. Do not infer current Touch Plus radio behavior from it, and do not redistribute its unlicensed source.

## 7. FloV3R — incomplete hardware concept

**Pinned source:** [Kwiatens/FloV3R at 0bde884da0862158c9ae17fb11a34f6a9e5c7e7e](https://github.com/Kwiatens/FloV3R/commit/0bde884da0862158c9ae17fb11a34f6a9e5c7e7e), committed 2024-10-08. The repository is MIT-licensed.

The README explicitly says not to build it yet. The reviewed tree contains a headset mainboard PCB project/guide but no functional controller firmware, no complete controller PCB source, and placeholder controller-model directories. Several assembly instructions remain TODO. It links external controller model material, but the Git repository itself is not a complete, reproducible controller design.

**Reuse decision:** retain as historical/design inspiration only. Do not use it as an implementation baseline or assume the published project is buildable.

## 8. Independent Touch Plus research scheduled after this review

The official [40C3 programme](https://fahrplan.events.ccc.de/congress/2026/fahrplan/event/magnetar-hacking-the-meta-quest-3-over-the-ether/) schedules **“Magnetar: hacking the Meta Quest 3 over the ether” for 2026-12-29**. Its abstract describes independent reverse engineering of Beacon pairing mode and Pulsar connected mode, plus a sniffer and a device implementation that speaks those protocols to a Quest.

As of this review date (2026-12-11), the talk is still in the future. I did not find a released source tree or full public technical write-up to audit. Treat this as a high-priority follow-up source, not current implementation evidence. Revisit its public slides/video/source after December 29 and compare protocol facts against TouchFrame's pinned record.

## Comparison matrix

| Project | What is actually present | Evidence ceiling from the reviewed source | Fit |
|---|---|---|---|
| TouchFrame | Touch Plus host firmware, simulator, SteamVR driver/camera path | Offline simulation/source; physical host and camera gates remain open | Closest radio/protocol reference |
| QuestPad | Older-generation nRF52840 host and USB gamepad | Author reports Quest 1/2 compatibility; detailed hardware evidence is limited in-tree | Embedded radio/USB reference |
| XR-Gate + XR-Controller | nRF54 IMU source, host ingest, clock mapping, optical/IMU runtime | CI and synthetic host tests; no physical qualification demonstrated here | Strong sensor/timing/fusion reference |
| HadesVR | DIY controller and receiver firmware/PCB, external optical markers | Hardware-oriented hobby project; no formal CI/bench record in audited repositories | Alternative outside-in tracking architecture |
| Quest 2 on Quest 3 / Profiles | Rooted Quest 3 headset compatibility and per-hand session switching | Source and tests; requires patched/rooted headset and private runtime ABI | Test-only headset lifecycle reference |
| QuestEscape | Historical LCON/SPL/SyncBoss firmware RE | Old documentation and tools; Pulsar protocol still unidentified there | Historical context |
| FloV3R | Partial headset PCB and TODO design material | Explicitly not ready to build; no controller firmware | Not an implementation base |
| Magnetar (40C3) | Future public protocol research talk | Abstract only as of 2026-12-11 | Follow-up research lead |

## Implications for OSHW-Quest-Controller

1. Keep the internal Linux-VIO-to-MCU pose transport independent of all Meta radio profiles. The code in this repository should not import a peer's pairing state machine just because its transport uses a similar nRF.
2. Keep Quest 2 APP, Quest 3 Touch Plus and Quest 3 Touch Pro / Starlet as separately typed profiles. TouchFrame and QuestPad are not interchangeable; neither closes Touch Pro acceptance, pairing or report semantics.
3. Keep the timestamp model explicit: camera exposure/sample time, Linux monotonic time, MCU timer/receive time and Quest host beacon time need separate mappings. XR-Gate is the most useful adjacent reference for the sensor-side clocks and loss/reacquisition logic.
4. Retain an external optical tracking fallback as a benchmark option. TouchFrame and HadesVR demonstrate the engineering tradeoffs of visible controller markers and external camera tracking; neither is the project's proposed per-controller VIO system.
5. Keep rooted Quest 3 compatibility experiments test-only. Do not make private CMS hooks, Magisk patches or firmware bypasses a production dependency.
6. Revisit Magnetar after its scheduled 2026-12-29 presentation. Add only facts supported by released material or independently repeatable captures.

### Remaining research gaps

- No live Touch Plus radio capture was produced by this audit; TouchFrame's beacon length and first steady-state CCM counter boundary remain open.
- No on-hardware XIAO nRF54L15 serial/IMU verification was performed here.
- No HadesVR physical build or tracking accuracy test was performed here.
- No Quest 3 / Touch Pro pairing or active-session interoperability test was performed here.
- No reviewed project provides evidence of the target's complete onboard-camera/VIO controller architecture.
