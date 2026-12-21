# Open questions

Answered questions keep their answer and date, and the specs they affect are updated.

## Project / scope

- **Q-SCOPE-1** Primary interface for v1 (CLI+library, desktop GUI, web/wasm)?
  **Answer (2026-12-21):** a Rust core library plus a CLI first; GUI later on the same core.
- **Q-SCOPE-2** License, and our relationship to OrcaSlicer's AGPL-3.0 source
  (clean-room vs. porting allowed)?
  **Answer (2026-12-21):** AGPL-3.0; porting from OrcaSlicer/PrusaSlicer/Slic3r is allowed. See ADR-0001.
- **Q-SCOPE-3** Which Orca-class features must the first usable release have, beyond core
  slicing?
  **Answer (2026-12-21):** Arachne variable-width walls and calibration prints. Supports and
  multi-material are deferred to later phases.
- **Q-SCOPE-4** Personal tool or public open-source project?
  **Answer (2026-12-21):** public open-source. Implications: docs, CI, cross-platform builds
  (Linux/macOS/Windows), contributor guide, a stable profile format, hardware-agnostic defaults.

- **Q-STRAT-1** Own Rust slicer vs C++ vs OrcaSlicer fork/plugin/feature request?
  **Answer (2026-12-21):** Rust core + CLI; first product is a G-code compensator for OrcaSlicer output
  (CLI + Orca 2.5 plugin); own slicing pipeline is conditional on a gate. ADR-0004.
- **Q-STRAT-2** Brick layers: contribute to Orca upstream, patch in an Orca fork, or implement in
  our own pipeline? Decide after evaluating Orca PR #8181 / Stagger Perimeters.
  **Answer (2026-12-21, revised):** implement inside the slicer, not as post-processing; start in an
  OrcaSlicer fork (ADR-0005).
  **Revised again (2026-12-22):** brick layers live in rheoslice as a slicer stage on the toolpath
  model reconstructed from Orca G-code (not a text-level script). Fallback: Orca emits loop/island
  tags. Upstreaming to Orca is optional and later. ADR-0006.
- **Q-STRAT-3** Minimum supported OrcaSlicer version for the compensator/plugin (proposal: 2.5.0,
  for the plugin API)?
  **Answer (2026-12-21):** OrcaSlicer 2.5.0 minimum, for both the CLI and the plugin.

## Flow model

- **Q-FLOW-1** Which curve/corner problems matter most: dynamic pressure lag,
  geometric bead asymmetry, thermal/melt-capacity limits, seam ooze?
  **Answer (2026-12-21):** all four. Also add **back-pressure extrusion loss**: measure per
  hotend+filament how much less than commanded is extruded at higher flow, and overextrude
  to compensate. Specified as FLOW-L-* in FLOW-flow-model.md.
- **Q-FLOW-2** How is compensation realised: E-modulated G-code with firmware PA off,
  driving firmware PA per segment, speed shaping, or a combination?
  **Answer (2026-12-21):** combination, phased: (1) per-segment PA + model-driven speed limits,
  (2) full E-modulated pre-compensation once planner simulation is validated.
  **Revision proposed (2026-12-21, rev. 2 for Kalico):** firmware PA (Kalico nonlinear) stays on;
  the slicer fits its parameters from the physics model. New phases in MOTION-firmware-split.md §4.
  Awaiting approval (Q-MOTION-1).
- **Q-FLOW-3** Model fidelity: a reduced-order 1D model, plus offline CFD to calibrate it?
  **Answer (2026-12-21):** a fast lumped/1D model runs in the slicer; CFD (e.g. OpenFOAM) is used offline
  only, to check and shape the model. CFD is never run at slice time.
- **Q-FLOW-4** Which materials must be modelled first (PLA, PETG, ABS/ASA, TPU, filled)?
  **Answer (2026-12-21):** ABS/ASA first. Implication: chamber temperature is a model input.
- **Q-FLOW-5** Direct drive only, or Bowden too? (Bowden compliance dominates the dynamics.)
  **Answer (2026-12-21):** design for direct drive + high-flow hotends first; Bowden deferred.
- **Q-FLOW-6** How will the extrusion loss η(Q) be measured: scale (0.01 g), filament
  mark-and-measure, or an extruder force/filament-motion sensor?
  **Answer (2026-12-21):** primary method is the 0.01 g scale. The user will add a filament-motion encoder
  (measures slip directly, in-situ). No extruder load cell: on custom printers they tend to
  add wobble that would corrupt the measurement.

## Motion / G-code

- **Q-GCODE-1** Target firmware(s)? This determines which motion planner we simulate.
  **Answer (2026-12-21):** Klipper only (for now).
  **Updated (2026-12-21):** the user runs **Kalico** (Klipper fork). Kalico is the reference target;
  Marlin/RRF hoped for later. See MOTION-firmware-split.md rev. 2 and research/kalico-notes.md.
- **Q-GCODE-2** Arc output (G2/G3) or polylines only?
  **Answer (2026-12-21):** straight segments only (G1). No arc fitting.
- **Q-GCODE-3** (from S-A0, 2026-12-22) Orca writes `SET_PRESSURE_ADVANCE ADVANCE=…` in the start
  block, and many more with adaptive PA. Proposal: the compensator owns PA and strips or rewrites
  every Orca PA command (new GCODE-006), and warns if adaptive PA was on. Agree?
  **Open.**
- **Q-GCODE-4** (from S-A0, 2026-12-22) Orca writes `SET_VELOCITY_LIMIT ACCEL=… SQUARE_CORNER_VELOCITY=…`
  before every feature and travel (your presets: outer wall SCV 7, travel 12). Proposal: keep them
  (they are your speed/accel tuning), model them exactly in the motion simulator, and drop only the
  removed `ACCEL_TO_DECEL`. The alternative is for rheoslice to own per-feature accel/SCV. Which?
  **Open.**

- **Q-FW-1** Which Kalico build do you run: `main` or `bleeding-edge-v2`? Nonlinear PA, extruder/
  input-shaper sync and smooth shapers exist only on BE2. Which of these, and `limited_corexy`
  and MPC, are enabled?
  **Answer (2026-12-21):** runs `main` today; willing to switch to BE2. BE2 becomes the reference (ADR-0003).
  MPC in use; switching to `limited_corexy` (Q-HW-2).
- **Q-MOTION-1** Approve split rev. 2 ("firmware owns time; slicer owns space and the model";
  the slicer fits Kalico's nonlinear PA from physics) and the revised phases?
  **Answer (2026-12-21):** approved.
- **Q-FW-2** Firmware tiers: Kalico BE2 = reference; Kalico main / mainline Klipper = linear-PA
  fallback; Marlin/RRF best-effort *after* v1?
  **Answer (2026-12-21):** approved.
- **Q-FW-3** If the tanh/recipr fit to the physics model is poor, are we willing to propose a
  physics-based PA model upstream to Kalico (C change)?
  **Answer (2026-12-21):** yes, and more: the user wants rheoslice to make its own PA changes, and
  acceleration/planner changes if needed. See ADR-0003 and FW-firmware-extensions.md.
- **Q-FW-4** Build the optional Python Kalico plugin (`RHEO_CHECK`, config reporting via
  Moonraker, encoder calibration capture)? In v1, or later?
  **Answer (2026-12-21):** later.
- **Q-FW-5** Where does firmware code live: a Kalico fork repo (GPL-3.0) owned by the project,
  separate from the AGPL Rust repo?
  **Answer (2026-12-21):** project-owned Kalico fork.
- **Q-FW-6** Upstream-first (design as Kalico PRs, fork only as a staging branch) or
  fork-first (ship our own Kalico branch and upstream later)?
  **Answer (2026-12-21):** fork-first. ADR-0003 amended.
- **Q-FW-7** Which acceleration/planner changes interest you: extruder-aware planning (FW-B),
  S-curve / flow-continuous accel (FW-C), or decide after simulation shows the need?
  **Answer (2026-12-21):** let the simulation decide.
- **Q-HW-1** Brand/model of the 0.5 mm tungsten-carbide nozzle, and is it solid TC or a TC insert in a
  brass/copper body? We need orifice land length, internal cone angle and bore.
  **Answer (2026-12-21):** 3DKatten "purple" nozzle, solid tungsten carbide, geometry unknown. The model will
  identify effective parameters from tests (CAL-nozzle-identification.md); direct
  measurement is optional, for CFD.
- **Q-HW-2** The live config uses `kinematics: corexy`, not `limited_corexy`. Should the
  reference profile assume plain corexy, or are you about to switch?
  **Answer (2026-12-21):** switching to `limited_corexy`. The reference profile assumes it.
- **Q-HW-3** `printer.cfg` includes `toolheads/monolith.cfg` (37:2 extruder on a TMC5160 @ 48 V,
  120 W heater), not `trinity.cfg` (Sherpa Mini, 70 W). Which toolhead/hotend is installed
  now, and which is the reference for development?
  **Answer (2026-12-21):** switching to the Trinity config (Sherpa Mini + Chube Compact) with an 80 W heater
  for the tests. Trinity is the development reference.

## Brick layers

- **Q-BRICK-1** Which loops shift: alternate loops including the outer wall, inner only, or configurable?
  **Answer (2026-12-21):** configurable; default = outer wall flat, alternating inner loops raised.
- **Q-BRICK-2** Brick layers on walls only, or also an interlocking infill/solid variant?
  **Answer (2026-12-21):** walls only, plus an option to *sandwich infill between alternating
  layers of extra internal wall*. Exact geometry and v1-vs-later: see Q-BRICK-4.
- **Q-BRICK-3** Freedom-to-operate / patent check: who owns it, and does it gate release?
  **Answer (2026-12-21):** the user's research indicates brick layers are not fully patented;
  proceed on that assumption. Release is not gated on this.
- **Q-BRICK-4** Clarify the infill-sandwich option (see BRICK spec §Infill sandwich).
  **Answer (2026-12-21):** interpretation confirmed; deferred to v2.
  **Correction from the user:** only the *first* layer of a raised wall is 1.5h; later layers of
  that wall are a standard h (the stack stays offset by h/2). Slopes need careful design.
  See BRICK spec §Design approach.
- **Q-BRICK-5** When the height-map rules lower part of a raised loop, change Z partway along
  the loop or split it into separate paths?
  **Answer (2026-12-21):** split into separate paths. Recorded as ADR-0002, to be revisited later.
- **Q-BRICK-6** Brick slope threshold (sideways shift per layer, as % of line width)?
  **Answer (2026-12-21):** settle with test prints. Part of the validation plan.

## Process

- **Q-SCOPE-5** Which test printer(s) (kinematics, hotend, extruder, Klipper config)?
  **Answer (2026-12-21):** Voron Trident with Monolith AWD; "Trinity" with a Chube Compact hotend
  and Sherpa Mini extruder. See `hardware.md`. Pending: Klipper configs, and
  confirmation of the printer/toolhead split (Q-SCOPE-6).
- **Q-SCOPE-6** Is "Trinity" a second printer, or the Trident's toolhead?
  **Answer (2026-12-21):** Trinity is the Trident's toolhead (WV-design). There is one test printer.

## Profiles / compatibility

- **Q-PROF-1** Import OrcaSlicer/PrusaSlicer/Bambu profiles and 3MF projects?
  **Deferred (2026-12-21):** revisit once we know whether our custom filament/flow-model settings
  can map to or from other slicers' formats. Our own format comes first, designed so
  importers can be added later. _Open_

## Validation

- **Q-VAL-1** What test printers and measurement gear are available (calipers, microscope,
  camera, load cell / extruder force sensor, tensile tester)?
  **Answer (2026-12-21):** 0.01 g scale, calipers/micrometer, microscope/camera, filament-motion
  encoder (planned). No load cell. Tensile tester: not mentioned.
