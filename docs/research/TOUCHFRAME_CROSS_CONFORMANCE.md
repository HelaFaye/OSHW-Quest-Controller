# TouchFrame-to-Rust Touch Plus cross-conformance

**Review date:** 2026-12-12  
**Upstream source:** [MrCheese5/TouchFrame at `74ae0a699965295a876d39ba84f56b760396f476`](https://github.com/MrCheese5/TouchFrame/commit/74ae0a699965295a876d39ba84f56b760396f476), MIT.  
**Local source:** `docs/research/archives/touchframe-74ae0a6/implementation/radio-fw/`. Original upstream blobs and paths are recorded in [SOURCE_INDEX.md](archives/comparable-projects/SOURCE_INDEX.md).  
**Command:** `tools/run_touchframe_reference_tests.sh`  
**Evidence class:** host software simulation and cross-implementation parser conformance; not an RF capture or hardware test.

## What CI exercises

The script builds the archived upstream portable C core and `radio-fw/test/sim.c` without changing the archived source. It runs the two-node simulator at the same three independent-clock drift pairs used by TouchFrame's upstream test runner:

- host/controller clocks at `+15 / -15 ppm`;
- host/controller clocks at `0 / 0 ppm`;
- host/controller clocks at `+100 / -100 ppm`.

The simulator advances in 1-microsecond steps and exercises the host and fake-controller state machines, pairing, real connected-link request/accept and TL paths, input/IMU notifications, register/LED/haptic handling, loss and reconnect behavior. It is a software model above the RADIO peripheral.

## Cross-implementation fixture

`tools/touchframe_controller_fixture.c` drives the archived `ctrl_core` directly in its real-format mode and asks it to produce two controller transmissions:

1. A pre-accept `CL_CONN_REQ`, encoded by TouchFrame's `cl_real` implementation and protected with its legacy/negotiation CCM nonce.
2. A post-accept slot-1 TL notification uplink, encoded by the same source with the steady-state CCM nonce and the synthetic input/IMU notification records.

The fixture generator authenticates and decrypts the resulting C-core output with TouchFrame's portable CCM implementation, then writes a small `TFX1` binary envelope to stdout. The envelope contains the radio prefix plus the plaintext payload passed to our parser; no field offsets or notification payloads are independently reserialized in Rust.

`crates/touchplus-re/examples/check_touchframe_fixture.rs` reads that output and checks:

- the actual 25-byte connection-request layout, device ID, version, hand, slot-count and steady IV;
- the decrypted controller uplink prefix, slot, TL register and notification flag;
- the notification chunk headers and unfragmented reassembly path;
- the battery, raw IMU, stick, trigger/grip, button, touch/proximity and pressure records.

This is a source-to-source conformance check: TouchFrame's C encoder produces bytes and the separate Rust implementation parses those bytes. It is stronger than separately authored synthetic Rust fixtures, but it still derives from the same pinned TouchFrame source research and deterministic fake-controller values.

## Evidence boundary

A successful run establishes that the archived TouchFrame C fake-controller path and `quest-touchplus-re` agree on these generated real-format message bytes. It does **not** establish:

- that TouchFrame or our code pairs with a physical Quest 3;
- that the beacon LENGTH accounting or first steady-state CCM counter is correct on air;
- that the nRF52840 RADIO/CCM peripheral meets timing or matches the software model;
- that a live controller emits every generated synthetic notification value;
- Touch Pro / Starlet compatibility.

The archived `ctrl_core` is explicitly a fake controller. The three-drift C simulator uses a software radio/crypto model; only a repeatable RF capture and physical target test can close the remaining hardware gates.
