# Cortex-M4 emulator smoke tests

**Purpose:** execute the repository's portable `no_std` logic on an emulated Arm M-profile CPU in CI, without requiring physical controller hardware.

## Model and scope

The CI image is a small bare-metal Rust test program built for `thumbv7em-none-eabi` and run by QEMU's `mps2-an386` machine. QEMU documents that machine as a Cortex-M4 platform. The memory layout in `memory.x` follows the emulated AN386 code SRAM at `0x00000000` and ZBT SRAM at `0x20000000`.

The emulator executes selected public APIs from all three portable crates:

- `quest-pose-wire`: encode and decode the committed 54-byte golden frame, CRC path, incremental stream decoder, position extrapolation and sequence wrap.
- `quest-app-link`: channel-map validation, 32-bit timer wrap, software AES-128-CCM encryption/decryption and MIC tamper rejection.
- `quest-touchplus-re`: 25-byte connection-request parsing, connected-uplink and notification-chunk parsing, and thumbstick record decoding.

The program reports each test group through ARM semihosting and exits QEMU with a success/failure status. Its test-only runtime enables the Cortex-M single-core critical-section implementation required by semihosted formatted output. Run it locally with Rust target `thumbv7em-none-eabi` and `qemu-system-arm` installed:

```sh
rustup target add thumbv7em-none-eabi
tools/run_mps2_emulator_smoke.sh
```

## Explicit limits

This is a **generic Cortex-M4 CPU emulator**, not an nRF52840 SoC emulator and not a controller firmware image. This QEMU job does not model Nordic RADIO, TIMER, PPI, CCM/AES peripherals, GPIO, SAADC, flash layout, sensor buses, USB, Bluetooth or the Meta controller RF link. The APP-link CCM check executes the crate's software cryptography implementation; it does not exercise Nordic hardware acceleration. A separate [Renode nRF52840 partial-SoC smoke test](NRF52840_RENODE_SMOKE.md) now exercises selected modeled peripherals; it is still not a complete controller firmware or physical silicon test.

Consequently this job validates that selected portable code links and executes on a Cortex-M4-class target and that the test image boots and exits correctly. It does not validate nRF52840 peripheral behavior, RF deadlines, beacon timing, UART electrical behavior, headset pairing, sensor timing or hardware compatibility. Keep those items deferred until the matching firmware and peripheral model exist.

The existing CI cross-target checks for `thumbv7em-none-eabihf` remain in place. Those checks complement, but do not replace, this executable soft-float M-profile smoke test. For the separate nRF52840 register/peripheral coverage, see [NRF52840_RENODE_SMOKE.md](NRF52840_RENODE_SMOKE.md).

## References

- [QEMU Arm MPS2/MPS3 machine documentation](https://github.com/qemu/qemu/blob/master/docs/system/arm/mps2.rst)
- [Rust `thumbv7em-none-eabi` target support](https://doc.rust-lang.org/rustc/platform-support/thumbv7em-none-eabi.html)
- [cortex-m-rt memory layout and linker requirements](https://docs.rs/cortex-m-rt/latest/cortex_m_rt/)
