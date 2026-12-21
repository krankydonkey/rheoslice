# OrcaSlicer G-code corpus

Real OrcaSlicer 2.5.4 output used as parser, IR and compensator test input (S-A0).
Findings are in `specs/research/orca-gcode-notes.md`.

| File | Model | What it exercises |
|---|---|---|
| `square-20-{classic,arachne}` | 20 mm square tower | sharp corners |
| `cylinder-d20-{classic,arachne}` | Ø20 mm cylinder | constant curvature |
| `cylinder-d20-arcs` | same, `enable_arc_fitting = enabled` | G2/G3 linearisation |
| `wavy-star-{classic,arachne}` | 5-lobed rounded star | curvature changing sign |
| `wavy-star-verbose` | same, `gcode_comments = 1` | per-line comments |
| `wavy-star-apa` | same, adaptive pressure advance | Orca-emitted `SET_PRESSURE_ADVANCE` |
| `cone-45-{classic,arachne}` | 45° cone | slopes (brick layers) |
| `wedge-{classic,arachne}` | 0.3 → 4 mm tapering wall | Arachne variable width, open wall paths |

Printer: the reference Trident (0.5 mm nozzle, Klipper flavour, relative E), ASA,
0.2 mm layers, 4 walls, inner-outer-inner. Presets in `presets/` are flattened (no
`inherits`) so the Orca CLI needs no system profiles.

Regenerate with `./build.sh` (needs OrcaSlicer 2.5.4; output is byte-stable). Models in
`models/` are generated binary STLs.
