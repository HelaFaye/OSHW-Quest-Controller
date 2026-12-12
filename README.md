# Open-Source Self-Tracking Quest Controller

An open hardware/software research project for a self-tracking controller intended to interoperate with Meta Quest 3 and investigate a Touch Pro-compatible input/tracking profile.

> **Status: research / software-foundation prototype.** This repository does not yet contain a working controller, validated radio implementation, PCB, or demonstrated Quest 3 / Touch Pro compatibility.

## Current implementation

The software foundation has three portable, `no_std` Rust crates:

- `quest-pose-wire`: the **controller-internal pose UART transport** between a Linux VIO computer and a real-time MCU. It provides a 54-byte v1 encoder/decoder, CRC validation, stream resynchronization, sequence-loss diagnostics and an independent golden vector. `tools/pose_uart_send.py` validates and sends pre-encoded frames with configurable Linux baud/flow control.
- `quest-app-link`: a host-simulated **Quest 2 APP/Pulsar client profile** implementing beacon parsing, channel hopping/masks, seek scheduling, host-clock discipline, attachment state, response deadlines, AES-128-CCM framing and outer answer classification. It is specifically based on Quest 2 firmware v1.9.2.
- `quest-touchplus-re`: a separate **Quest 3 Touch Plus static-RE parser** for the documented 25-byte connection request, controller uplink envelope, notification chunks, bounded cross-notification fragment reassembly and known input records. It preserves unknown fields and does not implement pairing or RF.

The APP simulator follows Patchvara's public research profile, whose APP-link tests were performed against a left Quest 2 controller on firmware v1.9.2. It is not a Quest 3 Touch Plus or Touch Pro / Starlet profile. The Touch Plus parser follows a pinned TouchFrame static-RE source snapshot; its synthetic fixtures and host tests are not live RF validation. Touch Pro / Starlet remains a separate, unimplemented target profile.

The 54-byte length corrects an arithmetic error in the supplied handoff: the stated fields (2-byte magic, 1-byte sequence, 1-byte status, 8-byte timestamp, 3 position floats, 4 quaternion floats, 3 velocity floats, and 2-byte CRC) total 54 bytes—not 46.

## Engineering principles

- Treat public protocol research, manufacturer specifications, observed captures, bench measurements, and assumptions as separate evidence classes.
- Do not claim Touch Pro support from Touch / Touch Plus protocol work. Verify each controller family and Horizon OS version independently.
- Keep radio compatibility, VIO, internal transport, sensor drivers, power, and mechanical design as separable subsystems.
- No PCB release until exact module variants, connector pinout, sensor rail voltages, and power budgets are verified.
- Host tests and CI do not constitute hardware qualification.

## Development

Requirements: stable Rust and Cargo; `thumbv7em-none-eabihf` for embedded compile checks; `thumbv7em-none-eabi` and `qemu-system-arm` for the Cortex-M4 emulator smoke test. The Renode peripheral test uses Renode `v1.17.1` and `renode-test`; see [the nRF52840 Renode smoke-test guide](docs/protocol/NRF52840_RENODE_SMOKE.md).

```sh
rustup target add thumbv7em-none-eabihf thumbv7em-none-eabi
tools/run_mps2_emulator_smoke.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo check -p quest-pose-wire --target thumbv7em-none-eabihf
cargo check -p quest-app-link --target thumbv7em-none-eabihf
cargo check -p quest-touchplus-re --target thumbv7em-none-eabihf
python3 tools/pose_wire_reference.py --check crates/pose-wire/test-vectors/pose-v1-golden.hex
python3 -m unittest discover -s tools -p 'test_pose_uart_send.py'
tools/run_touchframe_reference_tests.sh
```

See [the implementation plan](docs/plan/IMPLEMENTATION_PLAN.md), [feasibility register](docs/research/FEASIBILITY.md), [UART protocol](docs/protocol/POSE_UART_V1.md), [APP client simulator design](docs/protocol/APP_CLIENT_SIMULATOR.md), [Quest 3 Touch Plus comparison](docs/research/QUEST3_TOUCHPLUS_COMPARISON.md), [Touch Plus static-RE parser](docs/protocol/QUEST3_TOUCHPLUS_STATIC_RE.md), [Touch Plus connected-link audit](docs/research/QUEST3_TOUCHPLUS_LINK_AUDIT.md), [related-project source audit](docs/research/RELATED_PROJECTS_AUDIT.md), [curated source archive index](docs/research/archives/comparable-projects/SOURCE_INDEX.md), and [progress / handoff](docs/PROGRESS_AND_HANDOFF.md).

The TouchFrame source simulator and cross-implementation parser check are described in [the cross-conformance note](docs/research/TOUCHFRAME_CROSS_CONFORMANCE.md). The script runs the pinned C simulator at three clock-drift pairs and compares C-generated real-format controller packets with the Rust Touch Plus parser. These are host software tests, not RF or hardware qualification.

**Emulator CI uses two layers:** the [QEMU Cortex-M4 smoke test](docs/protocol/MCU_EMULATOR_SMOKE.md) executes portable functions from all three Rust crates, including software CCM; the [Renode nRF52840 smoke test](docs/protocol/NRF52840_RENODE_SMOKE.md) executes a bare-metal test image against the pinned partial nRF52840 model, checking UARTE0 EasyDMA, the ECB AES-128 KAT, TIMER0→PPI→RADIO READY and RADIO DISABLED. Renode does not model CCM/AES-CCM or SAADC, and its RADIO is a simplified event model. Neither emulator is hardware qualification.

## License

The original project code and documentation are licensed under the MIT License. Third-party names and marks remain the property of their respective owners. This project is not affiliated with or endorsed by Meta.
