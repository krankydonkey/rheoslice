# OrcaSlicer 2.5.4 G-code: what the compensator can rely on (S-A0)

Status: research notes, 2026-12-22. Inputs: OrcaSlicer v2.5.4 source (`src/libslic3r/GCode.cpp`,
`GCodeWriter.cpp`, `GCode/GCodeProcessor.{hpp,cpp}`, `ExtrusionEntity.cpp`), and the corpus in
`conformance/corpus/orca/` sliced headless with Orca 2.5.4 using the reference printer's presets
(`gcode_flavor = klipper`, relative E, 0.5 mm nozzle, 0.2 mm layers, 4 walls, inner-outer-inner).

Feeds: GCODE-001…005 (parser/IR), BRICK-010…012 (loop reconstruction), MOTION-005/006
(what Orca already sends to firmware), A0 in `02-architecture.md`.

## 1. Reserved comment tags

Defined in `GCodeProcessor::Reserved_Tags_compatible` (non-Bambu printers; Bambu uses a
different spelling, e.g. `; FEATURE: ` instead of `;TYPE:`; we support only the compatible
set and refuse Bambu-flavoured files, GCODE-001).

| Tag | Emitted | Meaning for us |
|---|---|---|
| `;TYPE:<role>` | only when the role changes (`GCode.cpp` `_extrude`) | extrusion role, sticky |
| `;WIDTH:<mm>` | when width changes (`%g`) | bead width, sticky. **Arachne emits one per segment** when width varies |
| `;HEIGHT:<mm>` | when height changes, and after each `;LAYER_CHANGE` | layer height, sticky |
| `;LAYER_CHANGE` / `;Z:<mm>` / `;HEIGHT:` | at each layer | layer boundary; `;Z:` is the print_z |
| `;WIPE_START` / `;WIPE_END` | around wipe moves | wipe (non-printing E<0 travel); none in corpus (`wipe = 0`) |
| `; PA_CHANGE:T.. MM3MM:.. ACCEL:.. BR:.. RC:.. OV:..` | adaptive PA, internal | **consumed by Orca's own post-processor**; never in the output file |
| `;_SET_FAN_SPEED_CHANGING_LAYER`, `_GP_*` placeholders, `@…@` | internal | ignore |
| `; HEADER_BLOCK_*`, `; EXECUTABLE_BLOCK_*`, `; CONFIG_BLOCK_*` | always | block structure; config block holds every setting as `; key = value` |

Role names (`ExtrusionEntity::role_to_string`): `Inner wall`, `Outer wall`, `Overhang wall`,
`Sparse infill`, `Internal solid infill`, `Top surface`, `Bottom surface`, `Ironing`,
`Bridge`, `Internal Bridge`, `Gap infill`, `Skirt`, `Brim`, `Support`, `Support interface`,
`Support transition`, `Prime tower`, `Custom`, `Multiple`, `Undefined`.

Object markers (with `exclude_object = 1`, Klipper flavour): `EXCLUDE_OBJECT_DEFINE` lines in
the header with `NAME`, `CENTER` and `POLYGON`; per layer `; printing object <name>` +
`EXCLUDE_OBJECT_START NAME=…` and `; stop printing object <name>` + `EXCLUDE_OBJECT_END`.
**Ordering quirk:** the previous layer's `EXCLUDE_OBJECT_END` is written *after* the next
layer's `;LAYER_CHANGE`/`;Z:`/`;HEIGHT:` tags (they come from the writer's deferred
object-end string). The parser must not treat layer tags as closing the object.

User G-code blocks appear verbatim (`;BEFORE_LAYER_CHANGE`, `;AFTER_LAYER_CHANGE`, the
user's own `;{layer_z}` lines). They are opaque: carried through, never interpreted.

## 2. Commands Orca emits (Klipper flavour)

From `GCodeWriter.cpp` and the corpus:

- `G1` only for moves (no `G0`). Travel is `G1 X Y [Z] F…` with no E. Retraction is a bare
  `G1 E-<len> F…` (firmware retraction off); `G10/G11` if `use_firmware_retraction`.
- `G2/G3 X Y I J E` only when `enable_arc_fitting` (`disabled|enabled|sparse_infill`). The
  arc corpus case has 3462 arcs in 50 layers: walls become a handful of arcs per loop.
  **Arcs must be linearised into the IR** (GCODE-002) and the compensator must re-emit G1
  segments; it may not keep G2/G3 for a path whose flow it changes.
- `M83` + `G92 E0` at every layer change (relative E; `use_relative_e_distances`). Absolute
  E (`M82`) is possible and must be supported by the parser.
- `SET_VELOCITY_LIMIT ACCEL=… ACCEL_TO_DECEL=… MINIMUM_CRUISE_RATIO=… [SQUARE_CORNER_VELOCITY=…]`
  **before every role change and every travel** (593 lines for a 20 mm cube). With the
  user's presets, outer walls get `SQUARE_CORNER_VELOCITY=7`, travel 12. This is Orca
  setting time-domain firmware parameters per feature, which overlaps MOTION-002
  ("firmware owns time"): the compensator must either keep these as given (and model them)
  or own them, never half of each. `ACCEL_TO_DECEL` is removed in current Klipper/Kalico
  (warning only); `accel_to_decel_enable = 0` stops it.
- `SET_PRESSURE_ADVANCE ADVANCE=<k>` (`%.4g`, with a trailing `; Override pressure advance
  value` comment) once in the start block; with adaptive PA (beta) one per role/flow change
  (210 in the APA case). No `SMOOTH_TIME`, so on Kalico these are lookahead-synced, no stall.
  The compensator owns PA (MOTION-006, FW-A): it must strip or replace these.
- `M106`/`M107` fan, `M73 P R` progress, `M204` never in Klipper flavour.
- Coordinates: X/Y/Z `%.3f` (trailing zeros trimmed), E 5 decimals, F integer mm/min.

## 3. Geometry fidelity (measured on the corpus)

| Case | Wall runs | Closed | Extrusion segment length, median (p10–p90) |
|---|---|---|---|
| cylinder Ø20, classic | 200 | 200 | 0.47 mm (0.29–0.66) |
| cylinder Ø20, arachne | 200 | 200 | 0.62 mm (0.43–0.85) |
| cylinder Ø20, arcs | 200 | 200 | 1.21 mm (0.51–8.9) |
| wavy star, classic | 200 | 200 | 0.30 mm (0.18–0.70) |
| wavy star, arachne | 200 | 200 | 0.59 mm (0.34–0.98) |
| wedge 0.3→4 mm, arachne | 173 | 74 | 0.51 mm (0.07–0.98) |

(`resolution = 0.00625`, `precise_outer_wall = 1`, `seam_position = aligned`.)

- **Loops are recoverable.** Every Classic wall run on these models is a closed loop: last
  point = first point to 0.001 mm, one contiguous `G1 … E` run between travels. Loop
  reconstruction for BRICK-010 can start from "contiguous run, same role, closes on itself".
- **Arachne produces open wall paths** in thin regions (wedge: 99 of 173 wall runs are open
  centre lines tagged `Inner wall`), and the width varies per segment with a `;WIDTH:` on
  each. Confirms BRICK-012: Classic first; Arachne loops need care (open paths can't be
  bricked as loops).
- **Width is recoverable** from `;WIDTH:` tags (exact) and cross-checkable from E/mm.
- **E/mm per segment is noisy on micro-segments.** Segments of 2–11 µm occur once per loop
  (seam end), and rounding X/Y to 1 µm and E to 10 nm gives up to ±30% apparent flow
  error on them. The IR must derive flow from tags + windowed E/length, never from a single
  micro-segment, and the compensator should merge them.
- Classic chords on a Ø20 circle are ~0.47 mm: curvature from Menger over a ~2 mm window
  (rheo-core `polyline::curvature`) is well-conditioned; arcs give exact curvature but
  must be linearised at our own resolution.
- Feed rate changes inside a wall run are rare on these models (2 runs per file)
  but frequent on the wedge (overhang/small-perimeter slowdowns). F is sticky per segment.

## 4. Things Orca does that the IR must preserve

- Wall order is a setting (`wall_sequence`: inner-outer, outer-inner, inner-outer-inner).
  The user's preset uses inner-outer-inner: loop 4, loop 3, outer, loop 2. Brick layers
  re-order loops in a layer, so the original order must be known, not assumed.
- Seam position and loop start point are Orca's choice (`seam_position`), as are
  scarf seams (`seam_slope_*`, off in corpus). The compensator keeps start points;
  brick layers may move them only with a re-planned travel (BRICK-011).
- Retraction, z-hop (`z_hop_types = Spiral Lift` emits `G2/G3` with Z when arc-capable,
  `z_hop = 0` in corpus) and wipes are travel-side and get re-planned by `rheo-travel`.

## 5. Plugin path (ADR-0004)

Reportedly Orca 2.5 plugins are not loaded by the headless CLI (not yet verified here: the
corpus was sliced with an empty data directory, so no plugins were installed). The compensator must work as a standalone
CLI on a G-code file first; the plugin is a convenience wrapper that calls the same binary.

## 6. How the corpus was made

`conformance/corpus/orca/build.sh` re-slices every case with the Orca 2.5.4 CLI using the
flattened presets in `conformance/corpus/orca/presets/` (inheritance resolved from the
Orca 2.5.4 vendor profiles; printer/filament names replaced). Output timestamps are
stripped so regeneration is byte-stable. Orca's system presets are stored as compiled
`.opc` bundles that the CLI does not resolve user presets against, hence the flattening.

## 7. Consequences for the specs

1. GCODE-001: accept only Orca ≥ 2.5.0 "compatible" tags; detect `; generated by OrcaSlicer`
   and refuse Bambu-flavoured tags with a clear error.
2. GCODE-002: linearise G2/G3; support relative and absolute E; treat user blocks as opaque.
3. New requirement candidate (GCODE-006): the compensator owns `SET_PRESSURE_ADVANCE` and
   must strip or rewrite Orca's, including adaptive-PA output. Raise in questions.md.
4. New question (Q-MOTION-?): Orca's per-feature `SET_VELOCITY_LIMIT ACCEL/SCV` — keep and
   model them, or replace with our own per-feature limits? Default proposal: keep (they
   are the user's speed/accel tuning), model them exactly in the motion simulator, and
   strip `ACCEL_TO_DECEL`.
5. BRICK-012 confirmed: Classic walls give closed loops; Arachne gives open paths in thin
   regions, which brick layers must leave alone.
