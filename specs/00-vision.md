# Vision: Draft

## Problem

Today's slicers assume extrusion is ideal: the volume they command is the volume that
leaves the nozzle at that instant. In reality, molten plastic is a compressible,
shear-thinning, temperature-sensitive fluid sitting behind a compliant feed path.
When the toolhead slows for a corner or changes speed along a curve, the pressure in
the melt chamber lags. The result is bulging corners, thin lines after corners, seam
blobs, and inconsistent line width on curves. Pressure advance fixes this with a single
linear constant, which is a crude first-order approximation of the real physics.

Walls printed as plain stacked layers also bond weakly in Z. Brick layers fix this by
staggering alternate perimeters by half a layer height so the walls interlock, but no
mainstream slicer treats the technique as a first-class feature.

## Product

**rheoslice**, a 3D-printer slicer written in Rust, with:

1. **Physics-based flow control (headline feature).** A model of the molten plastic
   (viscosity, compressibility, feed-path compliance, thermal limits) predicts what
   the nozzle will actually deliver along each toolpath, and the slicer compensates so
   the deposited bead matches the intended geometry through curves and corners.
2. **Brick layers as a core feature.** Z-staggered perimeters built into toolpath
   generation itself (not run as a post-processing script), with correct handling of the
   first and last layers, seams, and interaction with infill and top/bottom surfaces.
3. **A broad OrcaSlicer-class feature set**, phased in over time (scope: see `questions.md`).

## Strategy (ADR-0004)

The physics core ships first as a **G-code compensator** for OrcaSlicer output (CLI and
Orca plugin), together with the calibration tools. Brick layers are a rheoslice slicer stage
working on the toolpath model rebuilt from Orca's output (ADR-0006), applied in the same
run as flow compensation. Our own mesh-to-toolpath pipeline is built only if the ADR-0004 gate shows
that Orca integration blocks the goals.

## Goals

- G1: Measurably better dimensional accuracy and line-width consistency at corners
  and on curves than OrcaSlicer with tuned pressure advance, at equal print time.
- G2: Measurably stronger Z-direction strength of walls with brick layers enabled.
- G3: Compensating a typical print adds no more than a few seconds to slicing (exact PERF
  target TBD); if our own pipeline is built, its slicing speed is comparable to OrcaSlicer's.
- G4: Every flow-model parameter can be calibrated by the user from test prints.

## Non-goals (provisional)

- Running full 3D CFD during slicing (too slow). CFD may be used offline to build or
  check the reduced-order model.
- v1: firmware other than Kalico/Klipper, Bowden extruders, supports, multi-material, arc (G2/G3) output,
  GUI, importing other slicers' profiles.

## Audience

A public open-source project (AGPL-3.0). It is developed against the maintainer's
Voron Trident running Kalico (see `hardware.md`), but nothing in the design may assume them.

## Success metrics

_TBD: depends on available measurement equipment (Q-VAL-1)._
