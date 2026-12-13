# Implementation plan

**Target:** Meta Quest 3 standalone, investigate Touch Pro-compatible input/tracking semantics.  
**Current maturity:** research / software-foundation prototype. Quest 2 APP primitives are host-tested; Quest 3 Touch Plus has a pinned external static-RE reference; Touch Pro remains unverified.  
**Current branch:** `work/pose-wire-encoder-sequence`.

## Architecture boundaries

1. **Pose transport (software foundation implemented):** a fixed 54-byte format, shared no_std encoder/decoder, CRC, sequence diagnostics and independent golden vector. Linux serial I/O and physical UART validation remain.
2. **Sensor acquisition:** OV9281 camera and ICM-42688-P with deterministic timestamping, independent of Meta protocol.
3. **VIO service:** Basalt integration behind a narrow pose-provider interface; no 100 Hz performance promise until target benchmarks pass.
4. **MCU controls and power:** nRF52840 reads physical inputs, drives the selected haptic actuators, owns battery/power state, and provides the real-time radio platform.
5. **Meta radio link:** independent Quest 2 Touch, Quest 3 Touch Plus and Touch Pro / Starlet profiles for beacon/discovery, pairing, main link, encryption, hopping and controller reports. Do not share packet types across families without byte-level evidence and repeatable captures.
6. **Quest integration:** only after radio/pairing state is understood. Keep any rooted-Horizon-OS research test-only and separate from the production controller path.
7. **PCB and enclosure:** released only after exact selected-part pinouts, power rails, antenna/layout constraints, camera/IMU extrinsics and measured thermal behavior are complete.

## Milestones

### M0 — repository and evidence foundation
- [x] Establish root agent instructions and a dated source/evidence register.
- [x] Inspect public controller protocol research and official vendor documentation.
- [x] Audit comparable public radio hosts, controller firmware, IMU/optical tracking pipelines and headset-side compatibility projects at pinned commits; archive redistributable source samples and record restricted/unlicensed sources separately. See [the related-project audit](../research/RELATED_PROJECTS_AUDIT.md) and [source index](../research/archives/comparable-projects/SOURCE_INDEX.md).
- [x] Correct the internal pose frame size and CRC range.
- [x] Add a no-allocation host-testable Rust decoder and CI.
- [x] Observe and record GitHub Actions runs for the initial pose-transport implementation.

### M1 — transport integration
- [x] Add a shared no_std v1 encoder that emits the same 54-byte format as the decoder; Linux applications can use this single authoritative serializer.
- [x] Add a committed 54-byte golden vector and an independent Python standard-library reference encoder; run the cross-language equality check in CI.
- [x] Add sequence diagnostics for 8-bit wrap, missing frames, duplicates and out-of-order frames.
- [x] Add stream resynchronization coverage for fragmented input, noise, dropped bytes and back-to-back frames.
- [x] Add a Linux serial sender/diagnostic utility for pre-encoded v1 frames, with baud/flow-control configuration, fixed-frame/CRC validation, bounded nonblocking writes, sequence diagnostics and dry-run mode.
- [ ] Add a timestamp-aware host fixture/replay tool using recorded sample frames and preserved inter-frame capture timing.
- [ ] Define MCU receive timestamp capture and sample-age policy.
- [ ] Specify a Linux CLOCK_MONOTONIC <-> MCU timer clock bridge; do not infer source sample age from MCU receive time alone.
- [ ] Specify the MCU timer <-> Quest host beacon-time mapping separately, anchored to RADIO ADDRESS events with the on-air preamble correction.
- [ ] Verify serial link error rate and latency on a physical UART pair; host CI and dry-run validation are not hardware qualification.
- [x] Keep the portable no_std test logic executable in a QEMU MPS2-AN386 Cortex-M4 smoke image; the generic CPU model is not an nRF52840 SoC or peripheral emulator.

### M2 — nRF52840 control and radio bench
- [ ] Select an exact RF module/board and capture module datasheet + layout guide.
- [ ] Implement SAADC/button/haptic/power state independently of Meta radio code.
- [x] Build host-simulated APP client state machines: beacon parsing, mask/hop mapping, seek/endpoint attachment, missed slots, invalid hop rejection, duplicate-accept protection and timer/host-clock wrap.
- [x] Add host-time translation with a configurable maximum beacon-anchor age; reject pre-anchor and stale conversions.
- [x] Classify decrypted APP answers as attach, notification, or command reply while preserving notification records as opaque bytes.
- [x] Add RFC 3610 CCM known-answer coverage and APP nonce/AAD plus four-byte-MIC round-trip/tamper tests. An APP-specific ciphertext/MIC vector is not published in the cited research and remains unavailable.
- [x] Add CI-only Renode `v1.17.1` nRF52840 partial-SoC smoke coverage for UARTE0 EasyDMA, ECB AES-128 known-answer output, TIMER0 compare fan-out through PPI to RADIO and GPIOTE, GPIOTE P0.13 task-toggle, modeled RADIO READY_START → ADDRESS/PAYLOAD/END → END_DISABLE packet lifecycle, and direct TASKS_DISABLE; see [the Renode smoke-test guide](../protocol/NRF52840_RENODE_SMOKE.md).
- [ ] Cross-check nRF CCM and AES-ECB/software-CCM implementations against the host reference with silicon known-answer tests. QEMU exercises software CCM; Renode exercises the modeled ECB block only.
- [ ] Implement hardware-timed seek/endpoint TX with fast ramp-up, TIMER compare/PPI, minimum-lead telemetry and late-TX rejection.
- [ ] Explicitly handle RADIO TXIDLE -> DISABLED -> RX and add a regression test for post-TX beacon reception.
- [ ] Measure RADIO ADDRESS-to-preamble timestamp correction, TX on-air offset, AES duration and beacon miss rate on hardware.
- [x] Keep Quest 2 firmware v1.9.2 as an explicitly separate `quest-app-link` reference profile.
- [x] Archive TouchFrame's selected Quest 3 Touch Plus research documents and implementation source at pinned upstream commit `74ae0a699965295a876d39ba84f56b760396f476`; the archive is curated, not a full buildable mirror.
- [x] Audit TouchFrame's Touch Plus connection-request and notification/input fields into a byte-level evidence ledger; preserve source-marked UNKNOWN fields.
- [x] Consolidate the TouchFrame static-RE audit for beacon fields, TL framing, accept, pairing commands and both CCM nonce regimes in [the connected-link audit](../research/QUEST3_TOUCHPLUS_LINK_AUDIT.md); the beacon LENGTH accounting and first steady counter period remain explicitly unresolved.
- [ ] Capture a live connected session to settle beacon LENGTH and validate the first steady-state CCM counter boundary against the uplink MIC.
- [x] Implement a separately typed, partial Quest 3 Touch Plus static-RE parser for the 25-byte request, connected uplink envelope, notification chunks and documented input records. Unknown fields remain opaque; tests use synthetic fixtures derived from the pinned RE, not captured RF.
- [ ] Implement Touch Plus beacon parsing, negotiation/steady-state crypto and downlink TL host only after field/layout ambiguities are resolved and independent known-answer captures are available.
- [x] Implement allocation-free Touch Plus notification reassembly across controller notifications, with per-slot state, fragment-ID/sequence checks, 63-byte aggregate bound and fail-closed recovery.
- [x] Cross-check TouchFrame's archived C fake-controller real-format connection request and CCM-authenticated notification uplink against the separate Rust Touch Plus parser; run the archived two-node simulator at three clock-drift pairs in CI. See [the cross-conformance note](../research/TOUCHFRAME_CROSS_CONFORMANCE.md).
- [ ] Validate Quest 3 Touch Plus against an owned headset/controller and repeatable over-air captures; the current parser is static-RE only.
- [ ] Treat Touch Pro / Starlet pairing, report schema and tracking transport as a third independent research milestone.
- [ ] Record timing histograms with a logic analyzer or RF test fixture.

### M3 — camera/IMU acquisition
- [ ] Select exact OV9281 module and document its regulator/level-shifter schematic.
- [ ] Verify Radxa CM3 connector pin mapping and target board revision.
- [ ] Confirm a working V4L2 capture path, format, frame interval, exposure, and sensor strobe.
- [ ] Confirm ICM-42688-P SPI/IIO driver support in the selected kernel.
- [ ] Validate FSYNC semantics, timestamp jitter, FIFO behavior and dropped-sample detection.

### M4 — VIO characterization
- [ ] Build and pin Basalt dependencies/revisions.
- [ ] Add calibration capture and immutable dataset metadata.
- [ ] Measure capture-to-pose latency, frame drops, CPU, memory, temperature, and power across long-duration runs.
- [ ] Compare tracking quality against a repeatable ground-truth trajectory.
- [ ] Only accept 100 Hz operation if sustained bench results meet an explicit latency/jitter budget.

### M5 — controller protocol reverse engineering
- [ ] Identify target controller family and exact headset/Horizon OS release.
- [ ] Capture discovery/pairing and active-link traffic from an owned test setup.
- [ ] Maintain a byte-level protocol ledger: observed, validated, inferred, unknown.
- [ ] Separate Touch / Touch Plus / Touch Pro findings.
- [ ] Implement safe read-only parsing first; gate state-changing commands behind explicit tests.
- [ ] Validate pairing, reconnect, sleep/wake, battery reporting and both hands on hardware.

### M6 — Touch Pro feature and spatial integration
- [ ] Map thumbstick, trigger, grip, face buttons, thumb-rest force, stylus force, and both trigger capacitive axes to physical sensors.
- [ ] Provide independent trigger and grip VCM haptic channels; a single LRA channel is not equivalent to localized Touch Pro haptics.
- [ ] Decide which features are implemented, unavailable, or approximated; never report missing axes as supported.
- [ ] Determine whether the controller actually requires onboard VIO for the targeted headset path.
- [ ] Verify the pose transport and coordinate-frame alignment using measured transforms.
- [ ] Validate tracking in representative standalone titles only after system-level pairing is stable.

### M7 — hardware release
- [ ] Freeze exact BOM/MPNs and alternate parts.
- [ ] Complete power, thermal, RF, signal-integrity and battery safety reviews.
- [ ] Produce KiCad schematic, PCB, stackup, impedance notes, assembly drawings and test points.
- [ ] Run ERC/DRC and independent layout review.
- [ ] Build a first-article board and publish measured bring-up results before describing it as functional.

## Exit criteria

A milestone is complete only when its artifacts, reproducible commands, test results, hardware/software versions, and limitations are committed. Documentation-only reasoning is not a substitute for a test result. No milestone implies headset compatibility unless the corresponding physical headset/controller test is recorded.
