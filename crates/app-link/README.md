# APP/Pulsar client simulator

This crate contains allocation-free APP-link primitives suitable for host simulation and later nRF52840 integration.

**Evidence scope:** it models Patchvara's publicly described profile, whose APP-link tests used a left Quest 2 controller on firmware v1.9.2. It is not a Touch Pro / Starlet implementation or a Quest 3 compatibility claim.

Implemented:
- beacon parsing and payload bounds;
- 40-bit little-endian channel map parsing and validation;
- raw-hop generation and channel-mask remapping;
- 75 ms seek-channel dwell schedule;
- 48-bit host-clock extension and beacon-to-local clock discipline with freshness-bounded host-time translation;
- 32-bit MCU timer extension;
- attachment accept matching and endpoint response slot selection;
- receive-window and deadline-aware TX compare calculation;
- APP CCM nonce/AAD construction and AES-128-CCM with a four-byte MIC;
- received-channel consistency and no-reassignment-on-duplicate-accept guards;
- authenticated plaintext answer classification (attach, notification, command reply), while leaving notification records opaque.

Tests: 25 unit tests, including the published six-slot hopping vector, RFC 3610 CCM Packet Vector #1, APP four-byte-MIC round trip/tamper rejection, timer/host clock wrap, invalid clock sample handling, and attachment/deadline regressions.

Not implemented:
- nRF52840 RADIO/TIMER/PPI register driver;
- RF packet capture, oscillator calibration or physical timing validation;
- notification record/tag decoding and button/stick/touch/IMU field serialization;
- full SPL/X25519 pairing;
- Touch Plus or Touch Pro / Starlet acceptance and report schema.

The radio driver must supply a captured RADIO ADDRESS timestamp and the channel actually used. The simulator corrects the timestamp by 24 µs to recover on-air preamble start, but real hardware must verify this timing against its radio configuration.

Run:
    cargo test -p quest-app-link
    cargo clippy -p quest-app-link --all-targets -- -D warnings
    cargo check -p quest-app-link --target thumbv7em-none-eabihf
