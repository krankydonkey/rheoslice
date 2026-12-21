# ADR-0004: Rust core first, OrcaSlicer as the first front-end; own slicing pipeline is conditional

- **Status:** Accepted (2026-12-21)
- **Amends:** 00-vision (product shape), 01-requirements (CORE-* now conditional), 02-architecture §12 (milestones)

## Context
Most of a slicer's effort goes into commodity features (mesh handling, walls/Arachne,
infill, supports, seams, GUI, profiles, connectivity) that OrcaSlicer already has. What's
new in rheoslice is:
1. the flow model, Kalico-exact simulator, closed-loop compensation and calibration;
2. the firmware extensions (ADR-0003);
3. brick layers with correct start/end heights and slope handling.

Items 1 and 2 don't depend on what generated the toolpaths. OrcaSlicer 2.5 (Nov 2026)
added an experimental Python plugin system with slicing-pipeline hooks and a G-code
post-processing step. Brick layers are being worked on in Orca (PR #8181, the "Stagger
Perimeters" nightly option). Orca's "adaptive pressure advance" is an empirical
PA-vs-flow/accel fit, a natural baseline to compare against.

Options considered: own Rust slicer (previous plan), C++ from scratch, OrcaSlicer fork,
Orca plugin/post-processor, feature request. C++ from scratch was rejected: it has all
the cost of the own-slicer route and none of Rust's benefits. A feature request alone
wouldn't get the physics work built.

## Decision
1. **The core stays in Rust** as libraries plus a CLI: G-code reading, Kalico simulation,
   flow model, compensation, calibration. It exposes a C ABI (for a possible Orca C++
   fork) and Python bindings (for an Orca plugin wheel), so no integration path is closed.
2. **First product: a G-code compensator.** It reads G-code from OrcaSlicer, recovers the
   intent (bead width/height, feature type, curvature, objects), simulates against Kalico,
   and rewrites speed, acceleration, PA parameters and E, without changing path geometry
   or order. It ships as the `rheoslice compensate` CLI and as an OrcaSlicer 2.5 plugin
   using the post-processing step.
3. *(Superseded: first by ADR-0005 (Orca fork), then by **ADR-0006**: brick layers are a rheoslice
   stage on reconstructed toolpaths.)*
   Original text: **Brick layers** (Q-STRAT-2, decided 2026-12-21): implement in Rust first, as a **brick
   transform** on Orca G-code in the compensator. Once it works on the reference printer,
   **contribute it upstream** to OrcaSlicer as a C++ port, coordinating with the existing
   PR #8181 rather than competing with it. The evaluation of #8181 / Stagger Perimeters still
   happens first, to learn from it and pick the right way to engage.
4. **Our own slicing pipeline (mesh → toolpaths) is conditional.** Go/no-go at the end of
   the compensator milestone, based on evidence (§Gate).

## Gate: build our own slicing pipeline only if at least one of these holds
- Toolpath intent can't be recovered from Orca G-code reliably enough for the
  compensation to reach its error targets (e.g. widths or roles are ambiguous).
- The compensator's main gains need changes to path geometry or order (e.g. corner
  geometry, BRICK-005 ordering, splitting loops per ADR-0002) that post-processing can't do.
- Brick-layer features that need wall or infill geometry changes (wall-count parity,
  the infill sandwich BRICK-008) become important (ADR-0006, accepted losses).
- The Orca plugin route turns out unusable (API churn, no headless support) *and* the CLI
  post-processor is too awkward for users.

## Consequences
- Users get value much earlier: the compensator and calibration work with their existing
  slicer.
- `rheo-plan` and `rheo-mesh` are deferred. `rheo-brick` and `rheo-travel` are built now
  (ADR-0006).
- The toolpath IR must represent *recovered* intent, including a "geometry locked" flag:
  paths that came from external G-code can be retimed and re-extruded, but not reshaped.
  Exception (ADR-0006): with brick layers enabled, wall loops may change Z, bead height and
  in-layer order, and travel moves are re-planned.
- Minimum supported OrcaSlicer: **2.5.0** (Q-STRAT-3).
- We depend on Orca's G-code conventions (reserved comment tags) and on its experimental
  plugin API. Both are pinned per supported Orca version, with snapshot tests.
