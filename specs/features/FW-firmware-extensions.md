# Feature: Firmware extensions (Kalico BE2): Draft

Governed by ADR-0003: a project-owned Kalico fork, fork-first. Work items are listed in
priority order. FW-B and FW-C are **decided by simulation** (Q-FW-7): a planner change is
made only when the simulator shows a significant improvement that stock BE2 features
(including smooth shapers) can't deliver.

## FW-A: Physics-based pressure-advance model (committed)

Add a PA model to `kin_extruder.c` + `extruder.py` whose advance function comes from
the rheology model, instead of fitting tanh/recipr curves.

- Candidate form: `ΔE(v) = A·v + C·(v)^n` (power-law pressure), or a two-term form that
  separates melt compressibility from feed-path compliance. The final form is chosen
  from the reduced-order model (FLOW spec) and CFD checks.
- Possibly **temperature-aware**: viscosity scales with T. The model could take a
  temperature scaling factor that the slicer sets per region with no stall, or read the
  heater's measured temperature directly (research).
- Must keep the existing PA properties: runs at step resolution, uses the existing
  smoother, no-stall parameter updates through `register_lookahead_callback`.
- Acceptance: lower measured corner/line-width error than the best-tuned tanh/recipr on
  the reference printer, at equal speed (test prints defined under VAL).

## FW-B: Extruder-aware planning (candidate, needs evidence)

Kalico's docs warn that nonlinear PA can demand more extruder speed and acceleration
than the planner allows for. The planner limits toolhead motion but doesn't account for
the extra extruder motion PA adds. Candidate change: limit junction/accel so the
*PA-adjusted* extruder velocity/accel stays within the extruder's limits (skipped steps
on a Sherpa Mini with a small motor are a real risk at high flow).

## FW-C: Flow-continuous acceleration (candidate, research)

Constant-acceleration trapezoids produce step changes in flow acceleration, which PA
turns into sharp extruder transients. Options:
- jerk-limited (S-curve) acceleration;
- Kalico's smooth input shapers (already present, partly achieve this);
- limiting dQ/dt rather than toolhead acceleration on extrusion moves.

Evaluate in simulation first. Change firmware only if the simulated improvement is
significant and smooth shapers don't already deliver it.

## FW-D: Calibration support (deferred, see Q-FW-4)

Python plugin: config check, config reporting, encoder pulse timestamping.

## Conformance testing (all FW items)

The rheoslice Rust simulator must reproduce Kalico's move timing and extruder position
for any G-code file. Check: run the G-code through Kalico batch mode with the reference
printer config, decode the step/queue output, and compare with the simulator within a
tolerance. Pin specific Kalico commits in CI.
