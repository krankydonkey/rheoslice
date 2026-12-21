# Architecture: Draft

How rheoslice is organised as a Rust workspace, and how data flows from **existing
G-code** (first product, ADR-0004) or, conditionally, from a mesh, to compensated G-code.
The requirements are in `01-requirements.md`. Choices that are expensive to reverse get
ADRs. The candidates still open are listed in §11.

Crates marked **(conditional)** are built only if the ADR-0004 gate says to build our
own slicing pipeline.

## 1. Principles

1. **The library is the product.** All functionality lives in library crates. The CLI (v1)
   and a future GUI are thin front-ends (UI-001).
2. **Stages with explicit data between them.** Each pipeline stage is a pure function from
   typed inputs to typed outputs. Outputs are cached and keyed by a hash of exactly the
   settings each stage reads, so a GUI can later re-slice incrementally (only the stages
   whose inputs changed re-run).
3. **Two numeric worlds:**
   - *Geometry* uses integer coordinates (`i64`, 1 unit = 1 nm) for robust polygon booleans
     and offsets.
   - *Toolpaths, motion and physics* use `f64` with unit newtypes (`Mm`, `MmPerS`,
     `Mm3PerS`, `Seconds`, `Celsius`, …) so physics code can't silently mix units.
4. **Deterministic output.** Same input and profiles always give byte-identical G-code
   (stable ordering, no hash-map iteration order leaking into output). Snapshot tests and
   conformance depend on it.
5. **The simulator mirrors the firmware exactly.** Motion and PA code is written as a port
   of specific Kalico source at pinned commits, and checked against Kalico itself
   (VAL-001).
6. **Physics with uncertainty.** Identified parameters carry uncertainties end to end
   (CAL-003), and the compensation loop reports predicted error, not just its output.
7. **Extension through traits**, not feature flags: `PolygonOps`, `FirmwareTarget`,
   `PaModel`, `MaterialModel`, `InfillPattern`, `WallGenerator`.

## 2. Workspace layout

The project has two repositories:
- `rheoslice`: this Rust workspace, AGPL-3.0.
- `rheoslice-kalico`: the Kalico fork, GPL-3.0 (ADR-0003).

An OrcaSlicer fork exists only if the loop-tag fallback needs one (ADR-0006).


```
rheoslice/
├─ crates/
│  ├─ rheo-core        units, ids, fixed-point geometry types, PolygonOps trait + backend
│  ├─ rheo-profile     printer / filament / process / flow-profile schema, TOML, versioning, migrations
│  ├─ rheo-toolpath    toolpath IR (shared by every stage after planning or intent recovery)
│  ├─ rheo-intent      G-code (Orca) → IR: roles, bead width/height, curvature, objects; geometry-locked
│  ├─ rheo-brick       brick-layer stage on the IR: loop assignment, height maps, Z/height per segment,
│  │                   splitting, raised-last ordering (ADR-0006)
│  ├─ rheo-travel      travel planning: paths, retract/unretract, wipe, Z-hop, raised-bead clearance
│  ├─ rheo-mesh        (conditional) STL/3MF import, repair, transforms, mesh → layer contours
│  ├─ rheo-plan        (conditional) layers, regions, walls (classic + Arachne), skins, infill, ordering
│  ├─ rheo-motion      FirmwareTarget trait; Kalico/Klipper planner + PA + input-shaper simulators
│  ├─ rheo-flow        rheology, hotend lumped model, η(Q), bead model, PA-parameter fitting
│  ├─ rheo-comp        closed-loop compensation (simulate → predict → adjust)
│  ├─ rheo-gcode       G-code writer (dialects) + reader (for simulation / analysis of any G-code)
│  ├─ rheo-cal         calibration test generators (T1–T5, η, brick slope) + parameter fitting
│  ├─ rheo-ffi         C ABI over the core (for a possible OrcaSlicer C++ fork)
│  ├─ rheo-py          Python bindings (PyO3), built as a wheel
│  └─ rheoslice        CLI binary
├─ integrations/
│  └─ orca-plugin/     OrcaSlicer 2.5+ plugin: G-code post-processing step → rheo-py compensate
├─ conformance/        Kalico batch-mode harness, pinned Kalico commits, corpus of test G-code
├─ xtask/              dev tasks (fetch Kalico, regenerate golden vectors, release)
├─ profiles/           shipped default profiles (incl. reference printer)
└─ specs/
```

**Dependency direction** (arrows point toward what a crate depends on; no cycles):

```
rheoslice / rheo-py / rheo-ffi
    ├─► rheo-comp ─► rheo-motion ─► rheo-toolpath ─► rheo-core
    │       │   └──► rheo-flow ───────────┘
    │       └──────► rheo-gcode ─► rheo-toolpath
    ├─► rheo-intent ─► rheo-gcode, rheo-toolpath
    ├─► rheo-brick ─► rheo-toolpath, rheo-core (polygon ops for height maps)
    ├─► rheo-travel ─► rheo-toolpath, rheo-core
    ├─► rheo-plan (cond.) ─► rheo-brick
    │       └──────► rheo-mesh (cond.) ─► rheo-core
    ├─► rheo-cal ─► rheo-flow, rheo-motion, rheo-gcode
    └─► rheo-profile ─► rheo-core          (most crates read typed settings from rheo-profile)
```

## 3. Pipeline

### 3.1 Compensator path (first product)

```
 Orca G-code (+ printer / filament / flow profiles)
   │ rheo-gcode     parse; turn G2/G3 into segments like Kalico's [gcode_arcs]; track state (abs/rel E, firmware retraction)
   │ rheo-intent    recover per-move intent from Orca's tags + E/mm: role, width, height, curvature,
   │                object; strip slicer PA/accel commands we replace; mark paths geometry-locked;
   │                recover wall loop index (Classic walls; Arachne later)
   │ rheo-brick     (if enabled) brick stage on wall loops: Z, bead height, split, raised-last order
   │ rheo-travel    (if the order changed) re-plan travel, retraction, wipe, Z-hop
   ▼
 ToolpathProgram (recovered intent, geometry locked)
   │ rheo-comp      the same closed loop as §3.2 (adjusts F, ACCEL/SCV/MCR, PA params, E only)
   ▼
 rheo-gcode writer: original geometry and order, rewritten F/E, injected SET_* commands,
                    header with assumptions hash + rheoslice provenance
```

Intent recovery details:
- Target bead width comes from Orca's width tag when present, otherwise from
  `E·A_filament / (L·h)` using the rounded-rectangle bead model Orca itself assumes, so
  the inversion matches. Height comes from the height tag or the layer Z step.
- Orca's adaptive-PA `SET_PRESSURE_ADVANCE` commands and per-feature `SET_VELOCITY_LIMIT` /
  `M204` are taken as *intent hints* (where the user wanted limits), then replaced.
- If stock Orca output turns out to be ambiguous for loop recovery, the fallback is upstream
  Orca tags for loop index, island and region (GCODE-005).
- Anything ambiguous is reported (COMP-003) rather than guessed silently.

### 3.2 Native slicing path (conditional)

```
 Mesh(es) + Profiles
   │ rheo-mesh      slice at layer planes (adaptive heights optional)
   ▼
 LayerContours[n]            ExPolygons per object per layer
   │ rheo-plan      classify regions: perimeter band / top / bottom / internal solid / sparse
   ▼
 LayerRegions[n]
   │ rheo-plan      walls: classic offsets or Arachne → variable-width loops, indexed from the outside
   ▼
 WallLoops[n]
   │ rheo-brick     ⟵ needs layers n−1, n, n+1 (sliding window)
   │                assign raised/normal; per-segment target Z and bead height via height maps;
   │                split at Z changes (ADR-0002); slope fallback (BRICK-006)
   ▼
 BrickedWalls[n]
   │ rheo-plan      skins, infill (clipped to the innermost loop's footprint), skirt/brim
   │                ordering: base-Z extrusion before raised (BRICK-005), seams, travel/retract
   ▼
 ToolpathProgram             the IR (§4): geometry + per-vertex bead spec + intent
   │ rheo-comp      closed loop (§5)
   │   ├─ rheo-motion  simulate firmware → Trajectory (t, xyz, v, a, e_nominal, e_pa)
   │   ├─ rheo-flow    forward model → delivered Q_out(t), bead width/height vs target
   │   └─ adjust       E (η, curvature, residual), F ceilings, ACCEL/SCV/MCR,
   │                   PA params (gain-scheduled), seam pressure handling → re-simulate
   ▼
 CompensatedProgram + Report  (predicted error stats, per-feature)
   │ rheo-gcode     dialect writer, start sequence that enforces assumptions (MOTION-003),
   │                header with an assumptions hash (FW-003), EXCLUDE_OBJECT labels
   ▼
 G-code file
```

Parallelism (rayon): mesh slicing, region classification, walls and infill run per
layer. Brick processing runs over a sliding window of 3 layers. The compensation loop is
sequential in print time, but splits into independent chunks at **quiescent points**
(the toolhead stopped *and* pressure relaxed, e.g. after a retract+travel longer than a
few relaxation time constants τ). Chunks are simulated in parallel, then the boundary
states are checked, and any chunk whose assumed start state was wrong is re-run.

## 4. The toolpath IR (`rheo-toolpath`)

The contract between planning (or intent recovery) and everything after it. Planning describes *intent*
(where, what bead, what role, desired speed). It never contains E values: E is derived
later from the bead spec plus the flow model.

```rust
pub struct ToolpathProgram { pub layers: Vec<LayerProgram>, pub objects: Vec<ObjectInfo> }

pub struct LayerProgram { pub index: u32, pub base_z: Mm, pub height: Mm, pub items: Vec<Item> }

pub enum Item {
    Extrude(ExtrusionPath),
    Travel(Travel),                 // incl. retract/wipe intent; Z-hop decided later
    Command(RuntimeCommand),        // e.g. fan, temp; motion/PA commands are added by rheo-comp
}

pub struct ExtrusionPath {
    pub role: Role,                 // OuterWall, InnerWall, RaisedWall, TopSkin, Infill, ...
    pub object: ObjectId,
    pub closed: bool,
    pub vertices: Vec<PathVertex>,  // ≥ 2
    pub speed_target: MmPerS,       // ceiling from the process profile (native) or the original F (recovered)
    pub origin: PathOrigin,         // Native | Recovered { source_lines: Range<u32> }
    pub geometry_locked: bool,      // true for Recovered: retime/re-extrude only, never reshape or reorder
}

pub struct PathVertex {
    pub xy: [f64; 2], pub z: Mm,    // z is per vertex: brick paths sit at base_z + h/2
    pub width: Mm,                  // Arachne variable width
    pub height: Mm,                 // bead height (brick: 0.5h / h / 1.5h, slopes: anything)
    pub curvature: f64,             // signed 1/mm, estimated at generation time (§4.1)
}
```

### 4.1 Curvature

Toolpaths are emitted as straight segments (GCODE-002), but the curvature correction
(FLOW-007) needs the true curvature. Geometry generators know it where they create it:
round offsets have a known radius, and Arachne knows its local geometry. So they record
it per vertex. Where the source is unknown, a windowed discrete-curvature estimate fills
it in. Simplification/decimation passes must keep it.

## 5. Compensation loop (`rheo-comp`)

```
for chunk in program.chunks_at_quiescent_points():
    plan = initial_lowering(chunk)            # E = A_bead·L / η(Q_nominal); F = min(speed_target, model ceilings)
    for iter in 0..max_iters:
        traj = firmware.simulate(plan)        # exact planner + shaper + PA model
        pred = flow.forward(traj, hotend, material, thermal_state)
        err  = bead_error(pred, plan.targets) # width/height deviation along the path
        if err.within(tolerance) { break }
        plan = adjust(plan, err)              # in priority order:
                                              #  1. F/accel ceilings where melt capacity or pressure limits are hit
                                              #  2. PA parameter schedule (no-stall params only, MOTION-006)
                                              #  3. residual E per segment, ramped (extruder junction rule)
                                              #  4. seam/stop handling (retract/wipe amounts from predicted pressure)
    emit(plan, report(err))
```

- The **forward flow model** is an ODE over stored melt volume / pressure, plus a lumped
  melt temperature:
  `dV/dt = Q_in(t)·η(P) − Q_out(P,T)`, `P = V / C`, `Q_out = (P / (K_eff·a_T(T)))^(1/n)`.
  It is integrated with a fixed-step implicit scheme (sub-ms steps; stiff at low flow),
  or analytically per trapezoid phase where possible.
- **Bead model**: Q_out and v → bead cross-section, then die swell, curvature asymmetry and
  corner overlap → predicted width/height profile.
- **PA fitting** (FLOW-011) is a separate pre-step per material/temperature operating
  point. It fits `PaModel` parameters to the model's stored-volume curve ΔV(Q), and the
  result seeds the loop.
- Rough budget: a 1-hour print at 0.5 ms steps is ~7 M ODE steps per iteration, which
  should take well under a second per iteration in Rust (target in PERF-001).

## 6. Firmware abstraction (`rheo-motion`)

```rust
pub trait FirmwareTarget {
    fn capabilities(&self) -> &Capabilities;            // runtime commands, which ones stall, PA models, limits
    fn simulate(&self, plan: &MotionPlan, state: &MachineState) -> Trajectory;
    fn dialect(&self) -> &dyn GcodeDialect;
}
pub trait PaModel { fn advance(&self, v_filament: f64) -> f64; fn params(&self) -> PaParams; }
```

Implementations:
- `KalicoBe2` (reference), with `KalicoMain`/`Klipper` as configurations of the same
  core. Modules:
  - `lookahead`: port of `toolhead.py` move queue / junction logic, SCV, MCR.
  - `kinematics`: corexy and `limited_corexy` per-axis accel.
  - `extruder`: junction rule, PA models (linear, tanh, recipr, and our FW-A model),
    smoothing, time offset.
  - `shaper`: discrete and smooth shapers, extruder sync.
- `Marlin`, `Rrf`: approximate, post-v1.
- Each source file names the Kalico file and commit it mirrors. Kalico changes are
  tracked by a CI job that diffs those upstream files and flags drift.

**Shared PA math with the firmware fork:** the FW-A model is specified once, in
`specs/features/FW-firmware-extensions.md`. The C implementation in the fork generates
golden test vectors (`v → advance` and smoothed trajectories), which the Rust tests
consume, so the two can't drift apart unnoticed.

## 7. Profiles (`rheo-profile`)

- TOML files, one per kind: `printer`, `filament`, `process`, and **`flow`** (identified
  parameters for one hotend + nozzle + filament: K_eff, n, C, a_T, melt-capacity limit,
  η(Q) curve, PA fits, each with an uncertainty and the measurement data it came from).
- Inheritance (`inherits = "…"`) and overrides. A `schema_version` with migrations
  (PROJ-002). JSON Schema export for a future GUI.
- The printer profile has a `firmware` section: target, branch, commit, available
  extensions, and the values G-code can't set (input shaper, `instantaneous_corner_velocity`,
  `rotation_distance`, kinematics limits). It can be filled in from a Moonraker config
  query (`rheoslice printer import --moonraker http://host:7125`).
- Importing other slicers' profiles: parked (Q-PROF-1). The schema keeps the conventional
  fields (temps, speeds, retraction, PA) so importers can map onto them later.

## 8. CLI (`rheoslice`)

```
rheoslice compensate in.gcode -o out.gcode --printer P --filament F [--flow FP] [--report r.json]   # first product
rheoslice slice  model.3mf      # conditional (ADR-0004) --printer P --filament F --process X [--flow FP] -o out.gcode [--report r.json]
rheoslice sim    file.gcode --printer P [--flow FP]      # simulate any G-code (also Orca's) and report predicted bead error
rheoslice cal gen <test> --printer P --filament F -o test.gcode
rheoslice cal fit <test> measurements.toml -o flow.toml
rheoslice printer import --moonraker URL -o printer.toml
rheoslice check  out.gcode --printer P                  # verify the assumptions hash
```

`rheoslice sim` (predict only) and `rheoslice compensate` (predict + rewrite) both work on
OrcaSlicer output. `sim` is the first measurable deliverable: predicted corner and
line-width error for an Orca file, which also gives a baseline against Orca's adaptive PA.

The **Orca plugin** (`integrations/orca-plugin`) is a thin Python layer. It reads profile
paths from its settings and calls `rheo_py.compensate()` from the G-code post-processing
step. Caveats: the plugin API is experimental, and reportedly doesn't load in Orca's
headless CLI, so the CLI remains the scriptable path.

## 9. Testing strategy

| Layer | Tool | What |
|---|---|---|
| Geometry | proptest | Booleans and offsets: area/orientation invariants, no self-intersections |
| Stages | unit + snapshot (`insta`) | Per-stage outputs on small fixture models |
| Brick | targeted fixtures | Vertical wall, 45°/70° slopes, partial top skin, Arachne count changes. Checks bead heights and no overlap with the layers above and below |
| Motion | **conformance** | Corpus G-code → Kalico batch mode (`klippy.py cfg -i in.gcode -o out.serial -d klipper.dict` + `parsedump.py`) → per-stepper step times vs simulator, at pinned commits (BE2, main, our fork). Needs a firmware build in CI for the dictionary |
| Flow | analytic + golden | Closed-form cases (step response of a linear model, power-law steady state); FW-A golden vectors from the C fork |
| End to end | snapshot | Byte-stable G-code for fixture models (determinism) |
| Physical | manual, VAL | Test prints on the reference printer: corner bulge, line-width profiles, brick strength, η(Q) |

CI: Linux/macOS/Windows build and unit tests (PROJ-001). Conformance runs on Linux only.

## 10. Requirement traceability (initial)

| Crate | Requirements |
|---|---|
| rheo-gcode (reader), rheo-intent | GCODE-003, GCODE-004, COMP-003 |
| rheo-comp + CLI | COMP-001, COMP-002, COMP-005 |
| rheo-py, orca-plugin | COMP-004, UI-002 |
| rheo-ffi | UI-002 |
| rheo-brick | BRICK-001…007, -009, -010 |
| rheo-intent | BRICK-012 (loop recovery) |
| rheo-travel | BRICK-011 |
| rheo-mesh (cond.) | CORE-001 |
| rheo-plan (cond.) | CORE-002, CORE-003, BRICK-005 (ordering) |
| rheo-motion | MOTION-001, -002, -005, -006, FW-002 |
| rheo-flow | FLOW-001, -003, -006, -007, -010, -011, FLOW-L-* |
| rheo-comp | FLOW-002, -008, MOTION-004 |
| rheo-gcode | GCODE-001, -002, MOTION-003, FW-003, FLOW-012 |
| rheo-cal | FLOW-004, -009, CAL-001…003 |
| rheo-profile | PROJ-002, FLOW-L-1 |
| conformance | VAL-001 |

## 11. Open architecture decisions (each to become an ADR after a short spike)

- **A0. Orca tag set and versions.** *Done (S-A0): see `research/orca-gcode-notes.md`.* Verify in Orca source which reserved tags it emits
  (feature type, width, height, layer change, …), and in which versions. Pin the supported
  versions, from 2.5.0 (Q-STRAT-3). No spike needed, just a source read.
- **A1. Polygon backend** *Proposed in ADR-0007: `clipper2-rust` behind `PolygonOps`.* (needed now by `rheo-brick` height maps, and by the conditional pipeline). Candidates: a pure-Rust Clipper2 port, `i_overlay`, or FFI to
  the C++ Clipper2. Criteria: robustness on Orca-style inputs, offset quality (round
  joins, arc tolerance), speed, and whether it can be built easily on Windows. Hidden
  behind `PolygonOps`, so it can be swapped later.
- **A2. Arachne** (conditional). Port Orca's Arachne (C++, which in turn comes from CuraEngine) to Rust.
  It needs a Voronoi diagram of line segments; candidate: the `boostvoronoi` crate (a
  Rust port of Boost.Polygon's Voronoi). Biggest single porting job in v1.
- **A3. 3MF reader** (conditional). An existing crate (e.g. `threemf`) vs. our own on `zip` + `quick-xml`.
  Mesh plus transforms only for v1 (project settings are parked, Q-PROF-1).
- **A4. Firmware simulator fidelity knobs.** Whether to model step quantisation (microsteps)
  in the flow model, or only the continuous trajectory. Decide from conformance results.

## 12. Milestones (revised by ADR-0004; detailed in `03-tasks.md`)

1. **M0 Skeleton:** workspace, CI on 3 OSes, `rheo-core` units, `rheo-profile` schema
   (printer/filament/flow), `printer import --moonraker`.
2. **M1 Simulate anything:** `rheo-gcode` reader (incl. arcs, firmware retraction), Kalico
   planner simulator (corexy + `limited_corexy`, extruder junction, linear/nonlinear PA),
   conformance harness green against Kalico `main` and BE2 on the reference config.
3. **M2 Flow model v0 + calibration:** forward model, `rheoslice sim` on Orca G-code, and
   calibration generators/fitting for T1–T5 and η(Q), so physical testing on the printer
   can start.
4. **M3 Compensator (first release):** `rheo-intent`, the closed loop Phase A, `rheoslice
   compensate`, report, `rheo-py` wheel, Orca plugin. Then Phase B.
5. **M4 Brick layers (ADR-0006):** study Orca PR #8181 / Stagger Perimeters and GeekDetour for
   lessons; loop recovery (Classic); `rheo-brick` stage; `rheo-travel` re-planning; fixtures
   for vertical/slope/partial-skin/variable-layer cases; strength and surface tests on the
   reference printer. Needs M1 (reader) and the IR. Can run alongside M2–M3.
6. **M4b (optional):** offer the algorithm to OrcaSlicer; GCODE-005 tags only if recovery needs them.
7. **Gate (ADR-0004):** go/no-go on our own slicing pipeline, from M3/M4 evidence.
8. **Firmware track (parallel from M2):** fork set-up, FW-A model, golden vectors.
9. **Conditional:** M5 slicing core (mesh → walls/infill/skins → IR), M6 Arachne.

Rationale: every milestone up to M3 is useful on its own with the slicer you already use,
and starts real-world data collection early. The expensive commodity work only happens
if evidence says it's needed.
