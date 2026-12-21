# Reference hardware

The printer used to develop and validate rheoslice. Defaults must not assume it.

Config snapshot fetched 2026-12-21 from the printer's Moonraker API. Raw files are in
`local/printer_config/` (gitignored, so they are not published). Firmware reports
**Kalico v2026.12.00-1-gd13618c6-dirty** (`main` @ d13618c).

## Summary

| Item | Value |
|---|---|
| Printer | Voron Trident, CoreXY, 297 × 311 mm |
| Motion | AWD: stepper_x/x1, y/y1 on TMC5160 @ 1.6 A, `motors_sync` plugin |
| Kinematics | live: `corexy` → **switching to `limited_corexy`** (reference) |
| Toolhead | live: `monolith.cfg` → **switching to `trinity.cfg`** (reference: Trinity + Sherpa Mini + Chube Compact, 80 W heater) |
| Nozzle | 3DKatten "purple", **solid tungsten carbide, 0.5 mm**, geometry unknown (see CAL-nozzle-identification.md) |
| Probe / accelerometer | Beacon RevH (contact + proximity), used for resonance tests |
| Chamber | heated (`SET_CHAMBER` / `WAIT_CHAMBER` macros), `Chamber_Lower` sensor |

## Motion limits (live)

| Parameter | Value |
|---|---|
| max_velocity | 450 mm/s |
| max_accel | 26 000 mm/s² |
| minimum_cruise_ratio | 0.5 (default) |
| square_corner_velocity | 20 mm/s |
| input shaper | X: mzv 149.8 Hz (ζ 0.098) · Y: mzv 95.8 Hz (ζ 0.066) |
| firmware retraction | 0.5 mm @ 35 mm/s, no z-hop |

## Extruder / hotend

| Parameter | monolith.cfg (live at snapshot, not reference) | trinity.cfg (**reference**) |
|---|---|---|
| Gear ratio / rotation_distance | 37:2 / 51.08 (≈1159 steps/mm) | 50:8 / 22.222 (≈900 steps/mm), Sherpa Mini |
| Driver | TMC5160 @ 0.85 A, 48 V | TMC2209 @ 0.7 A, 24 V |
| Motor | LDO 36STH20-1004AHG | same |
| Heater (MPC `heater_power`) | 120 W | 70 W in file → **80 W** after the switch |
| MPC block heat capacity / sensor resp. | 26.06 / 0.0941 | 34.64 / 0.0648 |
| PA / smooth time | 0.05 / 0.02 s | 0.05 / 0.02 s |
| instantaneous_corner_velocity | **10 mm/s** | 10 mm/s |
| max_extrude_cross_section | 2.0 mm² | 2.0 mm² |
| nozzle_diameter | 0.5 | 0.5 |
| MPC filament | density 1.07, heat capacity 2.1 (ABS-like) | same |
| Thermistor | PT1000 via MAX31865 (2-wire) | same |

Implications:
- With `instantaneous_corner_velocity: 10`, the extruder junction caps are 10× looser
  than the default used in MOTION-firmware-split.md's example. A ±10% E/mm step at 0.4×0.2
  only caps the junction at ~3000 mm/s, so in practice it doesn't limit anything. The
  simulator must still use the configured value.
- MPC is already set up with ABS-like filament constants. The slicer should emit
  `MPC_SET` per filament profile (FLOW-012).
- `PRINT_START` takes `BED`, `EXTRUDER`, `CHAMBER`. The chamber target is available as a
  flow-model input (ABS/ASA).

## Chube Compact: published specs

From Luke's Laboratory and retailer listings. Not yet measured by us.

| Spec | Value |
|---|---|
| Melt zone | 33 mm before the nozzle |
| Nozzle thread | V6 / RepRap, M6×1.0 |
| Heatbreak | "Chalice" titanium |
| Heater | 24 V 80 W, 6×16 mm cartridge |
| Sensor | PT1000, 3×15 mm |
| Mount | Dragon pattern, M3 |
| Volumetric flow, bore | Not published. Measure (CAL tests T4) |

The reference build uses the 80 W cartridge (Q-HW-3); `trinity.cfg` still says 70 W.

## Checklist after the switch (before any calibration tests)

The flow-model tests depend on these, so do them first:
1. `trinity.cfg`: `heater_power: 80`, then **re-run `MPC_CALIBRATE`**. The block heat capacity,
   sensor responsiveness and ambient transfer in the file were measured with the old heater.
2. `[printer] kinematics: limited_corexy` with `max_x_accel` / `max_y_accel`.
   Y resonates lower than X (95.8 vs 149.8 Hz with the current toolhead), so expect a lower Y limit.
3. **Re-run input shaper calibration.** Toolhead mass and stiffness change with the Trinity, so
   the current shaper frequencies no longer apply.
4. Calibrate the Sherpa Mini's `rotation_distance` at **very low flow** (≈1 mm³/s or less), so
   the η(Q) loss curve has a clean zero-pressure reference.
5. When convenient, switch Kalico to `bleeding-edge-v2` (the reference firmware, ADR-0003).
   It's not needed for T1–T5: those run with PA off.
6. Tell me when it's done, and I'll re-fetch the config from Moonraker and update this file.

## Measurement equipment
0.01 g scale · calipers/micrometer · microscope/camera · filament-motion encoder (planned).
Suggested additions for nozzle identification: pin-gauge set (0.45–0.55 mm), nylon for cold pulls.
