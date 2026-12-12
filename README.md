# Open-Source Self-Tracking Quest Controller

An open hardware/software research project for a self-tracking controller intended to interoperate with Meta Quest 3 and investigate a Touch Pro-compatible input/tracking profile.

> **Status: research / software-foundation prototype.** This repository does not yet contain a working controller, validated radio implementation, PCB, or demonstrated Quest 3 / Touch Pro compatibility.

## Current implementation

The software foundation has two portable, `no_std` Rust crates:

- `quest-pose-wire`: the **controller-internal pose UART transport** between a Linux VIO computer and a real-time MCU. It defines a 54-byte frame, validates length/CRC/numeric fields, and incrementally decodes a byte stream.
- `quest-app-link`: a host-simulated **Quest 2 APP/Pulsar client profile** implementing beacon parsing, channel hopping/masks, seek scheduling, host-clock discipline, attachment state, response deadlines, AES-128-CCM framing and outer answer classification. It is specifically based on Quest 2 firmware v1.9.2.
- `quest-pose-wire`: both decoder and encoder, plus modular sequence-loss diagnostics. An independent Python reference encoder and committed 54-byte golden vector cross-check the binary layout.

The APP simulator follows Patchvara's public research profile, whose APP-link tests were performed against a left Quest 2 controller on firmware v1.9.2. It is not a Quest 3 Touch Plus or Touch Pro / Starlet profile. The repository archives TouchFrame's MIT-licensed Quest 3 Touch Plus static-RE documents as a separate reference; those findings have not been independently hardware-validated here.

The 54-byte length corrects an arithmetic error in the supplied handoff: the stated fields (2-byte magic, 1-byte sequence, 1-byte status, 8-byte timestamp, 3 position floats, 4 quaternion floats, 3 velocity floats, and 2-byte CRC) total 54 bytes—not 46.

## Engineering principles

- Treat public protocol research, manufacturer specifications, observed captures, bench measurements, and assumptions as separate evidence classes.
- Do not claim Touch Pro support from Touch / Touch Plus protocol work. Verify each controller family and Horizon OS version independently.
- Keep radio compatibility, VIO, internal transport, sensor drivers, power, and mechanical design as separable subsystems.
- No PCB release until exact module variants, connector pinout, sensor rail voltages, and power budgets are verified.
- Host tests and CI do not constitute hardware qualification.

## Development

Requirements: stable Rust, Cargo, and (for the embedded target check) the `thumbv7em-none-eabihf` target.

```sh
rustup target add thumbv7em-none-eabihf
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo check -p quest-pose-wire --target thumbv7em-none-eabihf
cargo check -p quest-app-link --target thumbv7em-none-eabihf
python3 tools/pose_wire_reference.py --check crates/pose-wire/test-vectors/pose-v1-golden.hex
```

See [the implementation plan](docs/plan/IMPLEMENTATION_PLAN.md), [feasibility register](docs/research/FEASIBILITY.md), [UART protocol](docs/protocol/POSE_UART_V1.md), [APP client simulator design](docs/protocol/APP_CLIENT_SIMULATOR.md), [Quest 3 Touch Plus comparison](docs/research/QUEST3_TOUCHPLUS_COMPARISON.md), and [progress / handoff](docs/PROGRESS_AND_HANDOFF.md).

## License

The original project code and documentation are licensed under the MIT License. Third-party names and marks remain the property of their respective owners. This project is not affiliated with or endorsed by Meta.
