# Feasibility and evidence register

**Updated:** 2026-12-11  
**Project maturity:** research / software-foundation prototype  
**Rule:** a plausible part choice is not an integrated, qualified design.

## Findings that change the supplied handoff

### 1. nRF52840 can implement the radio primitives

**Status: manufacturer-supported silicon capability; target Meta profile not yet validated.**

Nordic's nRF52840 Product Specification documents Nordic proprietary 1 Mbit/s and 2 Mbit/s radio modes, configurable packet addressing/CRC/whitening, EasyDMA, PPI, and a dedicated CCM peripheral. The CCM peripheral can be synchronized with RADIO and uses EasyDMA; the product spec describes it completing encryption/decryption during packet time.

This contradicts the handoff's blanket assertion that an nRF52-class MCU cannot physically meet the 2 Mbit/s radio timing. A second processor is not required merely to implement a 2 Mbit/s proprietary radio link. An independent implementation, QuestPad, reports a working nRF52840 dongle implementation of the Quest 1/2 Touch controller link.

**Important limitation:** QuestPad's own README marks Quest 3 / 3S Touch Plus as untested and does not establish Touch Pro support. The exact pairing, addressing, beacon, channel map, encryption nonce, packet schedule, and device-family behavior required by this project must be independently captured and validated. Do not copy a QuestPad profile into a Touch Pro implementation by assumption.

### 2. Quest 3 controller protocol research is not equivalent to Touch Pro compatibility

**Status: protocol family identified; exact target integration unknown.**

Public reverse-engineering sources describe the Quest controller link as a proprietary protocol, and the 40C3 Magnetar abstract distinguishes beacon mode from Pulsar. That establishes useful research directions, not a complete compatibility contract for this project. QuestPad's verified protocol write-up is for Quest 1 Touch controllers and explicitly says Quest 3 / 3S Touch Plus remains untested. Meta's official Touch Pro developer documentation describes Touch Pro input axes and haptics, but does not publish a low-level pairing or pose transport specification.

The supplied claims about `Starlet`, X25519 exchange, GkSync, exact controller type values, Wi-Fi Direct credentials, IP address, UDP pose structure, and room-map alignment remain **unverified** until supported by captured traffic, reproducible binary analysis notes, or authoritative documentation. Keep these fields unknown rather than guessing.

### 3. Supplied pose frame is mathematically 54 bytes, not 46

**Status: corrected in software.**

The declared fields total 54 bytes. A 46-byte buffer, a CRC over bytes 0–43, or the Rust `PACKET_LEN = 46` shown in the handoff would truncate the velocity and checksum fields. The internal transport implementation now uses a 54-byte layout and CRC over bytes 0–51. See [POSE_UART_V1.md](../protocol/POSE_UART_V1.md).

The Linux `CLOCK_MONOTONIC` timestamp and nRF local timer are different clock domains. Direct subtraction is invalid without an explicit offset/discipline mechanism. The initial implementation only extrapolates when the caller supplies elapsed time measured entirely in the MCU clock domain, and it rejects stale samples.

### 4. OV9281 rail in the handoff is wrong for the bare sensor

**Status: manufacturer document verified; carrier/module implementation still to be selected.**

OMNIVISION's OV9281 product brief, revision 1.4 (May 2024), specifies nominal sensor supplies of 2.8 V analog, 1.2 V core, and 1.8 V I/O. The handoff's proposed 1.5 V camera-core rail is not supported by that product brief. Do not apply 1.5 V to the bare sensor's core supply. A breakout module may add its own regulators/level shifting; obtain and check the exact module schematic before deriving a carrier rail plan.

The product brief also confirms global shutter, 2-lane MIPI, 1280×800 at up to 120 fps, supported 640×400 output size, 2×2 monochrome binning, frame synchronization, and built-in strobe control. It does not prove that the selected module, Radxa kernel, device tree, or Basalt pipeline delivers 640×400 at 100 fps.

### 5. Radxa CM3 camera connector I²C mapping is connector-specific

**Status: Radxa documentation verified.**

On the Radxa CM3 camera interface, Camera 1 exposes I²C0_SDA/I²C0_SCL, CAM_CLKOUT0, CAM_GPIO, and CSI clock/data lanes 0 and 1. Camera 2 exposes I²C2_SDA_M1/I²C2_SCL_M1 and CSI clock/data lanes 2 and 3. The handoff assigns I²C2_M1 while describing the Camera 1 connector; reconcile this before creating a schematic or device-tree overlay.

The current Radxa product page lists RK3566 quad Cortex-A55 at 1.8 GHz, not the fixed 2.0 GHz claim in the handoff. CM3 memory/eMMC/Wi-Fi options depend on the exact ordered SKU. The requested 2 GB / 16 GB configuration must be tied to a purchasable part number before procurement.

### 6. VIO performance is an unmeasured gate

**Status: no benchmark.**

Basalt on RK3566 at 100 Hz, configured with seven states/keyframes, cannot be inferred from CPU core count or camera sensor frame-rate capability. Measure actual capture-to-pose latency, dropped frames, CPU utilization, memory pressure, thermal steady state, and energy consumption on the exact CM3 SKU and kernel. Keep the intended camera rate configurable; 100 Hz is a target, not a verified operating point.

### 7. Touch Pro feature completeness needs an explicit input matrix

**Status: Meta developer API documentation verified.**

Meta's Touch Pro developer documentation identifies additional axes for thumb-rest force, stylus force, and index-trigger capacitive curl/slide. It also specifies two localized voice-coil motor (VCM) actuators: one on the trigger and one on the grip. The supplied BOM lists a conventional Hall trigger/stick and one LRA plus DRV2605L; it therefore does not implement the documented input and localized-haptics feature set. An emulated profile must list each exposed input and haptic feature, its proposed sensor/actuator, and its test status; do not equate a Touch/Touch Plus input map with Touch Pro.

## Hardware release blockers

No schematic/PCB should be released until the following are closed:

- exact CM3 SKU, connector and antenna configuration;
- selected OV9281 module schematic and connector pinout;
- bare-sensor versus module power architecture;
- all camera I/O voltages and CSI lane mapping;
- exact ICM-42688-P datasheet revision, pin-level schematic, FSYNC mode and Linux driver support on the selected kernel;
- nRF module antenna keep-out, RF matching/layout rules and power budget;
- charger, battery, boost converter and thermal derating calculations;
- VIO performance and energy measurements on target hardware;
- measured IMU/camera temporal offset and extrinsic calibration;
- verified target controller protocol and a repeatable Quest 3 / Touch Pro pairing test.

## Current engineering decisions

1. Implement the internal pose transport independently of the proprietary radio link.
2. Keep all protocol profiles evidence-backed and controller-family-specific.
3. Use the nRF52840 for a radio feasibility prototype; do not add the RK3566 just to meet the 2 Mbit/s radio deadline.
4. Retain the RK3566 only as a VIO-compute hypothesis until real-time and energy benchmarks pass.
5. Defer the PCB BOM and pin-accurate KiCad design until module-level electrical facts are verified.


## 8. Diary of a Wimpy Researcher SPL/APP research changes the radio implementation plan

**Status: strong independent implementation evidence for the Quest 2 Touch protocol; target-family support still unverified.**

Patchvara's SPL article (2026-02-16, updated 2026-11-29) and companion APP-link and timing articles (2026-11-27 and 2026-12-04) provide much more than a generic radio capability assertion. The author describes a working nRF52840 PCA10059 dongle that can operate as host or client, and documents a 2 ms beacon link, 350 µs seek slot, 37-channel hopping, AES-CCM, timer/PPI scheduled TX, clock re-anchoring, and observed radio-state pitfalls. See [PULSAR_IMPLEMENTATION_NOTES.md](PULSAR_IMPLEMENTATION_NOTES.md) and source records S-11 through S-14.

**Scope limitation:** the APP-link article explicitly states its tests were made against a left Quest 2 controller running firmware v1.9.2. The Quest 3 teardown is a separate 2024 controller hardware investigation. These sources do not prove Touch Pro / Starlet pairing, controller type acceptance, Horizon OS gating, or the Quest 3 pose transport.

Key implementation corrections:
- Pairing uses SPL on 2426 MHz, but the APP link then hops over 37 channels and intentionally skips 2426 MHz. Do not model APP as fixed-channel 2426 MHz traffic.
- The `0x11 PairingData` wire body is reported as 8-byte IV plus 24-byte encrypted data. This is distinct from the `0x14 WriteAESKey` command. The complete decrypted 24-byte payload remains insufficiently specified by the post.
- The APP beacon carries a 40-bit channel map, raw hop index, 16-bit sync interval and 48-bit host system time.
- The nRF can fit seek-slot crypto using the AES-ECB peripheral as the block cipher with software CCM bookkeeping; full seal is reported at approximately 60–110 µs. The nRF52840 CCM peripheral is another option, but its timing must be benchmarked on our implementation.
- Radio deadlines must use hardware timer/PPI scheduling and late-TX rejection, not interrupt-driven best-effort sends.
- RADIO ADDRESS timestamps are 24 µs after preamble start at 2 Mbit/s; all protocol timing must normalize to the on-air start.
- The nRF local timer must be extended over wrap and mapped to the Quest host time carried by each beacon. Never compare Linux `CLOCK_MONOTONIC`, MCU-local time, and Quest host time without explicit conversion.
- The nRF radio must transition out of TXIDLE before the next RXEN; add a targeted regression/bench test.

The proposed SoM is not justified by radio timing. The nRF52840 remains the intended radio/control client; the RK3566 remains a VIO compute hypothesis. The VIO pipeline needs a Linux-to-MCU clock mapping in addition to the MCU-to-Quest-host mapping before its pose timestamps can safely populate host-time controller reports.
