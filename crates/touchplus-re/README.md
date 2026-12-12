# Quest 3 Touch Plus static-RE parser

This crate contains allocation-free parsers for selected fields documented in TouchFrame's pinned Quest 3 Touch Plus static reverse-engineering notes.

**Evidence basis:** TouchFrame commit 74ae0a699965295a876d39ba84f56b760396f476, archived in this repository under docs/research/archives/touchframe-74ae0a6/. This is not an official Meta specification and the parser has not been validated against live radio captures.

Implemented:
- exact 25-byte connection request parsing on prefix 0x01;
- 64-bit device ID, controller version, hand/board bytes, requested slots, steady-state IV and preserved unknown tail;
- connected controller uplink envelope parsing for prefixes 0x02–0x05 and endpoint-slot validation;
- notification chunk iteration plus bounded, allocation-free reassembly across successive notifications (per controller slot);
- known input records for battery, raw IMU, thumbstick, trigger/grip, buttons, state, touch/proximity, index trigger pressure and index curl;
- unknown notification IDs and unknown raw bytes remain opaque.

Tests: 17 host unit tests for request layout, validation, uplink slots, notification chunk parsing/errors, documented input records and signed 12-bit index-curl fields.

Not implemented:
- RF framing, hopping, beacon scheduling, SPL/X25519 pairing or CCM;
- host beacon construction and downlink TL commands;
- physical RF capture, radio driver or live-link validation;
- Touch Pro / Starlet protocol support.

The 14-byte quest-app-link AttachRequest is a separate Quest 2 v1.9.2 profile and is not reused here.

Run:
    cargo test -p quest-touchplus-re
    cargo check -p quest-touchplus-re --target thumbv7em-none-eabihf
