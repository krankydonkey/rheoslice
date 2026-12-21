# Feature: Slicer ↔ firmware responsibility split: Approved (rev. 2, Kalico)

**Reference firmware: Kalico**, `bleeding-edge-v2` branch (BE2). **Approved 2026-12-21.**
Firmware changes we make ourselves: ADR-0003 and `FW-firmware-extensions.md`. Mainline
Klipper and Kalico `main` are fallbacks; Marlin and RRF are best-effort. Facts and source
references: `../research/kalico-notes.md`.

## 1. What the firmware decides vs. what the slicer can influence

A G-code move tells the firmware *where* to go, *how much* to extrude, and a *maximum*
speed (F). The firmware decides *when* everything happens.

| Aspect | Decided by | Slicer's lever |
|---|---|---|
| Path geometry | **Slicer** | Full control |
| Extrusion per move (E) | **Slicer** | Full control. Within a move, E is distributed in exact proportion to toolhead distance |
| Requested speed per move (F) | **Slicer** | Full control, but only a *ceiling* |
| Actual velocity profile v(t) | **Firmware** lookahead: trapezoids, constant accel | Indirect. **Deterministic, so the slicer simulates it exactly** |
| Acceleration | `max_accel`; per-axis limits with `limited_corexy` | `SET_VELOCITY_LIMIT ACCEL=` (not clamped to config), `SET_KINEMATICS_LIMIT X_ACCEL= Y_ACCEL=` |
| Corner speeds | centripetal approximation from `square_corner_velocity` | `SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY=` or geometry |
| Top speed of short moves | `minimum_cruise_ratio` | `SET_VELOCITY_LIMIT MINIMUM_CRUISE_RATIO=` |
| Junction slow-down when E/mm changes | `instantaneous_corner_velocity` (default 1 mm/s; **10 on the reference printer**) | Ramp E/mm changes. A ±10% step at 0.4×0.2 mm caps the junction at ~300 mm/s with the default, ~3000 mm/s at 10 |
| Transient pressure compensation | **BE2: nonlinear PA** `e + A·v + B·f(v/V)` at step resolution, smoothed, optional time offset | `SET_PRESSURE_ADVANCE ADVANCE= OFFSET= VELOCITY=` mid-print, synced with the queue, no stall |
| PA smoothing, time offset, model, on/off | Firmware | Set **once** at print start. Changing them mid-print flushes step generation (motion stalls) |
| Input shaping | Firmware (BE2: smooth shapers; extruder synced to shaped motion) | Read-only. Simulate it to predict corner rounding; limit accel on outer walls |
| Hotend temperature | MPC with filament feed-forward | Targets (`M104`), material constants (`MPC_SET`) |
| Speed/flow overrides (`M220`, `M221`) | User at print time | Detect and warn |

## 2. The split: "firmware owns time; the slicer owns space and the model"

What Kalico changes: in rev. 1, transient correction in firmware was limited to linear PA,
so the slicer approximated nonlinearity by changing the linear K piece by piece. Kalico
BE2 already runs a **nonlinear, saturating PA at step resolution**, and its shape matches
what shear-thinning rheology predicts (see research notes). So:

**Firmware (Kalico BE2)**
- Trajectory timing, input shaping, and nonlinear PA applied at step resolution, synced to
  the shaped motion.
- Hotend heater control with feed-forward (MPC).

**Slicer**
1. **Fit the PA parameters from physics.** From the rheology model (nozzle geometry,
   viscosity, compliance, temperature), compute the advance curve `ΔE(v)` and fit the
   Kalico model (MODEL, A, B, V, and the smooth time / time offset set once at start).
   This **replaces hand-tuning with towers**: calibration prints measure physical
   parameters, and the slicer derives the PA from them (supports G4). It also reports the
   fit error.
2. **Gain-schedule A/B/V** where the operating point changes the best fit (e.g. nozzle
   temperature changes, a different melt temperature at high flow), using only no-stall
   parameters.
3. **E per segment.** Bead cross-section (brick heights, Arachne width), curvature/corner
   asymmetry, and η(Q) loss compensation, with changes ramped to stay under the extruder
   junction cap.
4. **Speed and accel ceilings** from the model (melt capacity, max pressure, extruder
   speed/accel limits, which nonlinear PA can push up), per feature.
5. **Seam / start-stop pressure management** from the model's predicted pressure.
6. **Closed loop inside the slicer:** simulate the planner + input shaper + Kalico PA, run
   the flow model forward, predict the bead error, adjust 2–5, repeat until within tolerance.
7. **Set the material constants** at start (`MPC_SET` filament density/heat capacity from
   the filament profile).

**Enforce, don't assume.** The start G-code sets every runtime-settable parameter the
prediction relies on (velocity limits, kinematic limits, PA model and parameters, MPC
material). Values G-code can't set (input shaper, `instantaneous_corner_velocity`,
`rotation_distance`, branch/feature availability) come from the printer profile, and an
optional plugin verifies them (section 3).

## 3. Optional Kalico plugin (`rheoslice` extras module)

Kalico loads plugins without a dirty tree, so a Python-only companion module is
practical. Proposed scope:
- `RHEO_CHECK`: aborts the print if the live config/branch/features differ from what the
  G-code was sliced against (the G-code header carries a hash of the values it assumed).
- Reports the config to the slicer through Moonraker, so the printer profile can be
  filled in automatically.
- Calibration capture: timestamps filament-motion encoder pulses against commanded E, for
  in-situ η(Q) and lag measurements (the stock sensor only does runout detection).

A **new PA model** needs C changes in `kin_extruder.c`, so it is firmware work, not
plugin code. It is committed (FW-A in `FW-firmware-extensions.md`), not conditional.

Plugin timing: later, not v1 (Q-FW-4).

## 4. Revised phases (replaces Q-FLOW-2 phases, pending approval)

- **Phase A:** physics-fitted Kalico PA parameters (set at start), η(Q) E scaling,
  bead-geometry E, model-derived speed/accel ceilings, planner simulation (with
  `limited_corexy`).
- **Phase B:** full closed loop (input-shaper + PA simulation, bead-error prediction),
  gain scheduling of A/B/V, ramped residual E corrections, seam pressure management.
- **Firmware track (in parallel with B):** physics-based PA model (FW-A); planner changes only if
  simulation proves they're needed (FW-B/C).
- **Later:** Kalico plugin (in-situ calibration, config check).

Firmware PA stays **on** throughout. Slicer-only transient compensation (PA off, E
micro-segments) is dropped as a plan, for the reasons in rev. 1: coarse resolution,
extruder junction caps feeding back into the velocity profile, and queue load.

## 5. Firmware tiers

| Tier | Firmware | Transient PA | Planner simulation |
|---|---|---|---|
| Extended | Kalico BE2 + rheoslice extensions | Physics-based model (FW-A) | Exact |
| Reference | Kalico BE2 | Nonlinear, physics-fitted | Exact (incl. shaper and extruder sync) |
| Fallback | Kalico main, mainline Klipper | Linear PA, gain-scheduled per segment | Exact (no extruder sync) |
| Best effort | Marlin, RRF | Linear (`M900` / `M572`) | Approximate |

All of this goes through a `FirmwareTarget` trait: capabilities, PA model(s), planner
simulator, G-code dialect, and which commands stall.
