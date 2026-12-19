# AGENTS.md

These are the shared working rules for this repository. Read and follow any more-specific nested `AGENTS.md` files; they add or specialize rules for their subtree. Also follow the repository's contribution, security, build, and test documentation.

## 1. Understand the repository before changing it

- Read this file, the README, the current plan/progress handoff, relevant design notes, and the affected source before editing.
- Inspect the current branch, worktree, recent commits, open pull requests, and CI before deciding what to change.
- Preserve existing work. Do not reclone or replace an existing working copy when one is available.
- Keep the root `AGENTS.md` from the base branch. Add focused nested guidance only when a subtree needs different rules.

## 2. Engineering evidence and source integrity

- Distinguish manufacturer specifications, upstream software support, measured bench results, simulation results, and design assumptions.
- Never promote an unverified handoff claim into a hardware requirement, pinout, protocol constant, BOM commitment, or compatibility claim.
- Maintain a dated evidence/decision ledger. Record the source URL, document revision/date, retrieval date, exact claim supported, and confidence/status.
- Archive source material where redistribution is permitted. For proprietary datasheets or other copyrighted sources without an explicit redistribution licence, retain a source manifest and exact revision/URL rather than copying the document into the repository.
- Preserve raw observations, captures, logs, calibration data, and test artefacts separately from derived findings. Do not edit raw evidence to make it fit a hypothesis.
- Keep protocol fields explicitly marked as observed, cross-checked, inferred, or unknown. Never fill unknown bytes with guessed values.
- Verify upstream code and documentation before depending on undocumented APIs or claiming device support.

## 3. Implementation discipline

- Prefer small, independently testable implementation slices with clear interfaces.
- Keep transport encoding/decoding independent of hardware drivers and the eventual Meta controller protocol implementation.
- Use explicit byte order and checked parsing. Avoid unaligned packed-struct dereferences, unchecked buffer indexing, implicit time-base conversions, and silent stale-data extrapolation.
- Design failure behavior first: invalid frames, bad checksums, sequence discontinuities, stale poses, missing sensors, brownouts, radio loss, and failed pairing must fail closed and be observable.
- Do not send undocumented destructive controller commands or erase pairing state during routine development.
- Keep experimental Quest/Horizon OS integration separate from normal firmware, and do not make security-bypass or exploit behavior a project dependency.
- Hardware schematics, PCB footprints, power rails, impedance constraints, thermal limits, and mechanical dimensions must be checked against the exact selected module/part revision.

## 4. Build, tests, and validation

- Preserve and extend the repository's existing CI; do not replace it with an unrelated workflow.
- Run formatting, static checks, unit tests, and relevant integration tests for each implementation slice.
- Add regression tests for every fixed parser, timing, power-state, or protocol defect.
- Use host tests for deterministic logic and QEMU for supported cross-architecture software checks when appropriate.
- A host test, emulator, or QEMU run is not hardware qualification. State exactly what was tested and what still requires physical bench validation.
- Never claim CI passed unless the actual workflow result is available and successful. Inspect failing logs rather than guessing.

## 5. Documentation and handoff

- Update the implementation plan, progress/handoff notes, and relevant design docs with each meaningful change.
- Record commit IDs, branches, commands, test results, blockers, and the next reproducible step.
- Label maturity honestly (research, prototype, alpha, beta, release candidate); do not imply a working controller or Quest 3 compatibility until demonstrated on the named hardware and Horizon OS version.
- Keep the README concise and link to detailed architecture, validation, and research records.

## Tool economy and cost control

- Before choosing a tool, assess whether it consumes a finite quota, metered credits, paid compute, or other billable resources. Prefer methods that avoid recurring or finite usage costs when they can achieve the same result reliably.
- Prefer, in order where appropriate: inspect the existing worktree and cached artifacts; use local commands and tests; use already-available GitHub/API or connected-app tools; use free/public documentation and CI allowances; use metered browser automation or paid external services only when interaction or capability is genuinely unavailable through lower-cost methods.
- Use TinyFish/browser automation only for tasks that genuinely require a live interactive browser. Do not use it for routine repository reads, diffs, file edits, GitHub metadata, or other operations supported by direct GitHub/API tools.
- Batch related read operations, avoid redundant polling/searching, reuse verified results, and keep test matrices and CI jobs proportionate to the question being answered. Prefer focused deterministic checks before expensive or broad runs.
- Do not incur charges, purchase credits, enable paid services, start paid compute, or change billing/runner plans without the repository owner's explicit approval. If a required operation has a material or uncertain cost, stop and explain the cost/benefit before proceeding.
- Never trade away correctness, security, provenance, or required validation merely to save cost. Record when a lower-cost check is only partial, synthetic, or otherwise weaker than the required qualification.
