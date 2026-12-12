# TouchFrame source snapshot

This directory contains an unmodified, source-attributed snapshot of selected public documentation and implementation code from [MrCheese5/TouchFrame](https://github.com/MrCheese5/TouchFrame).

- **Upstream repository:** https://github.com/MrCheese5/TouchFrame
- **Pinned upstream commit:** [`74ae0a699965295a876d39ba84f56b760396f476`](https://github.com/MrCheese5/TouchFrame/commit/74ae0a699965295a876d39ba84f56b760396f476)
- **Retrieved:** 2026-12-11
- **Upstream licence:** MIT; see the archived `LICENSE`.
- **Modification status:** the original documents and implementation files are unmodified. This document is project-authored.
- **Purpose:** preserve protocol/hardware notes plus a selected offline-review copy of the radio host, fake-controller/simulator, tests and SteamVR radio backend. This is not a complete repository mirror or standalone build; upstream-fetched dependencies are not vendored.
- **Implementation files:** 67 selected files live under `implementation/`. Their upstream commit and original Git blob SHAs are listed in [the cross-project source index](../comparable-projects/SOURCE_INDEX.md).

| Archived source path | Original Git blob SHA |
|---|---|
| `README.md` | `c1752780c578fd2ab7bd44c5e87cff0a1bf971d9` |
| `LICENSE` | `2290cc7f60523a29e66545bf1804f8404837fff9` |
| `docs/MASTER-PLAN.md` | `66fd03d4d01bcd2a4d1db2df64161e9bfc73f706` |
| `docs/PROTOCOL.md` | `179c0bd6afd1c6e30d01658005b7659d9e8af62f` |
| `docs/FEASIBILITY.md` | `4e2a1337f7d468870cddf3f95141f24a3f6864c8` |
| `docs/FRAME-TRACKER.md` | `503eeb26672e0ffec7d2a0d75dc38800bff9a1cf` |
| `docs/HARDWARE-DAY.md` | `0a12801c3af1f74abd45af545b3be9d08a01b564` |
| `docs/INSTALL.md` | `c81cfddaf868ddcb6b8dc121d09ecca3f267b7a1` |
| `docs/re/LINK.md` | `b1a85a968ac6de7c36141c87cc57502a08f8bbe6` |
| `docs/re/PERIPHERALS.md` | `96c99334235d5029bc0bfcf9bb15963294162005` |
| `docs/re/AUDIT.md` | `db883d03b79751ddce8efc5fda8888bc574ba051` |
| `docs/re/REVIEW-RE.md` | `dd3f1d2f18717d1ed368c89d4c80f765792d99de` |
| `docs/re/DEV-1.md` | `bc56dbbb4a4e401ef83fa909788a5a9aefb3f2da` |
| `docs/re/FRAME-MODEL.md` | `7ed33e0e212d9268dfeeae0bc5c80af363f9ca4b` |
| `docs/re/FRAME-TIMING.md` | `fa2b3ecf9db10617b50cd1bd22507ce65d6c684c` |
| `radio-fw/README.md` | `7fb4f79a4fb1f8db386b0958ba1d76a471aa46ce` |
| `driver/RADIO.md` | `ed049e8788f5431498abbe0925b64f4c3c35d31b` |

## Scope and compatibility cautions

TouchFrame targets Quest 3 **Touch Plus** controllers and a standalone Steam Frame. Its research is based on static reverse engineering of Touch Plus firmware from the author's own Quest OTA image. It is substantially more target-relevant to Quest 3 Touch Plus than Quest 2-only protocol research, but it is **not** Touch Pro / Starlet evidence.

TouchFrame's radio architecture has a custom nRF52840 host/dongle, while its 6DoF path uses the Steam Frame's camera tracker and the controller's pulsed IR LEDs, with IMU data supplied over the radio link. It does not put a monocular tracking camera and VIO processor inside each controller.

The archived documents have internal status wording that is not perfectly consistent: the master plan and feasibility register describe host mode as built offline and awaiting physical dongle validation, while some older wording in the hardware runbook says the TX/post-pairing command path does not exist yet. The source and hardware evidence must be checked at a pinned revision before treating that status as settled.

## Key protocol-family distinction

TouchFrame's Touch Plus connected-link notes describe a **25-byte** connection request, including a 64-bit device identifier and a 4-byte controller version/hand/board field. The current `quest-app-link` attach-request type is a **14-byte** layout derived from Patchvara's Quest 2 v1.9.2 research. These are different profiles and must never be conflated.

A source snapshot is not an over-the-air capture and does not establish that the described host implementation pairs with physical hardware.
