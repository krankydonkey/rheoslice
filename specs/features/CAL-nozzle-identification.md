# Feature: Nozzle and hotend identification from measurements and test prints: Draft

Problem: the reference nozzle (3DKatten "purple", solid tungsten carbide, 0.5 mm) has
no published internal geometry, and most nozzles are in the same situation. The model
needs a way to work without a datasheet.

## Key point: identify effective parameters, not drawings

The 1D model doesn't need land length and cone angle as separate numbers. For a
shear-thinning (power-law) melt, the pressure drop through the nozzle collapses to

```
ΔP(Q, T) ≈ K_eff · a_T(T) · Q^n
```

- `n`: the material's shear-thinning index (literature prior for ABS ≈ 0.3–0.4; refined by fit).
- `a_T(T)`: the temperature shift (Arrhenius/WLF).
- `K_eff`: lumps together **all** the geometry: land L/R^(3n+1), cone angle, entry losses.

Together with the feed-path/melt compliance `C` and the melt-capacity limit, that is
everything the reduced-order model and PA fitting need. Separate geometry numbers are only
needed for the offline CFD work (Q-FLOW-3). For those, use the direct methods in section 2.

Wall shear rate in a 0.5 mm orifice at 10 mm³/s is ~10³ s⁻¹, well inside the
shear-thinning regime, so the power-law form is appropriate over the printing range.

## 1. Test prints / extrusion tests (no load cell needed)

Pressure can't be measured directly. Instead, every test measures something that
pressure *causes*:

| # | Test | Procedure | What it measures | Identifies |
|---|---|---|---|---|
| T1 | **Ooze-volume test** | PA off. Extrude at a steady flow Q into air for several seconds, stop the extruder abruptly, and collect the drool over a fixed time. Repeat ~20× per Q and weigh the total (0.01 g scale). Several Q values, 2–3 temperatures | Stored volume released ≈ `C·ΔP(Q,T)` | Shape of ΔP(Q): exponent n, `C·K_eff`, `a_T` |
| T2 | **Flow-step line test** | PA off. Print straight lines at constant speed with a step change in E/mm partway along, and a few with an abrupt stop while the toolhead keeps moving slowly. Photograph with a scale and measure the width profile along each line | Transition and decay of line width over time | Time constant τ = R·C at each Q. With T1, this separates `C` from `K_eff` |
| T3 | **Die-swell test** | Extrude into air at several Q, let the strand cool hanging, measure strand diameter with the micrometer | Swell ratio D_strand/D vs shear rate | Bead-formation input; a short land gives more swell, so it is a rough check on land L/D |
| T4 | **Max-flow / slip test** | Extrude at rising Q at each temperature and weigh the output (the same data as η(Q), FLOW-L-2) | Delivered fraction η(Q,T) and where it falls off | Melt-capacity limit and slip vs pressure (the knee marks a pressure ceiling) |
| T5 | **Temperature sweep** | Repeat T1/T4 at 3 temperatures across the ABS window | Temperature dependence | `a_T` (activation energy) |

All tests are G-code that rheoslice generates (FLOW-004), with a guided procedure for
entering the measurements. Repeats and fit uncertainties are reported, so the user knows
when the data is good enough.

**Optional motor-load proxy (research):** the TMC driver's StallGuard reading
(`SG_RESULT`) responds to load, so it could give a direct pressure trace during T1/T2.
Caveat: TMC2209 StallGuard only works in StealthChop mode, while TMC5160 StallGuard2 works in
SpreadCycle. Both reference extruders run SpreadCycle (`stealthchop_threshold: 0`), so
only the 5160 is a candidate. Validate before relying on it.

## 2. Direct geometry measurement (for CFD and as a sanity check)

| Method | What it gives |
|---|---|
| **Pin gauges** (0.45–0.55 mm set) in the orifice | Orifice diameter to ±0.005 mm |
| **Microscope photo** of the tip with a scale reference | Orifice diameter, tip flat diameter (affects bead ironing) |
| **Cold-pull cast** (nylon or ABS, pulled at ~90–120 °C) | The plug's shape reproduces the internal cone angle and bore. The land "thread" often snaps, so its length is a lower bound. Several pulls, measured under the microscope |
| **Ask 3DKatten** for a drawing | Ground truth if they share it |

## 3. Requirements

- **CAL-001** The slicer shall identify `K_eff`, `n`, `C`, `a_T` and the melt-capacity limit
  for a hotend+nozzle+filament from tests T1–T5, without needing the nozzle's internal
  geometry.
- **CAL-002** Where nozzle geometry *is* known, the slicer shall use it as a prior for
  `K_eff` and report any disagreement with the measured value.
- **CAL-003** Every identified parameter shall be reported with an uncertainty, and the
  calibration shall suggest which test to repeat when an uncertainty is too large.
