# nRF52840 peripheral emulation smoke tests

**Purpose:** exercise selected nRF52840 peripheral-register interactions in CI without a physical development board.

## Pinned model and execution

CI uses Renode `v1.17.1` and its upstream `platforms/cpus/nrf52840.repl` platform file, copied without modification into this directory. The upstream file blob at that tag is `fc1b82925341cf3ffc81f0bb35b75192ea8e6361`. It declares a Cortex-M4, 1 MiB flash, 256 KiB RAM, UARTE, TIMER0–4, PPI, RADIO and ECB (among other blocks).

The bare-metal Rust image in `src/main.rs` runs on that model and checks:

- UARTE0 EasyDMA output to Renode's virtual UART terminal.
- An AES-128 ECB known-answer vector through the modeled ECB peripheral and a RAM-resident EasyDMA-style data buffer.
- TIMER0 COMPARE0 routed through PPI channel 0 to RADIO TASKS_TXEN; the test observes RADIO EVENTS_READY.
- RADIO TASKS_DISABLE and EVENTS_DISABLED.

Run locally after installing the Rust target and Renode 1.17.1:

```sh
rustup target add thumbv7em-none-eabihf
cargo build --manifest-path tools/nrf52840-renode/Cargo.toml --release --target thumbv7em-none-eabihf
mkdir -p tools/nrf52840-renode/artifacts
cp tools/nrf52840-renode/target/thumbv7em-none-eabihf/release/nrf52840-renode-smoke tools/nrf52840-renode/artifacts/nrf52840-renode-smoke.elf
renode-test tools/nrf52840-renode/nrf52840.robot
```

## Model limits

This is a partial SoC model, not a complete nRF52840 implementation. In particular, the pinned platform does not define a CCM/AES-CCM peripheral or SAADC. The ECB check covers AES-128 ECB only; the separate Cortex-M4 QEMU smoke continues to check the repository's software AES-128-CCM implementation. The model's RADIO state machine and event timing are synthetic and simplified; this test does not transmit or receive an RF packet and cannot validate PHY timing, RF deadlines, beacon scheduling on air, pairing, or protocol compatibility with a Quest headset.

The Renode test validates modeled register access, DMA memory paths, and the emulated TIMER→PPI→RADIO event chain. It does not prove behavior on physical nRF52840 silicon. Keep hardware qualification deferred.

## Upstream sources

- [Renode v1.17.1 nRF52840 platform](https://github.com/renode/renode/blob/v1.17.1/platforms/cpus/nrf52840.repl)
- [Renode v1.17.1 release](https://github.com/renode/renode/releases/tag/v1.17.1)
- [Antmicro Renode test action v5.2.1](https://github.com/antmicro/renode-test-action/tree/v5.2.1)
- [NIST SP 800-38A](https://csrc.nist.gov/pubs/sp/800/38/a/final) AES-128 known-answer vector.
