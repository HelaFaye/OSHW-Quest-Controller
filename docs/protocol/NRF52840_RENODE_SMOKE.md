# nRF52840 peripheral emulation smoke tests

**Purpose:** exercise selected nRF52840 peripheral-register interactions in CI without a physical development board.

## Pinned model and execution

CI uses Renode `v1.17.1` (tag commit `e91f8232b77f0b73d8f0804da6d2b231be4af046`) and its upstream `platforms/cpus/nrf52840.repl` platform file, copied without modification into this directory. The upstream file blob at that tag is `fc1b82925341cf3ffc81f0bb35b75192ea8e6361`. The release pins the `renode-infrastructure` submodule at `137582ff0564c25f0bf3ea24870018c87a66f88c`; the relevant modeled implementations are ECB blob `8017b05501db2805a1de0a314ddc402b6985ad64`, TIMER blob `1fc00e9cd252176a6851d6692dc387b6d9e7f686`, PPI blob `0ac366307db4272ae70c06ae40bd7a2b952b5e9b`, RADIO blob `9f225a7a166da773e319fd6c5ad17d3430bc59d6`, and UARTE blob `85af090580234b3465426c6500368858a57ffa7c`. The platform declares a Cortex-M4, 1 MiB flash, 256 KiB RAM, UARTE, TIMER0–4, PPI, RADIO and ECB (among other blocks).

The bare-metal Rust image in `src/main.rs` runs on that model and checks:

- UARTE0 EasyDMA output to Renode's virtual UART terminal.
- An AES-128 ECB known-answer vector through the modeled ECB peripheral and a RAM-resident EasyDMA-style data buffer.
- TIMER0 COMPARE0 fanned out through PPI channels 0 and 1 to RADIO TASKS_TXEN and GPIOTE TASKS_OUT0 respectively; the GPIOTE task toggles GPIO P0.13 and the firmware checks the GPIO output register.
- RADIO READY_START shortcut starts a deterministic four-byte RAM-backed packet in the Renode model; the firmware waits for EVENTS_ADDRESS, EVENTS_PAYLOAD, EVENTS_END, and the END_DISABLE shortcut's EVENTS_DISABLED transition.
- A separate direct TASKS_TXEN → TASKS_DISABLE sequence checks the explicit disable task from TX-idle state.

Run locally after installing the Rust target and Renode 1.17.1:

```sh
rustup target add thumbv7em-none-eabihf
cd tools/nrf52840-renode
cargo build --release --target thumbv7em-none-eabihf
mkdir -p artifacts
cp target/thumbv7em-none-eabihf/release/nrf52840-renode-smoke artifacts/nrf52840-renode-smoke.elf
renode-test nrf52840.robot
```

## Model limits

This is a partial SoC model, not a complete nRF52840 implementation. In particular, the pinned platform does not define a CCM/AES-CCM peripheral or SAADC. The ECB check covers AES-128 ECB only; the separate Cortex-M4 QEMU smoke continues to check the repository's software AES-128-CCM implementation. The model's RADIO state machine and event timing are synthetic and simplified; this test does not transmit or receive an RF packet and cannot validate PHY timing, RF deadlines, beacon scheduling on air, pairing, or protocol compatibility with a Quest headset.

The Renode test validates modeled register access, UARTE DMA reads, the ECB AES-128 test vector, PPI fan-out, a GPIOTE-to-GPIO output task, and the model's synthetic RADIO packet event lifecycle. Robot Framework waits for the boot marker and PASS markers for ECB, TIMER/PPI/RADIO READY, GPIOTE/GPIO toggle, RADIO packet events plus END_DISABLE, direct RADIO TASKS_DISABLE, and overall completion. This is still a model-only event sequence: Renode's source comments state that radio ramp-up is instantaneous, packet events are scheduled synthetically, and the model assumes a simplified 1 Mbit/s duration. It does not validate a real packet waveform or RF timing.

This is model-level CI evidence only; it does not prove behavior on physical nRF52840 silicon. In particular, the modeled packet buffer/event path is not an on-air transmission: no radio peer is attached, and the test does not verify an emitted frame or waveform. Keep hardware qualification deferred.

The expanded Renode test passed on both triggers at commit `824d901167e865934fb32bdc825cce0f7047a803`: [push CI #127](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/49065192715) and [PR CI #128](https://github.com/HelaFaye/OSHW-Quest-Controller/actions/runs/49065196531).

## Upstream sources

- [Renode v1.17.1 nRF52840 platform](https://github.com/renode/renode/blob/v1.17.1/platforms/cpus/nrf52840.repl)
- [Renode v1.17.1 release](https://github.com/renode/renode/releases/tag/v1.17.1)
- [Antmicro Renode test action pinned commit `dbc7b9d4a8aeb4a714be9b5421849bdf8702789d`](https://github.com/antmicro/renode-test-action/tree/dbc7b9d4a8aeb4a714be9b5421849bdf8702789d)
- [NIST SP 800-38A](https://csrc.nist.gov/pubs/sp/800/38/a/final) AES-128 known-answer vector.
