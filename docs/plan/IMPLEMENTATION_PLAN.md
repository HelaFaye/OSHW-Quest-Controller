# Implementation plan

**Target:** Meta Quest 3 standalone, investigate Touch Pro-compatible input/tracking semantics.  
**Current maturity:** research / software-foundation prototype.  
**Current branch:** `work/pose-wire-foundation`.

## Architecture boundaries

1. **Pose transport (implemented first):** a fixed, tested wire format between Linux VIO compute and MCU.
2. **Sensor acquisition:** OV9281 camera and ICM-42688-P with deterministic timestamping, independent of Meta protocol.
3. **VIO service:** Basalt integration behind a narrow pose-provider interface; no 100 Hz performance promise until target benchmarks pass.
4. **MCU controls and power:** nRF52840 reads physical inputs, drives the selected haptic actuators, owns battery/power state, and provides the real-time radio platform.
5. **Meta radio link:** independent controller-family profiles for beacon/discovery, pairing, main link, encryption, hopping and controller reports. This remains research until packet captures and a repeatable headset test validate each step.
6. **Quest integration:** only after radio/pairing state is understood. Keep any rooted-Horizon-OS research test-only and separate from the production controller path.
7. **PCB and enclosure:** released only after exact selected-part pinouts, power rails, antenna/layout constraints, camera/IMU extrinsics and measured thermal behavior are complete.

## Milestones

### M0 — repository and evidence foundation
- [x] Establish root agent instructions and a dated source/evidence register.
- [x] Inspect public controller protocol research and official vendor documentation.
- [x] Correct the internal pose frame size and CRC range.
- [x] Add a no-allocation host-testable Rust decoder and CI.
- [x] Observe and record GitHub Actions runs for the initial pose-transport implementation.

### M1 — transport integration
- [ ] Add a Linux encoder that emits the same 54-byte format.
- [ ] Add serial framing tests with fragmented reads, dropped bytes, noise and sequence wrap.
- [ ] Define MCU receive timestamp capture and sample-age policy.
- [ ] Specify a Linux CLOCK_MONOTONIC <-> MCU timer clock bridge; do not infer source sample age from MCU receive time alone.
- [ ] Specify the MCU timer <-> Quest host beacon-time mapping separately, anchored to RADIO ADDRESS events with the on-air preamble correction.
- [ ] Add a host-side fixture/replay tool using recorded sample frames.
- [ ] Verify serial link error rate and latency on a physical UART pair.

### M2 — nRF52840 control and radio bench
- [ ] Select an exact RF module/board and capture module datasheet + layout guide.
- [ ] Implement SAADC/button/haptic/power state independently of Meta radio code.
- [x] Build host-simulated APP client state machines: beacon parsing, mask/hop mapping, seek/endpoint attachment, missed slots, invalid hop rejection, duplicate-accept protection and timer/host-clock wrap.
- [x] Add host-time translation with a configurable maximum beacon-anchor age; reject pre-anchor and stale conversions.
- [x] Classify decrypted APP answers as attach, notification, or command reply while preserving notification records as opaque bytes.
- [x] Add RFC 3610 CCM known-answer coverage and APP nonce/AAD plus four-byte-MIC round-trip/tamper tests. An APP-specific ciphertext/MIC vector is not published in the cited research and remains unavailable.
- [ ] Cross-check nRF CCM and AES-ECB/software-CCM implementations against the host reference with hardware known-answer tests.
- [ ] Implement hardware-timed seek/endpoint TX with fast ramp-up, TIMER compare/PPI, minimum-lead telemetry and late-TX rejection.
- [ ] Explicitly handle RADIO TXIDLE -> DISABLED -> RX and add a regression test for post-TX beacon reception.
- [ ] Measure RADIO ADDRESS-to-preamble timestamp correction, TX on-air offset, AES duration and beacon miss rate on hardware.
- [ ] Keep Quest 2 firmware v1.9.2 as a separate reference profile; do not mark Quest 3 Touch Plus or Touch Pro compatible from this test fixture.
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
