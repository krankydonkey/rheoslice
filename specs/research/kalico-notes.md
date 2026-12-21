# Research notes: Kalico (Klipper fork)

Sources: docs.kalico.gg, and source read from github.com/KalicoCrew/kalico:
- `main` @ d13618c (2026-12-04)
- `bleeding-edge-v2` @ fb4e09b (2026-11-18)

"BE2" = the `bleeding-edge-v2` branch. Each item below says whether it was verified in
source or comes from the docs only.

## Pressure advance

| Item | Where | Status |
|---|---|---|
| Nonlinear PA models `tanh` and `recipr` (plus `linear`) | BE2 only (`klippy/chelper/kin_extruder.c`) | Source |
| Formula: `e = e_smooth + A·v + B·f(v/V)` with `f = tanh(x)` or `1 − 1/(1+x)`. `v` = smoothed nominal filament velocity, A = `linear_advance` (`ADVANCE=`), B = `nonlinear_offset` (`OFFSET=`), V = `linearization_velocity` (`VELOCITY=`) | BE2 | Source |
| `pressure_advance_time_offset` (`TIME_OFFSET=`, ±0.2 s) shifts PA timing | BE2 | Source |
| `SET_PRESSURE_ADVANCE` changing only ADVANCE/OFFSET/VELOCITY is applied via `register_lookahead_callback`, i.e. in sync with the move queue, **no flush** | BE2 & main | Source |
| Changing `SMOOTH_TIME`, `TIME_OFFSET`, or enabling/disabling PA calls `flush_step_generation()`, which **stalls motion**. Never do this mid-print. | BE2 & main | Source |
| `MODEL=` selectable at runtime | BE2 | Source |
| Docs: nonlinear PA is tuned by hand with towers and has several interacting parameters; it can demand higher extruder speed and acceleration than linear PA | BE2 docs | Docs |

**Physics fit.** The advance needed to store melt volume in a compliant system is
`ΔV ≈ C·P(Q)`. For a shear-thinning melt, P(Q) is concave in Q (power law `∝ Q^n`,
with n < 1), which matches the shape of tanh/recipr (rises quickly, then levels off) plus
a linear term. So the slicer can *compute* A, B and V from the rheology model instead of
the user tuning towers.

## Motion

| Item | Where | Status |
|---|---|---|
| `SET_VELOCITY_LIMIT` VELOCITY/ACCEL/SQUARE_CORNER_VELOCITY/MINIMUM_CRUISE_RATIO: only `above=0`, **no clamp to config** | main | Source |
| `limited_corexy` / `limited_cartesian`: per-axis accel limits (`max_x_accel`, `max_y_accel`, `scale_xy_accel`), runtime `SET_KINEMATICS_LIMIT` | main | Source |
| Extruder junction rule: `v_junction² ≤ (instantaneous_corner_velocity / |Δ(E/mm)|)²` | BE2 & main | Source |
| Extruder synchronised with input shaping (`[input_shaper] enabled_extruders`) | BE2 only | Source (absent on main) |
| Smooth input shapers (`smooth_zv`, `smooth_mzv`, `smooth_ei`, …, `smoother_freq_x/y`) | BE2 | Docs |
| High-precision step compression | BE2, needs MCU reflash | Docs |

## Thermal

| Item | Where | Status |
|---|---|---|
| MPC heater control with filament feed-forward (looks ahead at extrusion rate); `filament_diameter/density/heat_capacity`; `MPC_SET HEATER=extruder FILAMENT_DENSITY= FILAMENT_HEAT_CAPACITY= FILAMENT_TEMP=` | main | Docs |

## Extensibility

| Item | Where | Status |
|---|---|---|
| Plugins can add `klippy/extras` modules without a dirty git tree; `allow_plugin_override` | main | Docs |
| Python macros, `gcode_shell_command`, `[constants]` | main | Docs |
| A new PA *model* needs C (`kin_extruder.c` function pointer), i.e. an upstream PR, not a plugin | BE2 | Source |

## Sensors

- `filament_motion_sensor` is a runout-style encoder: one pulse per `detection_length`
  (mm). That is too coarse to measure η(Q) to ~0.5% over short distances. It can work
  over long extrusions (≥ 500 mm). A precise measurement needs timestamped pulse
  capture (plugin).
- Filament width sensors (Hall, TSL1401CL) exist. They could later feed a measured
  diameter into flow. Out of scope.
