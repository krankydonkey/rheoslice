# Tasks: Draft

Implementation slices for **M0–M2** plus the two early spikes. M3/M4 are outlined at the end
and get detailed once M1 is done. Every task cites the requirements it serves; a task is
done when its acceptance criteria pass in CI (or, for `H` tasks, when the result is
recorded in `hardware.md`).

Task size target: 1–3 focused days. Status values: `todo` → `doing` → `done`.

Assumptions: the repo is hosted on GitHub (CI = GitHub Actions); Rust stable, edition 2024.

---

## Spikes (start immediately, in parallel with M0)

### S-A0 · OrcaSlicer 2.5 G-code inventory · `done` (2026-12-22: `specs/research/orca-gcode-notes.md`, `conformance/corpus/orca/`)
Read OrcaSlicer 2.5.0 source (G-code writer and processor) and slice a few fixture models
with Orca's CLI. Record in `specs/research/orca-gcode-notes.md`:
- reserved comment tags (feature type, width, height, layer change, Z, …): exact syntax
  and when each is emitted;
- E mode, firmware vs. slicer retraction, wipe and Z-hop output, arc fitting;
- adaptive-PA and per-feature `SET_VELOCITY_LIMIT`/`M204` output format;
- `EXCLUDE_OBJECT_*` output;
- how Classic vs Arachne walls appear in the output (open/closed paths, gap fill).
- **Reqs:** GCODE-003, GCODE-004, BRICK-012 · **Acceptance:** notes file, plus a starter
  corpus of Orca 2.5 G-code (Classic and Arachne, with and without adaptive PA) checked into
  `conformance/corpus/orca/`.
- **Needs:** OrcaSlicer 2.5.x installed locally.

### S-A1 · Polygon backend · `done` (2026-12-22: ADR-0007, proposed)
Compare a pure-Rust Clipper2 port, `i_overlay`, and FFI to C++ Clipper2. Criteria:
- robustness of union/difference/offset on bead footprints from the S-A0 corpus;
- offset quality (round joins, arc tolerance);
- speed;
- clean Windows/macOS/Linux builds;
- AGPL-compatible license.

Write up the result as ADR-0007.
- **Reqs:** BRICK-003 (height maps), architecture A1 · **Acceptance:** ADR-0007 with a benchmark table.

---

## M0 · Skeleton

| ID | Task | Reqs | Acceptance |
|---|---|---|---|
| T0.1 | Cargo workspace with crate stubs: rheo-core, -profile, -toolpath, -gcode, -intent, -motion, -flow, -comp, -cal, -brick, -travel, `rheoslice` CLI. rustfmt, clippy config, SPDX `AGPL-3.0-or-later` headers, `cargo-deny` licence policy | PROJ-001, ADR-0001 | `cargo build --workspace`, `cargo deny check` pass |
| T0.2 | CI: fmt, clippy (`-D warnings`), tests, deny on Linux/macOS/Windows | PROJ-001 | Green on all 3 OSes |
| T0.3 | `rheo-core` units: `Mm`, `Mm2`, `Mm3`, `MmPerS`, `MmPerS2`, `Mm3PerS`, `Seconds`, `Celsius`, `Watts`, with dimension-correct ops (e.g. `Mm3PerS / Mm2 → MmPerS`) and serde | Arch §1.3 | Unit tests; wrong-unit ops fail to compile (`compile_fail` doctests, which don't depend on compiler message text) |
| T0.4 | `rheo-core` geometry basics: integer `Point2` (nm) ↔ `f64` mm conversions; polyline length, resampling, discrete curvature (signed, windowed) | FLOW-007, Arch §4.1 | Curvature of sampled circles within 1% of 1/R for R ≥ 2 mm |
| T0.5 | `rheo-profile` schema v1: printer (kinematics incl. `limited_corexy` limits, velocity limits, SCV, MCR, extruder: rotation distance, gear ratio, ICV, max cross-section, PA model + params, input shaper, firmware branch/commit/extensions), filament, flow profile (K_eff, n, C, a_T, melt-capacity curve, η(Q), uncertainties, provenance). TOML, `schema_version`, `inherits` | PROJ-002, FLOW-L-1, FW-003 | Round-trip tests; validation errors name the field |
| T0.6 | `rheoslice printer import --moonraker URL`: query `configfile settings` → printer profile. Warn on unsupported/missing items. Test fixture is a **sanitised** copy of the reference config (no serial IDs, host or IP) | Arch §7 | Importing the fixture reproduces the values in `hardware.md` |
| T0.7 | Shipped profiles: `profiles/printer/voron-trident-trinity.toml` (values filled in after H1–H4), `profiles/filament/abs-generic.toml` | — | Profiles load and validate |

---

## M1 · Simulate anything

Goal: for any G-code file, rheoslice's simulated move timing and stepper positions match
real Kalico (main and BE2) within tolerance.

| ID | Task | Reqs | Acceptance |
|---|---|---|---|
| T1.1 | `rheo-gcode` streaming parser: line numbers, comments kept, G0/1/2/3/4, G90/91, M82/83, G92, G10/G11, M204, M220/M221, M104/109/106/107, `SET_VELOCITY_LIMIT`, `SET_PRESSURE_ADVANCE` (all params incl. MODEL/OFFSET/VELOCITY/TIME_OFFSET/SMOOTH_TIME), `SET_KINEMATICS_LIMIT`, `EXCLUDE_OBJECT_*`; unknown commands kept and flagged | GCODE-003 | Parses the S-A0 corpus with zero unexpected errors; fuzz test (cargo-fuzz) runs 10 min with no panics |
| T1.2 | Machine-state interpreter → `MotionPlan`: abs/rel E, G92, firmware-retraction expansion from the profile, G2/G3 → segments using a port of Kalico's `gcode_arcs`, limit/PA change events in order | GCODE-003, MOTION-001 | Arc output matches Kalico's segmentation exactly on arc fixtures |
| T1.3 | Kalico lookahead port (`toolhead.py`): moves, junction speed from SCV, minimum_cruise_ratio, accel/decel planning, lazy flushing behaviour. Each function cites the Kalico file + commit it mirrors | MOTION-002 | Unit tests on hand-computed cases; conformance (T1.8) |
| T1.4 | Kinematics: corexy and `limited_corexy` (per-axis accel, `scale_xy_accel`, `SET_KINEMATICS_LIMIT`); toolhead → stepper (a/b/z/e) positions | MOTION-002 | Conformance on direction-dependent accel fixtures |
| T1.5 | Extruder: ICV junction rule, max-cross-section check, extrude-only limits, PA models (linear, tanh, recipr) with smoothing and time offset; stall-causing parameter changes flagged | MOTION-002, MOTION-006 | Conformance on PA/E-ratio-step fixtures; a lint reports stall-causing commands |
| T1.6 | Input shaping: discrete shapers (zv, mzv, ei, 2hump_ei, 3hump_ei) on XY; BE2 extruder sync (`enabled_extruders`). Smooth shapers as T1.6b | MOTION-002 | Conformance with shaping enabled on main and BE2 |
| T1.7 | `Trajectory` type + `rheoslice sim --dump-trajectory out.parquet\|csv` (t, xyz, v, a, e_nominal, e_pa) | COMP-005 | Dump of a fixture loads in Python and plots correctly |
| T1.8 | Conformance harness (`conformance/`, `xtask conformance`): fetch Kalico at pinned commits (main `d13618c`, BE2 `fb4e09b`), build the stm32h723 MCU data dictionary, run batch mode (`klippy.py cfg -i in.gcode -o out.serial -d klipper.dict`), decode with `parsedump.py`, rebuild per-stepper step times, compare with `rheo-motion` | VAL-001 | Linux CI job; tolerance agreed in the task (proposal: ≤ 1 microstep position error, ≤ 20 µs timing error) |
| T1.9 | Conformance corpus: synthetic G-code (corner angles 5–175°, short zig-zags, E/mm steps, PA/accel changes mid-print, arcs, retractions) plus Orca 2.5 files from S-A0 | VAL-001 | Corpus documented; every file passes T1.8 |

**M1 done when:** T1.8 is green on the whole corpus for Kalico main and BE2 with the
reference printer config.

---

## M2 · Flow model v0 + calibration

Goal: `rheoslice sim` predicts bead error on Orca G-code, and you can run calibration
prints on the printer that produce a flow profile.

| ID | Task | Reqs | Acceptance |
|---|---|---|---|
| T2.1 | Research note `specs/research/abs-rheology.md`: literature values for ABS/ASA (power-law n, K, Cross-WLF, Arrhenius activation energy, density, heat capacity) with sources, used as priors | FLOW-001, CAL-002 | Note with cited sources and value ranges |
| T2.2 | `rheo-flow` material model: power law + Arrhenius shift (Cross-WLF optional) | FLOW-001 | Matches tabulated literature curves |
| T2.3 | Hotend lumped model: stored volume V, P = V/C, Q_out(P,T), slip η(P), melt-capacity limit (v0: fitted curve, not a thermal ODE); implicit integrator | FLOW-001, -003, -006 | Analytic step-response and steady-state tests; stable at 0.5 ms steps across 0.1–40 mm³/s |
| T2.4 | Bead model v0: Q_out and v → cross-section (rounded rectangle like Orca's), die swell, first-order curvature asymmetry | FLOW-007 | Unit tests; reproduces Orca's own width↔E relation at steady state |
| T2.5 | Minimal `rheo-intent`: target width/height per move from Orca tags + E/mm; role; object | GCODE-004 | Width recovered within 1% on the S-A0 corpus where Orca's width tag is present |
| T2.6 | Forward simulation over a `Trajectory` → predicted width/height along the path; error metrics vs. intent | COMP-005 | Deterministic; a 1-hour print simulates in < 5 s on the dev machine |
| T2.7 | `rheoslice sim` report: per-feature error stats, worst-N corners with locations, limit hits; JSON + terminal summary | COMP-005 | Report on the corpus; Orca adaptive-PA vs. fixed-PA comparison captured in `specs/research/orca-baseline.md` |
| T2.8 | Calibration generators (`rheoslice cal gen`): T1 ooze, T2 flow-step lines, T3 die swell, T4 max-flow/η(Q), T5 temperature sweep, for the reference printer. PA off and set once at the start. Each test writes a measurement template (TOML) | FLOW-004, FLOW-L-2, CAL-001 | Generated G-code passes `rheoslice sim` lint, and a dry run in Kalico batch mode |
| T2.9 | Fitting (`rheoslice cal fit`): nonlinear least squares with covariance → flow profile with uncertainties; suggests which test to repeat | CAL-001…003, FLOW-L-1…5 | Recovers known parameters from synthetic noisy data within stated uncertainty |
| T2.10 | PA fitting: model ΔV(Q) → linear/tanh/recipr parameters + fit error | FLOW-011 | Fit error reported; a synthetic tanh-shaped ΔV recovers its parameters |

**M2 done when:** a calibration run on the reference printer (H7) produces a flow profile,
and `rheoslice sim` reports predicted error for Orca files using it.

---

## H · Hardware tasks (you, on the printer)

| ID | Task | Needed before |
|---|---|---|
| H1 | Switch to `trinity.cfg`, `heater_power: 80`, re-run `MPC_CALIBRATE` | T0.7, H7 |
| H2 | `kinematics: limited_corexy` with `max_x_accel` / `max_y_accel` | T0.7, conformance on the reference config |
| H3 | Re-run input shaper calibration with the Trinity | T0.7 |
| H4 | Calibrate Sherpa Mini `rotation_distance` at very low flow (≤ 1 mm³/s) | H7 |
| H5 | Switch Kalico to `bleeding-edge-v2` | PA experiments (after M2) |
| H6 | Optional: pin-gauge set 0.45–0.55 mm, nylon for cold pulls | CAL direct measurements |
| H7 | Run the calibration prints from T2.8 and enter measurements | M2 done |

After H1–H4, tell me and I'll re-import the config (T0.6) and update `hardware.md`.

---

## Order and parallelism

```
S-A0 ──┬──────────────► T1.9 ─┐
S-A1 ──┼─(ADR-0007)───────────┼──────────────────────► M4 (brick height maps)
M0 ────┴► T1.1 ► T1.2 ► T1.3 ► T1.4 ► T1.5 ► T1.6 ► T1.8 ═► M1
                                   T2.1 ► T2.2 ► T2.3 ► T2.4 ┐
                          T1.7 + T2.5 ───────────────────► T2.6 ► T2.7
                                          T2.8 ► (H7) ► T2.9 ► T2.10 ═► M2
H1–H4 any time before T0.7 / H7
```

## Outline only: M3 and M4 (detailed after M1)

- **M3 Compensator:** full `rheo-intent`, closed loop Phase A (ceilings, PA schedule, η and
  residual E, seams), `rheoslice compensate`, before/after report, `rheo-py` wheel, Orca
  2.5 plugin; then Phase B. (COMP-001…004, FLOW-002/008, MOTION-003/004)
- **M4 Brick layers:** lessons from Orca PR #8181 / GeekDetour, Classic loop recovery,
  `rheo-brick` stage, `rheo-travel` re-planning, fixtures (vertical, slopes, partial top skin,
  variable layer height), strength/surface tests. (BRICK-001…012)
- **Firmware track (from M2):** set up the `rheoslice-kalico` fork, FW-A model, golden vectors.
