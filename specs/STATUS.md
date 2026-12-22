# Project status and handoff

Last updated: 2026-12-22. **Read this first when resuming**, then `specs/README.md`.

This file summarises the design discussion so far and where work stopped. The decisions
themselves live in the specs, ADRs and `questions.md`; this file points to them.

## How we got here (discussion summary)

1. **Goal.** A Rust slicer with OrcaSlicer-like features. Headline features:
   - physics-based (rheological) modelling of molten plastic, to control extrusion through
     curves and corners;
   - brick layers.

   Also: measure the per-hotend/filament flow drop-off under back pressure and
   over-extrude to compensate. Public open-source, AGPL-3.0 (ADR-0001).
2. **Requirements rounds.** Recorded with dates in `questions.md`:
   - Flow problems: all four.
   - Phased realisation; CLI and library first.
   - Hardware: direct drive, high-flow hotend.
   - Materials: ABS/ASA first.
   - Flow model: 1D lumped model, with CFD offline for validation only.
   - Brick layers:
     - configurable, inner walls only by default;
     - only the first raised layer is 1.5h;
     - split loops at Z changes (ADR-0002);
     - slope handling settled by test prints.
3. **Firmware.** The user runs **Kalico** (a Klipper fork):
   - Split rule: "firmware owns time; slicer owns space and the model"
     (`features/MOTION-firmware-split.md`, Approved).
   - Firmware: Kalico bleeding-edge-v2 is the reference; a project-owned Kalico fork,
     fork-first, for a physics-based PA model (ADR-0003, `features/FW-firmware-extensions.md`).
   - Planner changes only if simulation shows they are needed.
4. **Strategy** (ADR-0004):
   - First product: a Rust **G-code compensator** for OrcaSlicer ≥ 2.5.0 output, shipped as a
     CLI and an Orca 2.5 plugin.
   - Our own slicing pipeline is conditional on an evidence gate.
   - **Brick layers** are a rheoslice stage (`rheo-brick`) on the toolpath IR rebuilt from
     Orca G-code, with travel re-planned by `rheo-travel` (ADR-0006, which superseded
     ADR-0005's Orca-fork plan).
5. **Nozzle geometry is unknown** (solid tungsten carbide, 0.5 mm). Effective parameters are
   identified from test prints (`features/CAL-nozzle-identification.md`).
6. **Reference hardware:** `hardware.md`.

## Done

| Commit | What |
|---|---|
| `a526d2b`, `d044775`, `5f44a23` | Specs, strategy, task list |
| `00bfb52` | **M0** (except T0.2 on macOS, see below): workspace, `rheo-core` (units, geometry, curvature), `rheo-profile` (schema v1, inheritance, validation), `rheoslice printer import --moonraker`, shipped profiles, CI, licence policy |
| `65180b3` | **S-A0:** Orca 2.5.4 G-code notes (`research/orca-gcode-notes.md`), reproducible corpus (`conformance/corpus/orca/`) |
| `54d229e` | **S-A1:** polygon library benchmark (`spikes/poly-backend/`), ADR-0007 *Proposed* (`clipper2-rust`) |
| `b4165ab` | CI fixes: Rust pinned to 1.100.1 (`rust-toolchain.toml`), Windows clippy fix |

CI: format check, licence check, and Linux and Windows build + tests pass. macOS jobs are
sometimes never picked up by GitHub (runner capacity), which marks the run as failed.
**Ignored for now:** the user tests mainly on Linux.

## Waiting on the user (blocking M1)

1. **Approve the specs M1 depends on.** `01-requirements.md` (GCODE, MOTION, VAL),
   `02-architecture.md` and `03-tasks.md` are still Draft. Per `CLAUDE.md`, no feature code
   is written before approval.
2. **Q-GCODE-3** (`questions.md`): the compensator owns pressure advance and strips Orca's
   `SET_PRESSURE_ADVANCE`. Recommended: yes.
3. **Q-GCODE-4:** keep Orca's per-feature `SET_VELOCITY_LIMIT ACCEL/SCV` and model it
   exactly (drop `ACCEL_TO_DECEL`), or rheoslice owns those limits. Recommended: keep.
4. **ADR-0007** acceptance. Not urgent; needed by M4.
5. **Q-PROF-1** (profile import) stays parked.

## Next steps

- **M1 "simulate anything"** (`03-tasks.md`): match Kalico's move timing and stepper
  positions on any G-code.
  1. T1.1 G-code parser.
  2. T1.2 machine state, arcs.
  3. T1.3–T1.6 Kalico lookahead, `limited_corexy`, extruder/PA, input shaping.
  4. T1.8–T1.9 conformance harness against Kalico batch mode (Linux) and corpus.
- **In parallel:** T2.1 research note on ABS/ASA rheology (priors for the flow model).
- **Hardware (user, H1–H4):**
  - Trinity config with the 80 W heater, then re-run `MPC_CALIBRATE`.
  - `limited_corexy` with per-axis accelerations.
  - Re-run input shaper calibration.
  - Calibrate the Sherpa Mini `rotation_distance` at ≤ 1 mm³/s.

  After these: re-import the config (`rheoslice printer import`) and remove the TODOs in
  `profiles/printer/voron-trident-trinity.toml` and `hardware.md`.

## Setting up on another machine

- **Rust:** install `rustup`. `rust-toolchain.toml` selects 1.100.1 with rustfmt and clippy
  (run `rustup toolchain install` in the repo). Optional: `cargo install cargo-deny`.
- **Checks:**
  ```
  cargo fmt --all --check
  cargo clippy --workspace --all-targets
  cargo test --workspace
  cargo deny check
  ```
- **Printer config snapshot:**
  - The snapshot is not in git; `local/` is gitignored and holds the private config
    snapshot.
  - Re-create with
    `rheoslice printer import --moonraker http://<printer-ip>:7125 -o local/printer.toml`.
  - Keep IP addresses, hostnames, MCU serial IDs and preset names out of committed files.
    The repo is public.
- **Orca corpus:** `conformance/corpus/orca/build.sh [path-to-orca-binary]` needs OrcaSlicer
  2.5.4. On Linux, pass the AppImage path. The committed `.gcode.gz` files are enough for
  tests.
- **Polygon benchmark:** `cd spikes/poly-backend && cargo run --release -- ../../conformance/corpus/orca/gcode`
  (needs a C++ compiler for the FFI candidate), or `-- stress`.
- **Kalico sources for M1:** pinned commits main `d13618c` and bleeding-edge-v2 `fb4e09b`
  (`research/kalico-notes.md`). Not vendored; T1.8 will fetch them.
