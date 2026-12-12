# Touch Pro input and haptics feature matrix

**Requirement source:** Meta's official Touch Pro controller developer documentation (updated 2026-08-26; see [source register S-07](SOURCES.md)).  
**Project status:** requirements decomposition only; no sensor implementation or Quest report mapping is yet validated.

| Capability | Documented Touch Pro behavior | Supplied handoff coverage | Candidate implementation direction | Status |
|---|---|---|---|---|
| Left/right thumbstick X/Y | Conventional thumbstick axes | Hall-effect stick proposed | Calibrated two-axis Hall stick; per-hand coordinate calibration | Proposed, untested |
| Index trigger squeeze | Analog trigger value | Linear Hall sensor proposed | Hall sensor on trigger lever; mechanical end-stop and repeatability test | Proposed, untested |
| Grip squeeze | Analog grip value | Hall sensor proposed but exact mechanics are underspecified | Force/position sensor with calibrated transfer function | Incomplete specification |
| Face buttons / stick click / menu | Discrete inputs | Tactile switches proposed | Debounced GPIO inputs | Proposed, untested |
| Thumb-rest force | Normalized 0.0–1.0 force axis | No dedicated force sensor | Force-sensitive resistor, strain element, or load-cell topology; choose after mechanical evaluation | Missing |
| Stylus force | Optional stylus-tip normalized 0.0–1.0 force axis | No stylus mechanism or sensor | Removable stylus tip with force sensor and calibration | Missing / optional |
| Index trigger curl | Capacitive axis; 0.0 pointed to 1.0 flat on trigger | Hall trigger sensor does not measure this | Capacitive electrode(s) on trigger surface plus analog front end and calibration | Missing |
| Index trigger slide | Capacitive axis; 0.0 flat to 1.0 drawn back | Hall trigger sensor does not measure this | Multi-electrode capacitive sensing with independent axis estimation | Missing |
| Trigger-localized haptics | Independent VCM on trigger | One LRA/DRV2605L channel proposed | VCM actuator and compatible driver channel in trigger assembly | Missing |
| Grip-localized haptics | Independent VCM on grip | One LRA/DRV2605L channel proposed | Separate VCM actuator and independent driver channel in grip | Missing |
| 6DoF tracking | Touch Pro tracking is consumed by the runtime; low-level transport is unpublished | OV9281 + IMU + Basalt concept proposed | Treat camera/IMU VIO as an independent subsystem; validate pose transport and coordinate alignment separately | Research / untested |

## Interpretation rules

- An axis existing in Meta's public input API does not reveal the exact physical sensor, ADC scaling, radio field encoding, or calibration command.
- Hall trigger position is not a substitute for the two documented capacitive trigger axes.
- One general-purpose grip LRA is not equivalent to two independently addressable trigger/grip VCM haptics.
- Do not set a feature to supported until the sensor produces a calibrated value, the controller firmware transports it, the headset exposes it, and a runtime test verifies its semantics.
- Keep the optional stylus feature explicitly optional in the BOM and user-facing compatibility claim.
