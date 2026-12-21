# Requirements: Draft

EARS forms: *ubiquitous* ("The slicer shall…"), *event* ("When…, the slicer shall…"),
*state* ("While…"), *optional* ("Where…"), *unwanted* ("If…, then…").
`[Q-x]` marks a dependency on an open question.

## FLOW

- **FLOW-001** The slicer shall predict the volumetric flow leaving the nozzle along every
  extrusion move, using a model with compliance, shear-thinning viscosity and temperature terms.
- **FLOW-002** The slicer shall compensate extrusion so that the predicted deposited bead
  cross-section stays within a configurable tolerance of the target along the whole toolpath (Phase A: PA/speed/η; Phase B: E pre-compensation).
- **FLOW-003** When the predicted required volumetric flow exceeds the modelled melting
  capacity, the slicer shall reduce speed for that segment rather than under-extrude.
- **FLOW-004** The slicer shall offer calibration prints/routines that fit each flow-model
  parameter from measurements the user can make with a 0.01 g scale, calipers, or a
  microscope/camera image.
- **FLOW-009** Where a filament-motion encoder is configured, the slicer shall support
  calibration routines that use encoder data to measure gear slip / η(Q) in-situ.
- **FLOW-010** The model shall be designed for direct-drive extruders, including high-flow
  hotends (thermal limits are first-class). Bowden support is deferred.
- **FLOW-006** The slicer shall compensate steady-state back-pressure extrusion loss using a
  calibrated, flow-rate-dependent loss curve η(Q) per hotend+filament (see FLOW-L-1…5).
- **FLOW-007** The slicer shall correct curvature-dependent bead asymmetry on arcs and at corners.
- **FLOW-008** The slicer shall reduce seam and start/stop defects by managing residual melt pressure.
- **FLOW-005** Where flow compensation is disabled, the slicer shall output G-code
  equivalent to a conventional slicer's.

## MOTION

- **MOTION-001** The slicer shall simulate the target firmware's motion planner (Kalico/Klipper, including `limited_corexy`
  per-axis acceleration) to obtain the
  toolhead velocity profile used by the flow model.
- **MOTION-002** The Klipper planner simulation shall reproduce Klipper's lookahead, trapezoid,
  square-corner, minimum-cruise-ratio and extruder-junction (`instantaneous_corner_velocity`)
  behaviour, matching Klipper's own computed move timing to within a tolerance TBD.
- **MOTION-003** The slicer's start G-code shall explicitly set every planner and PA parameter
  the prediction depends on and can set at runtime ("enforce, don't assume").
- **MOTION-006** The slicer shall never emit mid-print commands that stall step generation
  (changing PA SMOOTH_TIME, TIME_OFFSET, or turning PA on/off). These are set once at print start.
- **FLOW-011** Where the firmware offers Kalico nonlinear PA, the slicer shall compute the PA
  model parameters (MODEL, ADVANCE, OFFSET, VELOCITY, SMOOTH_TIME, TIME_OFFSET) from the
  calibrated rheology model and report the fit error. [Q-FW-1]
- **FLOW-012** Where a filament profile defines thermal properties, the slicer shall emit
  `MPC_SET` with them at print start (Kalico).
- **MOTION-004** The slicer shall iterate simulate → predict bead error → adjust until the
  predicted error is within tolerance or an iteration limit is reached. [Q-MOTION-1]
- **MOTION-005** Firmware support shall go through a `FirmwareTarget` abstraction. Kalico BE2 is the
  reference; Kalico main/Klipper are the fallback; Marlin/RRF are best-effort. [Q-FW-2]

## GCODE

- **GCODE-001** The slicer shall emit G-code for Kalico (reference) and Klipper, including
  runtime `SET_PRESSURE_ADVANCE` / `SET_VELOCITY_LIMIT` changes.
- **GCODE-002** The slicer shall emit straight-line moves only (G0/G1). No G2/G3 arcs.

## FW

- **FW-001** The project shall provide a physics-based PA model for Kalico BE2 (FW-A),
  shipped from the project-owned Kalico fork (ADR-0003).
- **FW-004** Planner/acceleration changes (FW-B, FW-C) shall be made only when simulation
  shows a significant improvement over stock BE2 (threshold TBD in VAL).
- **FW-002** Every slicer feature shall work without rheoslice firmware extensions,
  falling back to the firmware tiers.
- **FW-003** The printer profile shall record firmware branch/commit and which extensions
  are available. The G-code header shall record what it was sliced against.

## VAL

- **VAL-000** Calibration requirements CAL-001…003 are in `features/CAL-nozzle-identification.md`.

- **VAL-001** The motion simulator shall be checked in CI against Kalico batch-mode output
  for a corpus of G-code files, at pinned Kalico commits.

## UI

- **UI-001** v1 shall be a Rust library crate plus a CLI that slices a mesh with profiles to G-code.

## BRICK

- **BRICK-001** Where brick layers are enabled, the slicer shall raise the configured set of
  perimeter loops (default: alternating inner loops, outer wall not raised) by half a layer height.
- **BRICK-002** The first layer of a raised loop shall be 1.5h tall, its last layer 0.5h tall,
  and every layer in between a standard h tall.
- **BRICK-003** The slicer shall compute each bead segment's height as (target top Z − top of
  the material below), using a per-layer height map and a one-layer look-ahead, so that slopes,
  top/bottom skins and changes in loop count are handled without special cases.
- **BRICK-004** The flow model shall use each segment's actual bead cross-section, which may
  vary along a single loop.
- **BRICK-009** Where height-map rules change a raised loop's target Z partway along it,
  the slicer shall split the loop into separate single-Z paths (ADR-0002).
- **BRICK-005** Within a layer, the slicer shall print all extrusion at the base layer height
  before any raised extrusion, to avoid nozzle collisions.
- **BRICK-006** Where the sideways shift of a wall between layers exceeds a configurable
  threshold, the slicer shall switch that stretch of wall to normal layers, with a proper
  0.5h end and 1.5h restart. [Q-BRICK-6]
- **BRICK-007** Where brick layers are enabled, raised loops shall start from layer 2 by
  default (configurable).
- **BRICK-008** (v2) Infill sandwich: an extra internal wall loop on alternating layers, with
  infill filling that strip on the layers in between.

## CORE

- **CORE-001** The slicer shall import STL and 3MF meshes (importing 3MF *project settings* is deferred, Q-PROF-1).
- **CORE-002** The slicer shall generate perimeters, infill, top/bottom solid layers, skirt/brim.
- **CORE-003** The slicer shall generate Arachne-style variable-width walls (v1).
- **CORE-004** Supports and multi-material are out of v1 scope (later phases).

## PROJECT

- **PROJ-001** The project shall build and pass CI on Linux, macOS and Windows.
- **PROJ-002** The profile/settings format shall be documented and versioned, with migrations
  between versions.

## PERF

- **PERF-001** _Target slicing time TBD._
