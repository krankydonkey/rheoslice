# ADR-0007: Polygon backend is `clipper2-rust`, behind `PolygonOps`

- **Status:** Proposed (2026-12-22)
- **Resolves:** architecture open decision A1 (task S-A1)

## Context
`rheo-brick` needs polygon booleans and offsets for its height maps: bead footprints
(stroke each bead to its width and union them), the difference between layers, and insets.
The conditional native pipeline would need the same operations at much larger scale. The
candidates are pure-Rust ports of Clipper2, the pure-Rust `i_overlay`, and an FFI binding
to the C++ Clipper2.

## Spike
Code: `spikes/poly-backend/` (standalone crate, not in the workspace). Inputs:
- The real Orca 2.5.4 bead paths from `conformance/corpus/orca/` (S-A0). Every bead is
  stroked to its `;WIDTH:` with round joins and caps, closed loops as joined rings.
- 70 adversarial cases:
  - self-intersecting random stars;
  - 20 copies of a loop shifted by 1 nm;
  - retracing zigzags with 180° reversals, zero-length segments and 2 µm segments.

All libraries use a 1 nm grid (or the library's own float scaling) and a 1 µm arc chord
tolerance. Release build on an Apple M3 Pro; times are per whole print (all layers), mean of 3 runs.

| Case (layers, beads, vertices) | clipper2-rust 2.0.4 | clipper2-rs 0.3.2 | clipper2 0.6.1 (C++ FFI) | i_overlay 9.4.0 |
|---|---|---|---|---|
| square 20, classic (50, 344, 12k): footprint / diff / inset ms | **15.6** / 8.2 / **33.7** | 16.8 / 10.5 / 38.6 | 23.2 / 15.1 / 49.1 | 42.4 / 23.2 / 126.9 |
| cylinder Ø20, classic (50, 363, 36k) | **24.8** / 14.3 / **28.2** | 34.1 / 11.2 / 38.5 | 46.7 / 14.5 / 47.3 | 79.8 / 24.7 / 101.3 |
| wavy star, classic (50, 585, 74k) | **60.3** / 31.0 / **53.9** | 83.8 / 20.6 / 76.2 | 114.1 / 27.7 / 94.0 | 178.0 / 40.1 / 165.1 |
| wavy star, arachne (50, 580, 48k) | **44.3** / 26.0 / **48.7** | 59.2 / 18.6 / 66.3 | 78.5 / 23.4 / 77.4 | 127.8 / 36.1 / 153.9 |
| cone 45°, classic (50, 386, 38k) | **24.6** / 7.2 / **27.7** | 33.7 / 10.9 / 37.9 | 45.6 / 14.2 / 45.9 | 78.4 / 22.5 / 93.9 |
| wedge, arachne, per-segment widths (25, 3320, 7k) | **43.9** / 0.6 / **5.7** | 94.2 / 0.7 / 9.4 | 144.4 / 1.1 / 11.5 | 61.0 / 0.7 / 20.7 |

Agreement and robustness. The table shows the maximum |area − C++ Clipper2| as a fraction
of the footprint area, over the 70 adversarial cases:

| | clipper2-rust | clipper2-rs | clipper2 (C++) | i_overlay |
|---|---|---|---|---|
| footprint | 3.5e-7 | 3.6e-7 | reference | 2.8e-5 |
| difference | 2.4e-7 | 1.1e-7 | reference | 5.6e-6 |
| inset | 5.7e-7 | 4.7e-7 | reference | 7.4e-5 |
| panics / errors (corpus + stress) | 0 | 0 | 0 | 0 |

The Clipper ports differ from C++ only because the spike truncates coordinates to the nm grid
while the FFI wrapper rounds. `i_overlay` differs because it auto-scales float input onto an
`i32` grid and approximates arcs by angle. On the corpus, all four agree on footprint area to
within about 3e-6 relative. Any of them is accurate enough for height maps, which need about
1 µm on a 0.1 mm bead-height scale.

Other criteria:

| | clipper2-rust | clipper2-rs | clipper2 (FFI) | i_overlay |
|---|---|---|---|---|
| Licence | BSL-1.0 (GPL-compatible) | BSL-1.0 | MIT/Apache-2.0, Clipper2 C++ BSL-1.0 | MIT/Apache-2.0 |
| Build | pure Rust | pure Rust | needs a C++ compiler on every OS (no libclang by default) | pure Rust |
| `unsafe` in crate | 1 | 1 | 26 + C++ | 77 |
| Normal deps | 2 | 1 | 11 | 7 |
| Tests in crate | 528 | 10 | 62 | 944 |
| Integer API | `i64` (`Paths64`) | `i64` | via float + scaler | `i32` (float API auto-scales) |
| Clipper semantics (fill rules, `EndType::Joined/Round`, PolyTree, `arc_tolerance`) | yes | yes | yes | its own (strokes, outlines, variable-width stroke) |
| MSRV | 1.77 | 1.85 | 1.85 | 1.88 |

## Decision
1. Use **`clipper2-rust`** as the polygon backend. It was fastest on every corpus case and
   every operation except plain difference, where all four take a few milliseconds. It is
   pure Rust, works on our `i64` nm grid directly (`rheo-core::geom::Point2i`), keeps
   Clipper2's well-documented semantics, and has the largest Clipper-derived test suite.
2. Hide it behind a small **`PolygonOps`** API in `rheo-core::poly`: union, difference,
   intersection, stroke of an open or closed path at a width, offset of a region with an
   arc tolerance, area, and point-in-region. No crate outside `rheo-core` uses
   `clipper2_rust` types, so the backend can be swapped. Only the backend tests and
   benchmarks touch it.
3. Keep `i_overlay` as the named alternative. It has a true **variable-width stroke**,
   which may give better Arachne bead footprints than per-segment strokes. Revisit if
   per-segment stroking shows artefacts at width transitions in `rheo-brick` tests.
4. Do not use the C++ FFI. It adds a C++ toolchain to every platform build, and was slower
   here because of per-call conversion.
5. `deny.toml` allows `BSL-1.0`.

## Consequences
- A port can drift from upstream Clipper2 fixes. Mitigation: pin the version, run the spike's
  stress set as a regression test in `rheo-core`, and compare against the C++ library in a
  non-CI benchmark when upgrading.
- `rheo-core` takes on a dependency (it previously had only `serde`). Acceptable: geometry
  is its job.
- Coordinates must be rounded, not truncated, when converting mm → nm (`Point2i::from_mm`
  already rounds).
