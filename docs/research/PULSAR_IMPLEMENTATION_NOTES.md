# SPL and APP/Pulsar protocol research notes

**Research review date:** 2026-12-11  
**Primary author:** Patchvara, *Diary of a Wimpy Researcher*  
**Licence:** CC BY 4.0, as stated on each source article  
**Purpose:** translate the author's public research into implementation constraints and testable requirements for this project.

## Source set and tested scope

The source set is:

1. [Decoding the Oculus Controller: A Deep Dive into its Proprietary Protocol](https://diary-of-a-wimpy-researcher.org/posts/decoding-the-oculus-controller-protocol/) — posted 2026-02-16, updated 2026-11-29; SPL discovery/pairing and command inventory.
2. [After the Handshake: How an Oculus Controller Actually Talks to the Headset](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-after-the-handshake/) — posted 2026-11-27; APP-link beacons, time slots, hopping, attachment, CCM and command delivery.
3. [350 Microseconds: Racing the Clock on an nRF52840](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-350-microseconds/) — posted 2026-12-04; nRF52 client timing, AES implementation, clocks, hardware timer scheduling and radio state bugs.
4. [Inside the Oculus3 Controller: A Closer Look](https://diary-of-a-wimpy-researcher.org/posts/oculus3-inside-the-controller/) — posted 2024-09-27, updated 2026-11-29; Quest 3 Touch-controller teardown observations.

The APP-link article explicitly says its protocol tests were performed with a **left Quest 2 controller running firmware v1.9.2**. The timing article builds on that work. The 2024 teardown describes a Quest 3 controller and identifies nRF52820 plus ATSAMD21G, but does not show that the same radio observations were validated against Quest 3 firmware. None of these sources establishes Touch Pro / Starlet compatibility. Treat them as valuable independent protocol research, not as a target-device compatibility certificate.

These source extracts are deliberately a project-authored summary rather than complete copies of the articles. Preserve links to the originals and their CC BY 4.0 licence notices. Any later redistribution of verbatim excerpts must retain author attribution, source link, licence and indication of modifications.

## SPL: discovery and pairing

The updated SPL article distinguishes the device-management / bootloader link from real-time APP traffic.

| Property | Reported value | Evidence status |
|---|---|---|
| PHY | Nordic proprietary 2 Mbit/s GFSK | Reported by independent reverse engineering |
| Whitening | Disabled | Reported |
| CRC | 24-bit, init `0xFFFFFF`, polynomial `0x108421` | Reported |
| Advertisement channel | 2402 MHz (BLE channel 37) | Corrected in 2026-11-29 update |
| Pairing channel | 2426 MHz (BLE channel 38) | Corrected in 2026-11-29 update |
| Advertisement address | Prefix `0xAA`, base `0xFACEB00C` | Reported |
| Advertisement cadence | About 100 ms for roughly 60 seconds | Reported |
| Pairing key exchange | X25519 via command `0x12` | Reported |
| Pairing data | Command `0x11`, 8-byte IV plus 24-byte encrypted data | Reported |
| Transition | Command `0x15` reset | Reported |

The X25519 exchange is described as host public key (32 bytes) followed by controller public key (32 bytes). The host then sends `PairingData` with an 8-byte IV and 24-byte encrypted payload. The author states that the first four decrypted payload bytes become the new APP link base address. The public write-up does **not** give a complete, byte-for-byte authenticated plaintext layout for all 24 bytes. Do not silently assume the 24-byte ciphertext decrypts to only a 4-byte address and 16-byte AES key with no additional fields/padding; that specific layout still needs a capture or fuller source-code confirmation.

The SPL inventory distinguishes:
- `0x11 PairingData`: encrypted data used during pairing;
- `0x12 SetupX25519Keys`: 32-byte public-key exchange;
- `0x14 WriteAESKey`: a separate persistent key-writing command with 4-byte metadata plus a 16-byte key;
- `0x15 Reset`: restart / exit pairing mode;
- `0x16 ResetDMMode`: restart into device-management mode.

Do not conflate `0x14 WriteAESKey` with `0x11 PairingData`. Treat all state-changing and destructive SPL operations as explicit, separately guarded tests. The source inventory and observed command direction/payload sizes must be pinned per controller family.

## APP link: time slots, channels, and addressing

After SPL pairing, the controller and host share a 4-byte link address and 16-byte AES key. APP is a host-beaconed, time-slotted radio link at 500 frames/second (2 ms per frame). It is not a continuation of SPL on the fixed 2426 MHz pairing channel.

### Physical/link framing

- 2 Mbit/s Nordic proprietary GFSK, whitening disabled.
- One-byte preamble, five-byte address (one-byte prefix plus four-byte link base).
- APP packet header uses S0 and LEN; body is reported as 0–70 bytes.
- 24-bit CRC, polynomial `0x108421`, init `0xFFFFFF`.
- Prefix `0xF0`: host beacon.
- Prefix `0x01`: seek / attach response.
- Prefixes `0x02` through `0x05`: joined endpoint responses.
- The link supports up to four endpoints in the author's description.

### Slot offsets

Offsets are measured from the start of the beacon on air, not from a software callback timestamp.

| Response | Nominal offset | Prefix |
|---|---:|---:|
| Seek / attach | 350 µs | `0x01` |
| Endpoint 1 | 575 µs | `0x02` |
| Endpoint 2 | 875 µs | `0x03` |
| Endpoint 3 | 1175 µs | `0x04` |
| Endpoint 4 | 1475 µs | `0x05` |

An unattached controller requests attachment in the seek slot using 14 plaintext bytes before CCM: `00 01`, 8-byte device ID, and a 4-byte controller type. The host's accept payload is described as `01 00 02`, device ID (8 bytes), and endpoint (1 byte). The host should send one accept per attach request rather than repeating an accept that could be interpreted as a command by an already-attached controller.

The host listens on both seek and endpoint prefixes during the accept/connected states. The source describes the controller dropping the link after more than 24 missed beacons and the host dropping an endpoint after 32 missed answers. These thresholds should be verified on the actual target family before becoming fixed implementation constants.

### Beacon body

The beacon has S0 `0x04` and a 14-byte header:

| Offset | Size | Field |
|---:|---:|---|
| 0 | 5 | 40-bit channel map; logical channel c is bit c+3 |
| 5 | 1 | raw hop index (0–36) |
| 6 | 2 | synchronization interval, in slots |
| 8 | 6 | system time (u48 µs) at beacon start |
| 14 | up to 56 | payload |

Beacon payloads are not encrypted and must not be empty. Idle is 12 zero bytes. The other described forms are Accept, Command and Ack.

### Frequency hopping

The APP link uses 37 logical channels on a 2 MHz raster, excluding the 2426 MHz SPL channel:

```text
RF MHz = 2404 + 2*c,  c = 0..10
RF MHz = 2406 + 2*c,  c = 11..36
```

The link seed is `s = (A0 mod 11) + 5`, where A0 is the first byte of the link address. The raw index advances as `r = (r + s*Δ) mod 37`. The raw sequence must not be mutated by channel-mask remapping. The host map must set no bits outside 0–36, allow at least eight channels, and include at least one seek channel (0, 17, 36). Unattached clients dwell on the three seek channels in turn.

The APP article gives a worked conformance vector for link address prefix `3d…` (seed 11), including a mask excluding logical channels 10–19. Reproduce that table in host unit tests before implementing the radio state machine.

## APP encryption

Every controller answer is authenticated and encrypted using AES-128-CCM with the paired 16-byte link key, a 4-byte MIC, 13-byte nonce, two-byte length field, and one byte of associated data.

- Nonce: five zero bytes plus the 8-byte IV.
- IV: little-endian 48-bit `beacon_system_time + n*2000` followed by the beacon's 16-bit sync interval.
- AAD: `S0 & 0xE3`.
- `n`: number of slots advanced from the relevant beacon, normally zero; it is not the endpoint number.

A host implementation may need to test candidate beacon references when matching a delayed answer; the author's implementation tries the latest beacon, previous beacon, then one slot after latest. Keep this behavior in tests rather than relying on a single timing path.

## The 350 µs deadline and actual nRF52840 implementation

The timing article gives a concrete seek-slot budget:

| Component | Reported time |
|---|---:|
| Beacon airtime (37 bytes at 2 Mbit/s) | ~148 µs |
| Interrupt/event dispatch | ~30 µs |
| Fast radio TX ramp-up | 40 µs |
| Scheduling margin | 20 µs |
| Available build/encrypt/schedule interval | ~110 µs |

The author measures roughly 6.5 µs per AES block using the nRF52 AES-ECB peripheral. Software AES on the Cortex-M4 is reported at roughly 120 µs per block and is too slow for the seek deadline. Their client firmware performs the CCM (CBC-MAC and CTR bookkeeping) in software while calling the hardware AES-ECB peripheral as the block cipher; the complete seal is reported at roughly 60–110 µs. The author notes that the nRF52840 CCM peripheral likely matches the controller's own implementation, but this particular client technique demonstrates that AES-ECB hardware plus software CCM can also fit.

The answer TX is not started by a late software callback. Firmware precomputes the deadline and arms TIMER compare -> PPI -> RADIO.TXEN, with fast ramp-up enabled. If the deadline cannot be met, the response is skipped and counted; it is not transmitted late. Record minimum TX lead time and deadline-miss counts.

### Timestamp semantics and clock mapping

The article emphasizes that protocol times refer to the first bit of the preamble (on-air packet start). The nRF52 RADIO ADDRESS event arrives 24 µs later at 2 Mbit/s: one preamble byte plus five address bytes. Do not subtract the later S0/LEN/S1 header as if it preceded ADDRESS; the article describes that mistake as a 12 µs error.

The client's local TIMER clock and the host's 48-bit beacon system time are distinct clocks. The author's client maintains `offset = host_system_time - local_time` and replaces it on each accepted beacon, subject to monotonicity and drift checks. The post uses a 50 ppm drift bound plus 50 µs slack as an example; this is a measurement/board policy, not a universally valid oscillator guarantee. The nRF timer is 32-bit and wraps about every 71 minutes, so the implementation extends it to 64-bit software time.

The article's time mapping is directly relevant to the proposed VIO architecture: pose timestamps generated by the Linux RK3566 cannot be compared directly with the nRF local timer or the Quest host beacon clock. The implementation needs two explicit clock mappings (Linux-to-MCU, then MCU-to-host) or a separately justified timestamping method with measured UART and pipeline latency. Do not forward Linux `CLOCK_MONOTONIC` as if it were already Quest host time.

### Radio state-transition gotcha

The timing article reports a reproducible nRF52 issue: after TX the RADIO peripheral may remain in TXIDLE, causing a subsequent RXEN to be ignored unless the radio is disabled first (or the equivalent END->DISABLE shortcut is configured). The author's measured missed-beacon rate fell from 37% to 2.4% after the fix. This must be a regression test and logic-analyzer observation in the client radio bring-up plan.

### Measured answer time is not a universal constant

The author measured a real endpoint response at about 590 µs after beacon start, versus nominal 575 µs. Their emulator initially arrived at 601 µs, then a 4 µs trim matched their real controller on their two-dongle setup. The 590 µs measurement and 4 µs trim are calibration observations for that setup, not constants to copy into this project. Measure ADDRESS/TX event and on-air timing on our own board and compare against the selected real target controller.

## Consequences for this project's architecture

1. The intended custom controller is an APP **client**. Implement client beacon acquisition, clock mapping, seek/endpoint response scheduling, and host-time reports; do not begin by treating the nRF as the host dongle.
2. The nRF52840 is a plausible single-chip controller-radio MCU. The timing article demonstrates actual timing/crypto techniques on nRF52840-class hardware. The RK3566 is justified only for camera/VIO compute, not as a radio deadline coprocessor.
3. Prototype the radio with a separate known-good Quest 2 test profile as a development fixture if available, but keep its identity and acceptance status separate from Quest 3 Touch Plus and Touch Pro.
4. Implement deterministic protocol state machines and timing simulation on the host before touching RF; test independent local/host clock rates, wrap, missed beacons, mask changes, re-attach, CCM vectors, and late-TX rejection.
5. On hardware, use TIMER capture and PPI for timestamp/TX-critical paths. Measure preamble-referenced timing with a logic analyzer/RF setup; don't use ISR entry time as the protocol timestamp.
6. Add a measured Linux-to-MCU clock bridge. The current UART v1 packet carries Linux `CLOCK_MONOTONIC`; it is not yet sufficient to construct host-time IMU/VIO reports without synchronization.
7. Keep Touch Pro pairing/APP behavior as unverified until an actual Touch Pro or authoritative target-specific capture validates it.

## Open questions

- Exact controller-family scope of all SPL command details and pairing payload layout, especially the remaining bytes in the decrypted 24-byte `PairingData` payload.
- Exact APP-link profile and report schema accepted by Quest 3 Touch Plus and Touch Pro / Starlet.
- Whether Touch Pro uses the same SPL and APP implementation, modified commands, extra gating, additional transports, or a separate tracking channel.
- Real oscillator accuracy, clock offset/jitter, radio timestamp calibration, and answer offsets on the custom PCB/module.
- Linux-to-MCU clock transfer mechanism and measured sensor-capture-to-radio-report latency.
- Whether the RK3566 has enough sustained VIO throughput and energy budget; the radio research does not answer that question.
