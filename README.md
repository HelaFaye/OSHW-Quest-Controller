# Open-Source Self-Tracking Quest Controller

An open hardware/software research project for a self-tracking controller intended to interoperate with Meta Quest 3 and investigate a Touch Pro-compatible input/tracking profile.

> **Status: research / software-foundation prototype.** This repository does not yet contain a working controller, validated radio implementation, PCB, or demonstrated Quest 3 / Touch Pro compatibility.

## Current implementation

The first software slice is a portable, `no_std` Rust crate for the **controller-internal pose UART transport** between a Linux VIO computer and a real-time MCU. It defines a 54-byte frame, validates the exact wire length and CRC, checks numeric fields, and incrementally decodes a byte stream. It is not the Meta controller radio protocol.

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
```

See [the implementation plan](docs/plan/IMPLEMENTATION_PLAN.md), [feasibility register](docs/research/FEASIBILITY.md), [UART protocol](docs/protocol/POSE_UART_V1.md), and [progress / handoff](docs/PROGRESS_AND_HANDOFF.md).

## License

The original project code and documentation are licensed under the MIT License. Third-party names and marks remain the property of their respective owners. This project is not affiliated with or endorsed by Meta.
