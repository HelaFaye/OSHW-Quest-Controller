# Source register

Research retrieval date: **2026-12-11**. The URLs below are the source records used by the initial feasibility review. Proprietary manufacturer PDFs are referenced by exact document URL/revision rather than copied into this repository; redistribution rights are not assumed.

| ID | Source | Revision / date | Use in this project |
|---|---|---|---|
| S-01 | [Nordic nRF52840 RADIO product specification](https://docs.nordicsemi.com/r/bundle/ps_nrf52840/page/radio.html) | Current online product specification, checked 2026-12-11 | Confirms 1/2 Mbit/s Nordic proprietary radio modes and programmable radio features. |
| S-02 | [Nordic nRF52840 CCM product specification](https://docs.nordicsemi.com/r/bundle/ps_nrf52840/page/ccm.html) | Current online product specification, checked 2026-12-11 | Confirms hardware AES-CCM, EasyDMA and synchronization with RADIO. |
| S-03 | [Nordic nRF52840 PPI product specification](https://docs.nordicsemi.com/r/bundle/ps_nrf52840/page/ppi.html) | Current online product specification, checked 2026-12-11 | Documents peripheral event/task interconnect. |
| S-04 | [QuestPad README](https://github.com/Jakey-Jakey/questpad/blob/main/README.md) | Repository main branch, checked 2026-12-11 | Establishes QuestPad's scope and its own explicit statement that Quest 3 / 3S Touch Plus is untested. |
| S-05 | [QuestPad protocol write-up](https://github.com/Jakey-Jakey/questpad/blob/main/PROTOCOL.md) | Repository main branch, checked 2026-12-11 | Primary public implementation reference for Quest 1 Touch controller radio and host-side nRF52840 implementation. Not treated as Touch Pro evidence. |
| S-06 | [40C3: Magnetar — hacking the Meta Quest 3 over the ether](https://events.ccc.de/congress/2026/hub/de/event/magnetar-hacking-the-meta-quest-3-over-the-ether/) | 40C3 event page, checked 2026-12-11 | Identifies separate beacon and Pulsar controller protocols and reverse-engineering work. No exploit implementation or exploit details are project dependencies. |
| S-07 | [Meta Touch Pro controller developer documentation](https://developers.meta.com/vr/documentation/unity/unity-touch-pro-controllers/) | Updated 2026-08-26; checked 2026-12-11 | Official Touch Pro thumb-rest/stylus/trigger-capacitive axes and two localized VCM haptics (trigger + grip). Does not publish low-level pairing or pose packet format. |
| S-08 | [OMNIVISION OV9281 product brief](https://www.ovt.com/wp-content/uploads/2024/05/OV9281-PB-v1.4-WEB.pdf) | Revision 1.4, May 2024 | Bare-sensor supply rails, image modes, global shutter, MIPI, frame sync and strobe features. |
| S-09 | [Radxa CM3 hardware interface description](https://docs.radxa.com/en/som/cm/cm3/hardware-design/hardware-interface) | Current online hardware document, checked 2026-12-11 | Connector-specific CM3 Camera 1 / Camera 2 signal mapping. |
| S-10 | [Radxa CM3 product page](https://radxa.com/products/compute-module/cm3/) | Current product page, checked 2026-12-11 | RK3566 platform capabilities and advertised SKU options. |

| S-11 | [Decoding the Oculus Controller: A Deep Dive into its Proprietary Protocol](https://diary-of-a-wimpy-researcher.org/posts/decoding-the-oculus-controller-protocol/) | Posted 2026-02-16, updated 2026-11-29; checked 2026-12-11 | Patchvara's SPL discovery and X25519 pairing write-up; the page states CC BY 4.0. |
| S-12 | [After the Handshake: How an Oculus Controller Actually Talks to the Headset](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-after-the-handshake/) | Posted 2026-11-27; checked 2026-12-11 | APP beacon, slot, hop, encryption and command details. Explicit test scope: left Quest 2 controller firmware v1.9.2. CC BY 4.0. |
| S-13 | [350 Microseconds: Racing the Clock on an nRF52840](https://diary-of-a-wimpy-researcher.org/posts/oculus-app-link-350-microseconds/) | Posted 2026-12-04; checked 2026-12-11 | nRF52 seek-slot timing, AES-ECB/software-CCM, TIMER/PPI, clock mapping and TXIDLE/RX findings. CC BY 4.0. |
| S-14 | [Inside the Oculus3 Controller: A Closer Look](https://diary-of-a-wimpy-researcher.org/posts/oculus3-inside-the-controller/) | Posted 2024-09-27, updated 2026-11-29; checked 2026-12-11 | Quest 3 Touch teardown reporting nRF52820 and ATSAMD21G; distinct from Touch Pro proof. CC BY 4.0. |

See [PULSAR_IMPLEMENTATION_NOTES.md](PULSAR_IMPLEMENTATION_NOTES.md) and [ARCHIVED_SOURCE_EXTRACTS_PATCHVARA.md](archives/ARCHIVED_SOURCE_EXTRACTS_PATCHVARA.md) for the structured source extracts, limitations, attribution and reuse notes.

| S-15 | [RFC 3610: Counter with CBC-MAC (CCM)](https://www.rfc-editor.org/rfc/rfc3610) | September 2003 | Standard CCM test vectors; Packet Vector #1 is used to validate the generic crypto library implementation, not as a Quest protocol-specific vector. |

| S-16 | [TouchFrame — Quest 3 Touch Plus radio and Steam Frame controller driver](https://github.com/MrCheese5/TouchFrame) | Upstream commit `74ae0a699965295a876d39ba84f56b760396f476`, retrieved 2026-12-12; MIT | Independent static RE of Quest 3 Touch Plus connected-link/pairing, input peripherals, IMU, haptics and Steam Frame camera-tracking integration. Selected documentation snapshot archived at `archives/touchframe-74ae0a6/`. Not Touch Pro / Starlet evidence; upstream reports radio host needs physical dongle validation and LED/camera Gate B remains open. |

## Provenance and archival policy

- This committed table is the immutable source index for the initial review. When a source changes, add a new dated row or a revision note; do not silently rewrite an earlier conclusion.
- Where redistribution is allowed, archive the exact source artifact and record its SHA-256, source URL, retrieval date and licence.
- For copyrighted datasheets, archive metadata and a stable source URL; do not commit a copy without an explicit right to redistribute it.
- For reverse-engineering work, preserve original captures and logs as read-only artifacts. Record capture device, firmware/Horizon OS version, date, radio configuration and SHA-256 alongside derived analysis.
- Third-party repositories are references, not copied project code. Any later code reuse must first check the upstream licence and preserve attribution and licence notices.
