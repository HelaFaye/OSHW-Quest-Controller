# Archived source extracts: Patchvara's Oculus controller protocol series

**Archive date:** 2026-12-11  
**Author:** Patchvara  
**Original article licence notices:** CC BY 4.0 on each article page  
**Project status:** curated partial extracts and metadata, not a complete mirror of the source site.

The summaries and extracts below were prepared for OSHW-Quest-Controller. The original pages remain authoritative. This archive is a modified, partial derivative: retain this attribution, the source URLs and CC BY 4.0 when redistributing it.

## 1. SPL / discovery / pairing

**Original:** [Decoding the Oculus Controller: A Deep Dive into its Proprietary Protocol](https://diary-of-a-wimpy-researcher.org/posts/decoding-the-oculus-controller-protocol/)  
**Posted:** 2026-02-16 · **Updated:** 2026-11-29 · **Author:** Patchvara

The author documents a non-BLE Nordic 2 Mbit/s proprietary radio configuration, 2402 MHz advertisements, 2426 MHz pairing, Curve25519/X25519 key exchange, and an SPL command family for device-management operations. The 2026-11-29 update corrects the channel/frequency description. The author explicitly cautions that independent reverse-engineering results may contain mistakes.

Selected reported facts:
- Discovery uses a five-byte access address with prefix `0xAA` and base `0xFACEB00C`.
- `0x12` exchanges 32-byte X25519 public keys.
- `0x11` sends pairing data with an 8-byte IV and 24-byte encrypted data field.
- The first four bytes of the decrypted pairing data become the APP link base address.
- `0x14` is separately listed as a persistent AES-key write command.
- `0x15` resets; `0x16` enters device-management mode.

The article does not expose a complete byte-level decrypted pairing-data record or prove Touch Pro / Starlet compatibility.

## 2. APP link after pairing

**Original:** [After the Handshake: How an Oculus Controller Actually Talks to the Headset](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-after-the-handshake/)  
**Posted:** 2026-11-27 · **Author:** Patchvara

The author says the APP-link work was tested against a **left Quest 2 controller, firmware v1.9.2**. They describe 2 ms beacons, fixed seek/endpoint response offsets, hopping over 37 channels while skipping 2426 MHz, a 40-bit channel mask, 48-bit microsecond host time, four-byte link base, 16-byte link key, and AES-CCM encrypted controller responses.

Selected protocol structure:
- Seek response: nominal 350 µs, prefix `0x01`.
- Endpoint response offsets: 575, 875, 1175 and 1475 µs, prefixes `0x02` to `0x05`.
- Beacon header: 40-bit mask, raw hop index, 16-bit sync interval and 48-bit host system time.
- Hop seed: `(A0 mod 11) + 5`; raw index advances modulo 37 by seed times elapsed slots.
- The host mask is applied to the selected channel without changing the raw hop index.
- AES-CCM nonce: five zero bytes plus an eight-byte IV; AAD is `S0 & 0xE3`.

The post is independent research, not an official Meta protocol disclosure and not Touch Pro compatibility evidence.

## 3. 350-microsecond timing on nRF52840

**Original:** [350 Microseconds: Racing the Clock on an nRF52840](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-350-microseconds/)  
**Posted:** 2026-12-04 · **Author:** Patchvara

The author reports that the seek-slot response leaves roughly 110 µs for construction, encryption and scheduling after radio airtime, interrupt dispatch, fast ramp-up and timing margin. A software AES implementation is too slow. The described client uses hardware AES-ECB as the CCM block function with software CCM bookkeeping, reporting roughly 60–110 µs to seal an attach response. TIMER compare -> PPI -> RADIO.TXEN performs deadline-critical transmission.

Selected timing details:
- Fast radio ramp-up: about 40 µs.
- RADIO ADDRESS event timestamp: 24 µs after on-air preamble start at 2 Mbit/s.
- Host/local time offset is refreshed from each accepted beacon and checked against monotonicity and oscillator drift.
- The author reports a TXIDLE-to-RX issue after transmit; disabling the radio before arming RX reduced observed missed beacons from 37% to 2.4%.
- Their measured endpoint response was about 590 µs after beacon start; their own emulator used a measured trim. These are fixture-specific measurements, not constants to copy.

The article demonstrates the timing architecture and a real nRF52 implementation, but the protocol tests described in the preceding post use Quest 2 firmware v1.9.2.

## 4. Quest 3 Touch controller teardown

**Original:** [Inside the Oculus3 Controller: A Closer Look](https://diary-of-a-wimpy-researcher.org/posts/oculus3-inside-the-controller/)  
**Posted:** 2024-09-27 · **Updated:** 2026-11-29 · **Author:** Patchvara

This teardown reports an nRF52820 and ATSAMD21G in the disassembled Quest 3 Touch controller, plus board-level SWD points and an uncertain UART-like signal. It is useful hardware context, but the author describes some signal assignments as guesses and does not establish that this is the Touch Pro / Starlet architecture.

## Scope / reuse notes

- The source material is licensed by its author under CC BY 4.0, according to the original pages.
- This project archive contains curated summaries, not the full articles, images, source code, or firmware.
- No reverse-engineered key material, device-specific secrets, or vendor firmware are included.
- Update this archive when a source page changes; record its posted/updated date and the retrieval date rather than silently replacing prior findings.
