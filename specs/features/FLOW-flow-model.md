# Feature: Rheological flow model and compensation: Draft

## Background: why pressure advance is not enough

Here is the extrusion path, from the drive gear to the bead on the bed:

```
drive gear ──(filament / Bowden compliance)──> melt chamber ──(nozzle: shear-thinning flow)──> bead
   E(t)                                          P(t), T(t)          Q_out = f(P, T, geometry)
```

- **Compliance.** Filament and melt compress, the Bowden tube stretches, and gears slip.
  Material pushed in by the gear first builds pressure; it does not leave the nozzle right away.
- **Nonlinear nozzle flow.** Polymer melts thin under shear (power-law / Cross /
  Carreau viscosity), so the flow rate rises faster than linearly with pressure
  (`Q ∝ ΔP^(1/n)` for a power-law fluid in a capillary).
- **Temperature dependence.** Viscosity follows Arrhenius/WLF behaviour. At high flow
  rates the melt doesn't reach the set temperature (limited melting capacity), so it is
  more viscous and needs more pressure.
- **Die swell / bead formation.** What leaves the nozzle is not exactly the bead that
  gets laid down.

Linear pressure advance assumes `ΔP ∝ Q`: one constant at one temperature, with no
thermal limit. This spec replaces that assumption with a reduced-order model that
runs fast enough to evaluate on every toolpath segment.

## Two distinct problems in curves and corners

1. **Dynamic (time-domain).** The toolhead velocity changes (deceleration into corners,
   acceleration out of them, curvature-limited speed on arcs). Pressure lag then makes
   delivered flow ≠ commanded flow. Fixing this requires knowing the *actual* velocity
   profile, which means simulating the firmware's motion planner.
2. **Geometric (space-domain).** On a tight arc, the inner edge of the bead travels a
   shorter path than the outer edge. At a sharp corner, the bead overlaps itself on the
   inside and leaves a gap on the outside. These need curvature-aware width/flow
   adjustments even when extrusion is perfect.

3. **Thermal / melt-capacity limits.** Above a certain flow rate the melt is under-heated, so
   viscosity and back-pressure rise. The model caps speed instead of under-extruding.
4. **Seam / start-stop ooze.** Residual melt pressure at the end of a loop or before a
   travel causes blobs; pressure that hasn't built up at an extrusion start causes gaps.
5. **Back-pressure extrusion loss (steady state).** See below.

All five are in scope (Q-FLOW-1, answered 2026-12-21).

## Back-pressure extrusion loss

E-steps are calibrated at very low flow, where back-pressure is close to zero. At higher
flow, the nozzle back-pressure makes the drive gear slip or bite less deeply into the
filament, and compresses the filament, so slightly less plastic is extruded than
commanded (e.g. 99%). The loss depends on pressure, and pressure depends on flow rate
(and temperature), so the loss is a **curve**, not a constant:

```
delivered_fraction = η(Q, T)      e.g. η(2 mm³/s)=0.999, η(15)=0.99, η(25)=0.975
commanded_E        = target_E / η(Q, T)
```

- **FLOW-L-1** The slicer shall store a loss curve η(Q) per *hotend + extruder + filament*
  combination (optionally also per nozzle temperature).
- **FLOW-L-2** The slicer shall provide a calibration routine that extrudes fixed lengths
  at a series of volumetric flow rates and computes η(Q) from the measurements the user
  enters. Candidate measurements: weighing the extrudate (most accurate, needs a 0.01 g
  scale), or the filament mark-and-measure method. _Method: Q-FLOW-6._
- **FLOW-L-3** For each extrusion segment, the slicer shall multiply the commanded
  extrusion by 1/η(Q) at that segment's predicted flow rate.
- **FLOW-L-4** Where only a single loss factor is known, the slicer shall treat η as constant
  (a flat flow multiplier).
- **FLOW-L-5** When the required Q is outside the calibrated range, the slicer shall warn
  and either extrapolate conservatively or clamp, as configured.

Relationship to the dynamic model: η covers the *steady-state* loss. The pressure-lag
model covers *transients*. Both depend on the same pressure estimate, so once the full
model exists, η can be predicted from the model and then corrected by calibration.

## Realisation strategy

See `MOTION-firmware-split.md` (rev. 2). In short: Kalico's nonlinear PA handles transients
at step resolution, with parameters the slicer *fits from this model*. The slicer handles
geometry, η(Q), speed ceilings, seams and a closed-loop prediction.

## Model fidelity (Q-FLOW-3, answered 2026-12-21)

The slicer runs a fast lumped/1D reduced-order model. Offline CFD (e.g. OpenFOAM,
non-isothermal, Cross-WLF viscosity) is a research tool for checking the model's structure
and pulling out parameter trends for each nozzle geometry. It never runs during slicing.

## First target material: ABS/ASA

Amorphous, typically printed at 240–270 °C in an enclosed chamber. Chamber temperature
affects cooling and die swell, so it is a model input. The first material DB entries and
validation prints use ABS/ASA.

## Inputs from other features

- **Bead cross-section changes along a path.** With brick layers, one loop can contain
  segments that are 1.5h, h and 0.5h tall (BRICK-003/004). The target flow is computed
  per segment: Q_target = A_bead(s)·v(s). This means the flow changes in steps partway
  along a loop, and the dynamic model has to anticipate them, just like a speed change.
- **Straight segments only (GCODE-002).** Curvature for the bead-asymmetry correction
  must be estimated from the polyline geometry (discrete curvature over a window of
  vertices), not taken from arc commands. Toolpath generation should keep a smooth-curve
  representation internally for as long as possible, and only break it into segments for
  output.

## Model parameters (all must be calibratable, G4)

| Parameter | Source |
|---|---|
| Nozzle geometry (diameter, land length, cone angle) | printer profile |
| Feed-path compliance (direct drive vs Bowden length) | calibration |
| Viscosity model params (n, K or Cross/Carreau params, activation energy) | material DB + calibration |
| Melting capacity / heat-transfer coefficient | calibration (max-flow test) |
| Extruder gear slip vs back-pressure | calibration (optional) |

## Open questions

Q-FLOW-1 … Q-FLOW-5 in `../questions.md`.
